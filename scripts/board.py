#!/usr/bin/env python3
"""Quadro kanban do CEMV (decisão 009): cartões DERIVADOS das caixas `- [ ]` dos vaults + decisões
humanas guardadas em `quadro.md` (formato do plugin Obsidian Kanban), um por projeto, criado só quando alguém mexe.

Princípios: nada é reescrito nas notas de origem (devtrack é histórico); descartar = mover a linha para
`## Descartado` (nunca apaga); escrita sempre com backup fora do vault; vault sensível/versionado exige confirmação.

Uso (via xmem): xmem.py board show|summary|proposals|move|add|discard ...
"""
import contextlib
import fcntl
import hashlib
import json
import os
import re
import shutil
import sys
import tempfile
from collections import defaultdict
from datetime import date, datetime

xm = sys.modules.get("xmem") or sys.modules.get("__main__")
if not hasattr(xm, "strip_acc"):  # importado fora do xmem (testes, outras ferramentas)
    import xmem as xm  # noqa: E402
import pend  # noqa: E402  (mesma pasta; regras do que é tarefa, ruído e pendência superada)
import specs  # noqa: E402  (critérios das specs e a prova de cada um; Fase 1 do CEMV)
import semana as sm  # noqa: E402  (semana ISO, prazo, flags e janelas; decisão 012)

SCHEMA = 1
COLUMNS = [("triagem", "Triagem"), ("a-fazer", "A fazer"), ("fazendo", "Fazendo"), ("bloqueado", "Bloqueado"),
           ("revisao", "Revisão"), ("feito", "Feito"), ("descartado", "Descartado")]
KEYS = [k for k, _ in COLUMNS]
LABEL = dict(COLUMNS)
PRIORITIES = ("P0", "P1", "P2", "P3")
TRIAGE_DAYS = 60            # item aberto há mais que isso nasce em Triagem
BACKUP_DIR = xm.dado("backups", "quadro")
BACKUP_MANTER = 50          # cópias do quadro.md por projeto; as mais antigas são rotacionadas


def _norm_col(name):
    n = re.sub(r"[^a-z0-9]+", "-", xm.strip_acc(name.lower())).strip("-")
    return n if n in KEYS else None


ID_HEX = 10       # 40 bits (eram 24: com milhares de cartões a chance de colisão deixava de ser desprezível)


def card_id(project, norm):
    return "c" + hashlib.sha1(f"{project}\0{norm}".encode()).hexdigest()[:ID_HEX]


def id_atual(cid, candidatos):
    """Um id antigo (c + 6 hex) vale como prefixo do id novo (c + 10 hex, do mesmo sha1): decisões gravadas no quadro.md
    continuam ligadas ao cartão. Só resolve se o prefixo for único; senão devolve o id como veio."""
    if cid in candidatos or not re.fullmatch(r"c[0-9a-f]{6}", cid or ""):
        return cid
    achados = [k for k in candidatos if k.startswith(cid)]
    return achados[0] if len(achados) == 1 else cid


def _age(data):
    try:
        return (date.today() - date.fromisoformat((data or "")[:10])).days
    except ValueError:
        return 0


# ------------------------------------------------------------------ modo do quadro (manual | derivado | off)
def modo_quadro(c, project):
    """`quadro:` do manifesto. derivado (padrão, compatível): caixas e critérios viram cartões; manual: só o que está no
    quadro.md (criado com `board add`, depois do sim do dono); off: quadro vazio e sem gravação."""
    v = vault_of(c, project)
    if not v or not os.path.isfile(os.path.join(v, "_secondbrain.md")):
        return "derivado"
    try:
        return xm.manifest_scalars(v).get("quadro_modo", "derivado")
    except OSError:
        return "derivado"


def _modos(c, projects):
    return {p: modo_quadro(c, p) for p in set(projects)}


# ------------------------------------------------------------------ derivação (índice -> cartões)
def derive(c, project=None):
    """Um cartão por (projeto, texto normalizado); vale a ocorrência mais recente (regra do open_items).

    Além da coluna, cada cartão traz `oculto` ('' ou pergunta|narrativo|repetido|sem-sinal, ver pend.py) e `evidencia`.
    Cartão oculto não some: o `build` só o esconde por padrão, e uma decisão sua no quadro.md sempre vence."""
    q = ("select t.text,t.norm,t.checked,t.line,n.data,n.project,n.rel,n.kind,n.sens,n.policy "
         "from todos t join notes n on n.id=t.note_id")
    rows = c.execute(q + (" where n.project=?" if project else ""), (project,) if project else ()).fetchall()
    modos = _modos(c, [r["project"] for r in rows])
    rows = [r for r in rows if modos[r["project"]] == "derivado"]       # em manual e off, caixa de nota não vira cartão
    grp = defaultdict(list)
    por_projeto = defaultdict(list)
    for r in rows:
        grp[(r["project"], r["norm"])].append(r)
        por_projeto[r["project"]].append(r)
    ultimo = {r["project"]: r["d"] for r in c.execute("select project, max(data) d from notes where kind='devtrack' group by project")}
    vivos = defaultdict(list)         # linhas do estado vivo (ESTADO.md, prioridade/atual.md, memória do Claude e CLAUDE.md), fora dos arquivos mortos
    for r in c.execute("select n.project, n.rel, ch.text from chunks ch join notes n on n.id=ch.note_id where (n.kind in ('estado','prioridade','memory','claude-md') or lower(n.rel) = 'estado.md') and n.inactive=0"):
        if "_arquivo" in r["rel"] or "_historico" in r["rel"]:
            continue
        vivos[r["project"]] += [ln for ln in r["text"].splitlines() if len(ln.strip()) >= 12]
    analise = {}                      # projeto -> pend.Projeto, montado só se o projeto tiver caixas abertas em devtrack
    cards = {}
    for (proj, norm), occ in grp.items():
        occ.sort(key=lambda r: (r["data"] or "", r["rel"], r["line"]))
        last, first = occ[-1], occ[0]
        age = _age(last["data"])
        cid = card_id(proj, norm)
        col = "feito" if last["checked"] else ("triagem" if age > TRIAGE_DAYS else "a-fazer")
        oculto, evid, origem_status, feito_ev = "", "", "automatico", ""
        if not last["checked"]:
            oculto = pend.ruido(last["text"], last["kind"])
            if not oculto and last["kind"] == "devtrack":
                if proj not in analise:
                    analise[proj] = pend.Projeto(por_projeto[proj], ultimo.get(proj), vivos.get(proj, ()))
                estado, evid, _ = analise[proj].classificar(last["text"], last["data"], last["rel"])
                if estado == "feito":
                    col, oculto, origem_status = "feito", "", "evidencia"
                    feito_ev = (re.search(r"\d{4}-\d{2}-\d{2}", evid) or [""])[0]
                elif estado in ("repetido", "sem-sinal"):
                    oculto = estado
        cards[cid] = {
            "id": cid, "titulo": pend.limpa_marcador(last["text"]), "status": col, "prioridade": "", "tipo": "criterio-feature" if last["kind"] == "feature" else "todo",
            "projeto": proj, "origem": {"nota": last["rel"], "linha": last["line"], "data": last["data"]},
            "criado": first["data"], "atualizado": last["data"], "idade_dias": age, "parado": (not last["checked"]) and age > xm.STALE_OPEN_DAYS and last["kind"] == "devtrack",
            "bloqueado_por": [], "relacionadas": [], "etiquetas": [], "modo": "derivado", "responsavel": "", "prazo": "", "verificado": "",
            "marcada": pend.marcada(last["text"]), "orfao": False, "status_origem": origem_status, "sens": last["sens"], "policy": last["policy"],
            "oculto": oculto, "evidencia": evid,
        }
        # semana em que o item surgiu: só vale para devtrack (documento vivo carrega a data da migração, não a do surgimento)
        dev, d1 = last["kind"] == "devtrack", sm.parse_data(first["data"])
        cards[cid].update({"kind": last["kind"], "surgiu": sm.semana_iso(d1) if dev and d1 else "", "semana": "",
                           "feito_em": feito_ev or ((last["data"] or "")[:10] if last["checked"] and dev else "")})
    cards.update(derive_criterios(c, project))
    return cards


# situação do critério (specs.situacao) -> coluna do quadro. "reconferir" vai para Revisão e não sai de lá por decisão no quadro.md
COL_CRITERIO = {"pendente": "a-fazer", "em-progresso": "fazendo", "reconferir": "revisao", "provado": "feito", "manual": "feito",
                "sem-prova": "feito", "descartado": "descartado"}


def derive_criterios(c, project=None):
    """Cartões derivados da tabela de critérios das specs (Critério | Verificação | Status). Só lê: nunca escreve caixa na nota
    nem cria o quadro.md (references/fontes-de-verdade.md). Id estável: projeto + caminho da spec + CA."""
    q = "select project, vault, rel, data, sens, policy from notes where kind='feature'" + (" and project=?" if project else "")
    cards = {}
    rows = c.execute(q, (project,) if project else ()).fetchall()
    modos = _modos(c, [r["project"] for r in rows])
    for r in rows:
        if modos[r["project"]] != "derivado":        # em manual, o critério fica na tela de Specs, não no quadro
            continue
        path = os.path.join(r["vault"], r["rel"])
        try:
            sit = specs.situacao(r["vault"], path)
        except Exception:  # noqa: BLE001  uma spec ilegível não derruba o quadro
            continue
        for s in sit:
            for cr in s["criterios"]:
                cid = card_id(r["project"], f"spec {r['rel']} {cr['ca']}".lower())
                prova = cr.get("prova") or {}
                etiq = [x for x in (cr["situacao"],) if x in ("reconferir", "sem-prova")]
                feito = cr["situacao"] in ("provado", "manual", "sem-prova")
                cards[cid] = {
                    "id": cid, "titulo": f"{cr['ca']} {cr['criterio']}"[:200], "status": COL_CRITERIO[cr["situacao"]], "prioridade": "",
                    "tipo": "criterio-spec", "projeto": r["project"],
                    "origem": {"nota": r["rel"], "linha": cr["linha"], "data": r["data"] or "", "ca": cr["ca"], "spec": s["titulo"]},
                    "criado": r["data"] or "", "atualizado": (prova.get("data") or r["data"] or "")[:10], "idade_dias": _age(r["data"]),
                    "parado": False, "bloqueado_por": [], "relacionadas": [], "etiquetas": etiq, "modo": "derivado", "responsavel": "",
                    "prazo": "", "verificado": (f"spec verificar em {prova['data'][:10]}" + (f" ({prova['commit']})" if prova.get("commit") else "")
                                                if prova.get("resultado") == "passou" and cr["situacao"] in ("provado", "reconferir") else ""),
                    "marcada": False, "orfao": False, "status_origem": "criterio", "sens": r["sens"], "policy": r["policy"],
                    "oculto": "", "evidencia": ("mudou depois da prova: " + ", ".join(cr["mudaram"])) if cr["mudaram"] else
                    ("o comando de verificação mudou depois da prova" if cr.get("motivo") == "comando mudou" else ""),
                    "reconferir": cr["situacao"] == "reconferir", "situacao": cr["situacao"],
                    "kind": "feature", "surgiu": "", "semana": "",
                    "feito_em": (prova.get("data") or "")[:10] if feito else "",
                }
    return cards


# ------------------------------------------------------------------ quadro.md (leitura)
CARD_RE = re.compile(r"^-\s*\[( |x|X)\]\s+(.*?)\s*$")
FIELD_RE = re.compile(r"^\s+([a-z][a-z0-9-]*)::\s*(.*)$")


def continuidade(c, project=None):
    """Das caixas `- [ ]` que um devtrack deixou abertas há pelo menos SUPERADO_DIAS (o projeto seguiu depois), quantas
    reaparecem numa sessão posterior (feitas ou reescritas) e quantas nunca mais. É a medida atrás de "a maioria dos itens
    abertos nunca reaparece", agora reproduzível. -> {projeto: {itens, reaparecem, nunca}} e o total em "_total"."""
    q = ("select t.text,t.checked,t.line,n.data,n.project,n.rel,n.kind from todos t join notes n on n.id=t.note_id "
         "where n.kind='devtrack'" + (" and n.project=?" if project else ""))
    por = defaultdict(list)
    linhas = c.execute(q, (project,) if project else ()).fetchall()
    modos = _modos(c, [r["project"] for r in linhas])
    for r in (x for x in linhas if modos[x["project"]] == "derivado"):
        por[r["project"]].append(r)
    ultimo = {r["project"]: r["d"] for r in c.execute("select project, max(data) d from notes where kind='devtrack' group by project")}
    out, tot = {}, {"itens": 0, "reaparecem": 0, "nunca": 0}
    for proj, rows in por.items():
        pj = pend.Projeto(rows, ultimo.get(proj))
        n = rea = 0
        for r in rows:
            if r["checked"] or pend.ruido(r["text"], r["kind"]):
                continue
            d0 = pend._dia(r["data"])
            if not d0 or not pj.ultimo or (pj.ultimo - d0).days < pend.SUPERADO_DIAS or len(pend.tokens(r["text"])) < 2:
                continue
            n += 1
            if pj.classificar(r["text"], r["data"], r["rel"])[0] in ("feito", "repetido"):
                rea += 1
        if n:
            out[proj] = {"itens": n, "reaparecem": rea, "nunca": n - rea}
            tot["itens"] += n
            tot["reaparecem"] += rea
            tot["nunca"] += n - rea
    out["_total"] = tot
    return out


def vault_of(c, project):
    r = c.execute("select min(vault) v from notes where project=?", (project,)).fetchone()
    return r["v"] if r and r["v"] else None


def quadro_path(vault):
    return os.path.join(vault, "quadro.md")


def parse_quadro(text):
    """-> lista de cartões {id,col,feito,titulo,prioridade,etiquetas,campos,extras} na ordem do arquivo."""
    out, col = [], None
    body = re.sub(r"\A---\r?\n.*?\r?\n---\r?\n", "", text, count=1, flags=re.S)
    for ln in body.splitlines():
        m = re.match(r"^##\s+(.+?)\s*$", ln)
        if m:
            col = _norm_col(m.group(1))
            continue
        if col is None:
            continue
        m = CARD_RE.match(ln)
        if m:
            raw = m.group(2)
            mid = re.search(r"\s\^([A-Za-z0-9-]+)\s*$", " " + raw)
            cid = mid.group(1) if mid else ""
            if mid:
                raw = (" " + raw)[:mid.start()].strip()
            tags = re.findall(r"(?<!\S)#([\w-]+)", raw)
            prio = next((t.upper() for t in tags if t.upper() in PRIORITIES), "")
            titulo = re.sub(r"(?<!\S)#[\w-]+", "", raw).strip()
            out.append({"id": cid, "col": col, "feito": m.group(1) != " ", "titulo": titulo, "prioridade": prio,
                        "etiquetas": [t for t in tags if t.upper() not in PRIORITIES], "campos": {}, "extras": []})
            continue
        f = FIELD_RE.match(ln)
        if f and out:
            out[-1]["campos"][f.group(1)] = f.group(2).strip()
        elif ln.strip() and ln.startswith((" ", "\t")) and out:
            out[-1]["extras"].append(ln.rstrip())
    return out


def load_overrides(vault):
    p = quadro_path(vault)
    if not os.path.isfile(p):
        return []
    with open(p, encoding="utf-8", errors="ignore") as fh:
        return parse_quadro(fh.read())


# ------------------------------------------------------------------ quadro (derivado + decisões)
def config_projetos(c, projects):
    """{projeto: {alerta, capacidade}} do manifesto (`quadro-alerta:` em dias, `quadro-capacidade:` por semana, 0 desliga)."""
    out = {}
    for p in projects:
        cfg = {"alerta": sm.ALERTA_DIAS, "capacidade": sm.CAPACIDADE}
        v = vault_of(c, p)
        if v and os.path.isfile(os.path.join(v, "_secondbrain.md")):
            ms = xm.manifest_scalars(v)
            for key, nome in (("alerta", "quadro_alerta"), ("capacidade", "quadro_capacidade")):
                if str(ms.get(nome, "")).isdigit():
                    cfg[key] = int(ms[nome])
        out[p] = cfg
    return out


def anotar(cards, hoje=None, cfg=None):
    """Semana efetiva, flags de prazo e janela de cada cartão (decisão 012). Dentro do prazo nunca é atrasado."""
    hoje = hoje or date.today()
    cfg = cfg or {}
    for k in cards:
        exp = k.get("semana", "")
        k["backlog"] = exp == sm.BACKLOG or (not exp and not k.get("surgiu"))
        k["semana_ef"] = "" if k["backlog"] else (exp or k.get("surgiu", ""))
        k["planejado"] = bool(exp) and exp != sm.BACKLOG
        k["fora_calendario"] = any(str(t).startswith("limpeza-") for t in (k.get("etiquetas") or []))
        k["feito_semana"] = sm._semana_de(k.get("feito_em", "")) if k["status"] == "feito" and not k["fora_calendario"] else ""
        if k["status"] in ("feito", "descartado"):
            k.update(flag="", flag_dias=None, flag_texto="", janela="")
            continue
        flag, dias, texto = sm.situacao(k.get("prazo", ""), hoje, cfg.get(k["projeto"], {}).get("alerta", sm.ALERTA_DIAS))
        k.update(flag=flag, flag_dias=dias, flag_texto=texto, janela=sm.janela(k.get("prazo", ""), hoje))
        if k.get("prazo"):
            k["parado"] = False       # com prazo quem avisa é a flag; "parado" fica para o que não tem prazo


def campos_ao_mover(k, nova_col, hoje=None):
    """Carimba `feito-em` ao concluir (e limpa ao reabrir). Decisão do usuário: a semana do calendário vem dessa data."""
    hoje = hoje or date.today()
    if nova_col == "feito" and k["status"] != "feito":
        return {"feito-em": hoje.isoformat()}
    if nova_col != "feito" and k["status"] == "feito":
        return {"feito-em": ""}
    return {}


def planejar(k, semana_txt, prazo_txt=None, hoje=None):
    """Planeja o cartão numa semana. -> (coluna, campos). Sem prazo, o prazo vira o domingo da semana; triagem vira a-fazer."""
    hoje = hoje or date.today()
    sem = sm.resolver_semana(semana_txt, hoje)
    campos = {"semana": sem}
    if sem != sm.BACKLOG:
        if prazo_txt:
            campos["prazo"] = sm.resolver_data(prazo_txt, hoje).isoformat()
        elif not k.get("prazo"):
            campos["prazo"] = sm.prazo_padrao(sem).isoformat()
    elif prazo_txt:
        campos["prazo"] = sm.resolver_data(prazo_txt, hoje).isoformat()
    col = k["status"] if k["status"] not in ("triagem", "feito", "descartado") else "a-fazer"
    return col, campos


def build(c, project=None, current_project=None, ocultos=False, hoje=None):
    """Quadro completo: cartões derivados com as decisões do quadro.md aplicadas por cima.

    Por padrão não traz os cartões ocultos (ruído, repetido, sem-sinal). `ocultos=True` traz tudo, com o motivo em `oculto`."""
    derived = derive(c, project)
    projects = [project] if project else [r["project"] for r in c.execute("select distinct project from notes order by project")]
    modos = _modos(c, projects)
    for proj in projects:
        vault = vault_of(c, proj)
        if not vault or modos[proj] == "off":
            continue
        # cartão escrito só no quadro.md herda a política do vault: sem isso o título saía para outros projetos
        pol = c.execute("select sens, policy from notes where project=? limit 1", (proj,)).fetchone()
        for pos, ov in enumerate(load_overrides(vault)):
            cid = id_atual(ov["id"], derived) if ov["id"] else card_id(proj, re.sub(r"\W+", " ", xm.strip_acc(ov["titulo"].lower())).strip()[:120])
            d = derived.get(cid)
            if d is None:
                orig = ov["campos"].get("origem", "")
                derived[cid] = {
                    "id": cid, "titulo": ov["titulo"], "status": ov["col"], "prioridade": ov["prioridade"], "tipo": "manual" if not orig else "todo",
                    "projeto": proj, "origem": {"nota": re.sub(r"[\[\]]", "", orig), "linha": 0, "data": ""} if orig else {},
                    "criado": ov["campos"].get("criado", ""), "atualizado": ov["campos"].get("atualizado", ""), "idade_dias": _age(ov["campos"].get("criado", "")),
                    "parado": False, "bloqueado_por": [x for x in [ov["campos"].get("bloqueado-por", "")] if x],
                    "relacionadas": [x.strip() for x in ov["campos"].get("relacionadas", "").split(",") if x.strip()],
                    "etiquetas": ov["etiquetas"], "modo": "derivado" if orig else "manual", "responsavel": ov["campos"].get("responsavel", ""),
                    "prazo": ov["campos"].get("prazo", ""), "verificado": ov["campos"].get("verificado", ""), "marcada": False, "orfao": bool(orig) and modos[proj] == "derivado", "status_origem": "quadro", "sens": pol["sens"], "policy": pol["policy"], "ordem": pos,
                    "oculto": "", "evidencia": "",
                    "kind": "manual", "surgiu": (lambda d: sm.semana_iso(d) if d else "")(sm.parse_data(ov["campos"].get("criado", ""))),
                    "semana": ov["campos"].get("semana", ""), "feito_em": ov["campos"].get("feito-em", ""),
                }
                continue
            if d.get("reconferir") and ov["col"] != "descartado":
                col = "revisao"        # um critério provado cujo arquivo mudou volta para Revisão, decida o quadro.md o que decidir
            elif d["status"] == "feito" and ov["col"] != "descartado":
                col = "feito"          # a origem foi concluída: concluir vale mais que o resto
            else:
                col = ov["col"]
            d.update({"semana": ov["campos"].get("semana", ""), "feito_em": ov["campos"].get("feito-em") or d.get("feito_em", ""),
                      "status": col, "oculto": "", "prioridade": ov["prioridade"] or d["prioridade"], "etiquetas": ov["etiquetas"],
                      "bloqueado_por": [x for x in [ov["campos"].get("bloqueado-por", "")] if x],
                      "relacionadas": [x.strip() for x in ov["campos"].get("relacionadas", "").split(",") if x.strip()],
                      "responsavel": ov["campos"].get("responsavel", ""), "prazo": ov["campos"].get("prazo", ""),
                      "verificado": ov["campos"].get("verificado", ""), "status_origem": "quadro", "ordem": pos})
    cards = [k for k in derived.values() if modos.get(k["projeto"], "derivado") != "off"]
    anotar(cards, hoje, config_projetos(c, {k["projeto"] for k in cards}))
    if not ocultos:
        cards = [k for k in cards if not k.get("oculto")]
    if current_project:                # privacidade: o mesmo critério do hook (nada de texto de vault 'nenhum'; 'titulos' sem origem)
        keep = []
        for k in cards:
            if k["projeto"] != current_project:
                if k.get("policy") == "nenhum":
                    continue
                if k.get("policy") == "titulos":    # o título do cartão É o texto da caixa (corpo da nota): não sai de vault restrito
                    k = dict(k, titulo="(item de vault restrito)", origem={}, relacionadas=[], bloqueado_por=[], evidencia="", etiquetas=[])
            keep.append(k)
        cards = keep
    order = {p: i for i, p in enumerate(PRIORITIES)}
    # dentro da coluna: o que alguém decidiu vem primeiro, na ordem do quadro.md; depois o derivado por prioridade e idade
    cards.sort(key=lambda k: (KEYS.index(k["status"]), 0 if k.get("ordem") is not None else 1, k.get("ordem") or 0,
                              order.get(k["prioridade"], 9), -k["idade_dias"]))
    return cards


def summary(cards):
    """Contagem por coluna; cartões ocultos não entram."""
    out = defaultdict(lambda: {k: 0 for k in KEYS})
    for k in cards:
        if not k.get("oculto"):
            out[k["projeto"]][k["status"]] += 1
    return {p: v for p, v in sorted(out.items())}


def resumo_ocultos(cards):
    """{projeto: {motivo: n}} só dos cartões ocultos e ainda abertos."""
    out = defaultdict(lambda: defaultdict(int))
    for k in cards:
        if k.get("oculto") and k["status"] not in ("feito", "descartado"):
            out[k["projeto"]][k["oculto"]] += 1
    return {p: dict(v) for p, v in sorted(out.items())}


# ------------------------------------------------------------------ escrita (sempre aditiva, com backup)
def _render_card(k):
    tags = ([k["prioridade"]] if k.get("prioridade") else []) + list(k.get("etiquetas") or [])
    line = f"- [{'x' if k['col'] == 'feito' else ' '}] {k['titulo']}" + "".join(f" #{t}" for t in tags) + f" ^{k['id']}"
    lines = [line]
    for key in ("origem", "bloqueado-por", "relacionadas", "responsavel", "prazo", "verificado", "semana", "feito-em", "criado", "atualizado"):
        v = k["campos"].get(key, "")
        if v:
            lines.append(f"  {key}:: {v}")
    lines += k.get("extras", [])
    return "\n".join(lines)


_FM_CONHECIDO = ("kanban-plugin", "schema", "tipo", "atualizado")


def sobras(text):
    """O que o parser não reconhece e a reescrita NÃO pode perder: chaves de frontmatter alheias, texto antes da primeira
    coluna, texto solto dentro de uma coluna e seções `##` que não são colunas. -> {fm, pre, soltas{col: linhas}, secoes[str]}"""
    out = {"fm": [], "pre": [], "soltas": defaultdict(list), "secoes": []}
    m = re.match(r"\A---\r?\n(.*?)\r?\n---\r?\n", text, flags=re.S)
    if m:
        out["fm"] = [ln for ln in m.group(1).splitlines() if ln.strip() and ln.split(":", 1)[0].strip() not in _FM_CONHECIDO]
    body = text[m.end():] if m else text
    col, secao = None, None
    for ln in body.splitlines():
        h = re.match(r"^##\s+(.+?)\s*$", ln)
        if h:
            col = _norm_col(h.group(1))
            secao = None if col else [ln]
            if secao:
                out["secoes"].append(secao)
            continue
        if secao is not None:
            secao.append(ln)
        elif col is None:
            if ln.strip() and not ln.startswith("> Quadro de "):
                out["pre"].append(ln.rstrip())
        elif ln.strip() and not CARD_RE.match(ln) and not ln.startswith((" ", "\t")):
            out["soltas"][col].append(ln.rstrip())
    out["secoes"] = ["\n".join(b).rstrip() for b in out["secoes"]]
    return out


def render(project, cards_by_col, resto=None):
    resto = resto or {"fm": [], "pre": [], "soltas": {}, "secoes": []}
    fm = "".join(ln + "\n" for ln in resto["fm"])
    head = f"---\nkanban-plugin: board\nschema: {SCHEMA}\ntipo: quadro\natualizado: {date.today().isoformat()}\n{fm}---\n\n"
    head += f"> Quadro de {project}. Guarda só decisões; o resto vem das caixas `- [ ]` das notas (derivado). Mover um cartão entre colunas é decidir.\n\n"
    if resto["pre"]:
        head += "\n".join(resto["pre"]) + "\n\n"
    parts = []
    for key, label in COLUMNS:
        soltas = "".join(ln + "\n" for ln in resto["soltas"].get(key, []))
        parts.append(f"## {label}\n\n" + "".join(_render_card(k) + "\n" for k in cards_by_col.get(key, [])) + soltas)
    return head + "\n".join(parts) + "".join("\n" + b + "\n" for b in resto["secoes"])


@contextlib.contextmanager
def _trava(project):
    """Uma gravação do quadro por vez (interface e terminal): a segunda espera e então lê o arquivo já atualizado."""
    d = os.path.join(BACKUP_DIR, project)
    os.makedirs(d, mode=0o700, exist_ok=True)
    with open(os.path.join(d, ".trava"), "a") as fh:
        fcntl.flock(fh, fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.flock(fh, fcntl.LOCK_UN)


def _backup_quadro(project, path):
    """Cópia do quadro.md antes de gravar: nome com microssegundos (dois movimentos no mesmo segundo não se sobrescrevem),
    modo 600 e rotação das mais antigas."""
    bdir = os.path.join(BACKUP_DIR, project)
    os.makedirs(bdir, mode=0o700, exist_ok=True)
    dest = os.path.join(bdir, f"quadro-{datetime.now():%Y%m%d-%H%M%S-%f}.md")
    shutil.copy2(path, dest)
    os.chmod(dest, 0o600)
    antigos = sorted(f for f in os.listdir(bdir) if f.startswith("quadro-") and f.endswith(".md"))
    for f in antigos[:-BACKUP_MANTER]:
        try:
            os.remove(os.path.join(bdir, f))
        except OSError:
            pass
    return dest


def _policy_gate(c, project, vault, confirmo):
    ms = xm.manifest_scalars(vault) if os.path.isfile(os.path.join(vault, "_secondbrain.md")) else {}
    if ms.get("quadro", "true") == "false" or ms.get("quadro_modo") == "off":
        raise SystemExit(f"quadro: o manifesto de {project} desliga o quadro (quadro: false). Nada foi gravado.")
    if (ms.get("sens") == "alta" or ms.get("versionado") == "true") and not confirmo:
        raise SystemExit(f"quadro: {project} é sensível ou versionado; gravar `quadro.md` exige confirmação explícita (--confirmo). Nada foi gravado.")


NOTAS_BACKUP = xm.dado("backups", "notas")
_CAIXA = re.compile(r"^(\s*[-*]\s*)\[( |x|X|-)\](\s*)(.+)$")
_MARCA = {"feito": "x", "descartado": "-"}


def _norm_txt(t):
    return re.sub(r"\W+", " ", xm.strip_acc(t.lower())).strip()[:120]


def _palavras(t):
    return {w for w in _norm_txt(t).split() if len(w) >= 4}


def _backup_nota(project, path):
    d = os.path.join(NOTAS_BACKUP, project)
    os.makedirs(d, exist_ok=True)
    shutil.copy2(path, os.path.join(d, f"{os.path.basename(path)[:60]}-{datetime.now():%Y%m%d-%H%M%S}"))


def _ajustar_caixa(project, path, linha, titulo, col, dry_run):
    """Põe a caixa de origem de acordo com a coluna: feito `[x]`, descartado `[-]`, aberto `[ ]`. Só mexe se a linha
    ainda é a mesma caixa (mesmo texto); senão procura outra com o mesmo texto; senão não toca em nada.
    Devolve (efeito|None, aviso|None)."""
    novo = _MARCA.get(col, " ")
    try:
        with open(path, encoding="utf-8") as fh:
            linhas = fh.read().splitlines(keepends=True)
    except OSError:
        return None, f"nota de origem não encontrada: {os.path.basename(path)}"
    alvo = _norm_txt(titulo)
    ordem = ([linha - 1] if 0 < linha <= len(linhas) else []) + [i for i in range(len(linhas)) if i != linha - 1]
    for i in ordem:
        m = _CAIXA.match(linhas[i].rstrip("\r\n"))
        if not m or _norm_txt(m.group(4)) != alvo:
            continue
        if m.group(2).lower() == novo:
            return None, None
        fim = linhas[i][len(linhas[i].rstrip("\r\n")):]
        linhas[i] = f"{m.group(1)}[{novo}]{m.group(3)}{m.group(4)}{fim}"
        if not dry_run:
            _backup_nota(project, path)
            tmp = path + ".sbtmp"
            with open(tmp, "w", encoding="utf-8") as fh:
                fh.write("".join(linhas))
            os.replace(tmp, path)
        return f"caixa `[{novo}]` em {os.path.basename(path)}:{i + 1}", None
    return None, f"a caixa de «{titulo[:50]}» não está mais em {os.path.basename(path)}; nada foi alterado na nota"


def _marcar_revisar(path, msg, dry_run):
    """Põe `revisar: "..."` no frontmatter do ESTADO (junta com o que já houver). O próximo /cemv-devtrack reescreve o arquivo e some."""
    with open(path, encoding="utf-8") as fh:
        texto = fh.read()
    msg = msg.replace('"', "'")[:240]
    if not texto.startswith("---\n"):
        return False
    fim = texto.find("\n---", 4)
    if fim < 0:
        return False
    fm = texto[4:fim].splitlines()
    for n, ln in enumerate(fm):
        if ln.startswith("revisar:"):
            antigo = ln.split(":", 1)[1].strip().strip('"')
            if msg in antigo:
                return False
            fm[n] = f'revisar: "{(antigo + "; " + msg)[:300]}"'
            break
    else:
        fm.append(f'revisar: "{msg}"')
    if not dry_run:
        tmp = path + ".sbtmp"
        with open(tmp, "w", encoding="utf-8") as fh:
            fh.write("---\n" + "\n".join(fm) + texto[fim:])
        os.replace(tmp, path)
    return True


def _cita(titulo, linha):
    pt = _palavras(titulo)
    return len(pt) >= 3 and len(pt & _palavras(linha)) >= max(3, int(len(pt) * 0.7 + 0.999))


def propagar(c, project, vault, changes, dry_run=False):
    """O que se decide no quadro chega onde a IA lê: a caixa na nota de origem, o ESTADO/prioridade que citam o item e o índice.
    Devolve a lista de efeitos (texto) e avisos. Cartão manual (sem origem) não tem nota para ajustar."""
    efeitos, avisos = [], []
    cartoes = derive(c, project)
    estados = [r for r in c.execute("select path, rel from notes where project=? and inactive=0 and (kind in ('estado','prioridade') or lower(rel)='estado.md')", (project,))
               if "_arquivo" not in r["rel"] and "_historico" not in r["rel"]]
    tocou = False
    for ch in changes:
        k = cartoes.get(ch["id"])
        col = ch.get("col")
        if not k or not col:
            continue
        ef, av = _ajustar_caixa(project, os.path.join(vault, k["origem"]["nota"]), k["origem"]["linha"], k["titulo"], col, dry_run)
        if av:
            avisos.append(av)
        if ef:
            efeitos.append(f"{ch['id']}: {ef}")
            tocou = True
        if col in ("feito", "descartado") or ef:
            for r in estados:
                try:
                    with open(r["path"], encoding="utf-8") as fh:
                        corpo = fh.read().split("\n---", 1)[-1]
                except OSError:
                    continue
                if any(_cita(k["titulo"], ln) for ln in corpo.splitlines()):
                    if _marcar_revisar(r["path"], f"«{k['titulo'][:60]}» foi para {LABEL.get(col, col)} no quadro em {date.today().isoformat()}", dry_run):
                        efeitos.append(f"{ch['id']}: {r['rel']} cita o item e ficou marcado `revisar`")
                        tocou = True
    if tocou and not dry_run:
        try:
            xm.index(quiet=True)
        except Exception as e:                       # o quadro já foi gravado; o índice se refaz no próximo `xmem.py index`
            avisos.append(f"índice não atualizado ({type(e).__name__}); rode `xmem.py index`")
    return efeitos, avisos


def apply_changes(c, project, changes, confirmo=False, dry_run=False, order=None, propagar_notas=True, efeitos=None):
    """changes: lista de dicts {id, titulo, col, prioridade, etiquetas, campos}. Mescla no quadro.md do projeto.
    Com `propagar_notas` (padrão), o mesmo movimento ajusta a caixa de origem, marca o ESTADO que cita o item e reindexa;
    `efeitos` (lista) recebe o que foi ou seria feito."""
    vault = vault_of(c, project)
    if not vault:
        raise SystemExit(f"quadro: projeto desconhecido: {project}")
    _policy_gate(c, project, vault, confirmo)
    if dry_run:
        return _apply(c, project, vault, changes, dry_run, order, propagar_notas, efeitos)
    with _trava(project):
        return _apply(c, project, vault, changes, dry_run, order, propagar_notas, efeitos)


def _apply(c, project, vault, changes, dry_run, order, propagar_notas, efeitos):
    path = quadro_path(vault)
    antes = os.stat(path) if os.path.isfile(path) else None
    texto_atual = ""
    if antes:
        with open(path, encoding="utf-8", errors="ignore") as fh:
            texto_atual = fh.read()
    cur = parse_quadro(texto_atual)
    resto = sobras(texto_atual)
    novos = {ch["id"] for ch in changes}
    for k in cur:                                  # id antigo (6 hex) -> id atual (10 hex), sem perder a decisão
        if k["id"]:
            k["id"] = id_atual(k["id"], novos)
    by_id = {k["id"]: k for k in cur if k["id"]}
    for ch in changes:
        old = by_id.get(ch["id"])
        if old:
            old["col"] = ch.get("col") or old["col"]
            if ch.get("prioridade") is not None:
                old["prioridade"] = ch["prioridade"]
            if ch.get("etiquetas") is not None:
                old["etiquetas"] = ch["etiquetas"]
            for key, val in (ch.get("campos") or {}).items():
                if val == "":
                    old["campos"].pop(key, None)      # campo esvaziado na interface: limpa
                else:
                    old["campos"][key] = val
            old["feito"] = old["col"] == "feito"
        else:
            nk = {"id": ch["id"], "col": ch["col"], "feito": ch["col"] == "feito", "titulo": ch["titulo"], "prioridade": ch.get("prioridade") or "",
                  "etiquetas": ch.get("etiquetas") or [], "campos": dict(ch.get("campos") or {}), "extras": []}
            nk["campos"].setdefault("criado", date.today().isoformat())
            cur.append(nk)
            by_id[nk["id"]] = nk
    cols = defaultdict(list)
    for k in cur:
        cols[k["col"]].append(k)
    for col, ids in (order or {}).items():        # reordenação: os ids dados vêm primeiro, na ordem pedida
        pos = {i: n for n, i in enumerate(ids)}
        cols[col].sort(key=lambda k: (pos.get(k["id"], len(ids)),))
    text = render(project, cols, resto)
    if dry_run:
        if propagar_notas and efeitos is not None:
            ef, av = propagar(c, project, vault, changes, dry_run=True)
            efeitos += ef + ["aviso: " + a for a in av]
        return path, text
    agora = os.stat(path) if os.path.isfile(path) else None
    if (antes is None) != (agora is None) or (antes and (antes.st_mtime_ns, antes.st_size) != (agora.st_mtime_ns, agora.st_size)):
        raise SystemExit("quadro: o quadro.md mudou enquanto era lido (outro programa gravou). Nada foi gravado; tente de novo.")
    if agora:
        _backup_quadro(project, path)
    modo = agora.st_mode & 0o777 if agora else 0o644
    fd, tmp = tempfile.mkstemp(dir=vault, prefix=".quadro-", suffix=".tmp")
    with os.fdopen(fd, "w", encoding="utf-8") as fh:
        fh.write(text)
        fh.flush()
        os.fsync(fh.fileno())
    os.chmod(tmp, modo)                  # mkstemp cria em 600; o quadro.md mantém o modo que tinha (644 para o resto do vault)
    os.replace(tmp, path)
    if propagar_notas:
        ef, av = propagar(c, project, vault, changes)
        if efeitos is not None:
            efeitos += ef + ["aviso: " + a for a in av]
    return path, text


_OPS_QUADRO = {"project": ("name",), "open": ("project", "rel"), "move": ("project", "id", "col"), "plan": ("project", "id"),
               "prazo": ("project", "id"), "graph": ("project", "rel"), "add": ("project", "titulo", "col"), "discard-old": ("project",)}


def validar_msg(m):
    """Valida, num ponto só, a mensagem que a interface manda para o quadro. -> texto do erro, ou None se está certa.
    Antes, uma mensagem malformada virava KeyError e o usuário só via que nada aconteceu."""
    if not isinstance(m, dict):
        return "mensagem inválida da interface (não é um objeto)."
    op = m.get("op")
    if op not in _OPS_QUADRO:
        return f"ação desconhecida da interface: {op!r}."
    for campo in _OPS_QUADRO[op]:
        v = m.get(campo)
        if not isinstance(v, str) or not v.strip():
            return f"ação {op!r} sem o campo obrigatório {campo!r}."
    if op in ("move", "add") and m["col"] not in KEYS:
        return f"coluna desconhecida: {m['col']!r}."
    if op == "move" and "order" in m and not (isinstance(m["order"], list) and all(isinstance(i, str) for i in m["order"])):
        return "ordem inválida: esperava uma lista de ids."
    if op == "discard-old":
        for campo in ("days", "n"):
            if campo in m:
                try:
                    int(m[campo])
                except (TypeError, ValueError):
                    return f"campo {campo!r} não é um número."
    return None


def _card_for_change(cards, cid):
    for k in cards:
        if k["id"] == cid:
            return k
    raise SystemExit(f"quadro: cartão {cid} não existe neste projeto (use `board show --project ... ` para ver os ids)")


def change_from_card(k, col, prioridade=None, etiquetas=None, campos=None):
    camp = {}
    if k.get("origem", {}).get("nota"):
        camp["origem"] = "[[" + re.sub(r"\.md$", "", k["origem"]["nota"]) + "]]"
    camp.update(campos or {})
    return {"id": k["id"], "titulo": k["titulo"], "col": col, "prioridade": prioridade, "etiquetas": etiquetas, "campos": camp}


# ------------------------------------------------------------------ quadro por convite: candidatas (só sugere)
PROPOR_DIAS = 14
PROPOR_MAX = 5
PERGUNTA = "Colocar no quadro: todas, escolher ou nenhuma?"


def _itens_secao(corpo, prefixo):
    """Itens de uma seção `## <prefixo>...` do ESTADO: listas `- x` / `1. x` e linhas soltas; ignora "nenhum"."""
    out, dentro = [], False
    for ln in corpo.splitlines():
        if ln.startswith("## "):
            dentro = xm.strip_acc(ln[3:].lower()).startswith(prefixo)
            continue
        if not dentro or not ln.strip():
            continue
        t = re.sub(r"^\s*(?:[-*]\s*(?:\[[ xX-]\]\s*)?|\d+[.)]\s*)", "", ln).strip()
        if t and not re.match(r"(?i)^(nenhum|nada|—|-)", t):
            out.append(t[:200])
    return out


def propor(c, project, dias=PROPOR_DIAS, limite=PROPOR_MAX, hoje=None):
    """Até `limite` candidatas ao quadro: o Próximo passo e os Bloqueios do ESTADO.md e as caixas abertas dos últimos `dias`
    dias, menos o que já está no quadro.md (em qualquer coluna, inclusive Descartado) ou já é cartão. Só lê; nunca grava."""
    vault = vault_of(c, project)
    if not vault or modo_quadro(c, project) == "off":
        return []
    hoje = hoje or date.today()
    ovs = load_overrides(vault)
    ja_ids = {o["id"] for o in ovs if o.get("id")}
    ja_txt = {_norm_txt(o["titulo"]) for o in ovs}
    if modo_quadro(c, project) == "derivado":
        for k in build(c, project, ocultos=True):
            ja_ids.add(k["id"])
            ja_txt.add(_norm_txt(k["titulo"]))
    cand = []
    est = xm.dentro_do_vault(vault, "ESTADO.md")
    if est and os.path.isfile(est):
        with open(est, encoding="utf-8") as fh:
            fm, corpo = xm.parse_note(fh.read())
        if not xm.estado_rascunho(fm):
            cand += [(t, "ESTADO.md (Próximo passo)") for t in _itens_secao(corpo, "proximo passo")]
            cand += [(t, "ESTADO.md (Bloqueios)") for t in _itens_secao(corpo, "bloqueio")]
    corte = (hoje - __import__("datetime").timedelta(days=dias)).isoformat()
    ult = {}
    for r in c.execute("select t.text,t.norm,t.checked,n.data,n.rel,n.kind from todos t join notes n on n.id=t.note_id where n.project=? "
                       "and n.kind in ('devtrack','checklist')", (project,)):
        if r["norm"] not in ult or (r["data"] or "") >= (ult[r["norm"]]["data"] or ""):
            ult[r["norm"]] = r
    for r in sorted(ult.values(), key=lambda r: r["data"] or "", reverse=True):
        if not r["checked"] and (r["data"] or "")[:10] >= corte and not pend.ruido(r["text"], r["kind"]):
            cand.append((pend.limpa_marcador(r["text"]), r["rel"]))
    out, vistos = [], set()
    for titulo, origem in cand:
        n = _norm_txt(titulo)
        cid = card_id(project, n)
        if not n or n in vistos or n in ja_txt or id_atual(cid, ja_ids) in ja_ids or cid in ja_ids:
            continue
        vistos.add(n)
        out.append({"id": cid, "titulo": titulo, "origem": origem})
        if len(out) >= limite:
            break
    return out


# ------------------------------------------------------------------ linha de comando
def prontos(cards):
    """Cartões que podem começar já: em A fazer, visíveis e sem bloqueio aberto (id de outro cartão ainda aberto, ou bloqueio em texto
    livre, que só sai quando alguém o limpa). Do mais urgente ao menos: prioridade, prazo, idade."""
    ids = {k["id"] for k in cards}
    abertos = {k["id"] for k in cards if k["status"] not in ("feito", "descartado")}
    out = []
    for k in cards:
        if k["status"] != "a-fazer" or k.get("oculto"):
            continue
        bloqueios = [b for x in (k.get("bloqueado_por") or []) for b in re.split(r"[,\s]+", str(x)) if b]
        if any(b in abertos or b not in ids for b in bloqueios):
            continue
        out.append(k)
    prio = {p: i for i, p in enumerate(PRIORITIES)}
    return sorted(out, key=lambda k: (prio.get(k["prioridade"], len(PRIORITIES)), k.get("prazo") or "9999", -k["idade_dias"]))


def fmt_card(k):
    pr = f"[{k['prioridade']}] " if k["prioridade"] else ""
    extra = f" · parado há {k['idade_dias']}d" if k["parado"] else ""
    orf = " (órfão)" if k["orfao"] else ""
    fl = f" · {k['flag_texto']}" if k.get("flag") in ("chegando", "hoje", "atrasado") else ""
    ver = f" · verificado: {k['verificado'][:50]}" if k.get("verificado") else ""
    rec = " · reconferir" if k.get("reconferir") else (" · sem prova" if k.get("situacao") == "sem-prova" else "")
    return f"- {k['id']} {pr}{k['titulo'][:110]} · {k['projeto']}{extra}{fl}{ver}{rec}{orf}"


def cmd(a, c):
    cur = getattr(a, "project_atual", None) or xm.detect_project(c) or None
    if cur is None and not xm.SEM_POLITICA:
        cur = "\0sem-projeto"        # fora de qualquer projeto vale a política mais restrita (falha fechada); --sem-politica libera
    sub = a.board_cmd
    if sub in ("show", "summary", "proposals", "ready"):
        todos_cards = build(c, a.project, cur, ocultos=True)
        cards = [k for k in todos_cards if not k.get("oculto")]
    if sub == "summary":
        s = summary(cards)
        oc = resumo_ocultos(todos_cards)
        if a.json:
            print(json.dumps({"schema": SCHEMA, "resumo": s, "ocultos": oc}, ensure_ascii=False, indent=1))
        else:
            for p, v in s.items():
                extra = oc.get(p)
                print(f"{p:24} " + "  ".join(f"{LABEL[k]} {n}" for k, n in v.items() if n)
                      + (f"   [ocultos {sum(extra.values())}: " + ", ".join(f"{m} {n}" for m, n in extra.items()) + "]" if extra else ""))
            if oc:
                print("\nOcultos não são apagados: `board show --ocultos` lista cada um com o motivo; `reconcile <projeto>` propõe o que fechar.")
        return
    if sub == "show":
        if a.ocultos:
            sel = [k for k in todos_cards if k.get("oculto") and k["status"] not in ("feito", "descartado")]
            if a.limit:
                sel = sel[:a.limit]
            if a.json:
                slim = [{k: v for k, v in x.items() if k not in ("sens", "policy")} for x in sel]
                print(json.dumps({"schema": SCHEMA, "cartoes": slim}, ensure_ascii=False, indent=1))
                return
            for k in sel:
                print(f"[{k['oculto']}] " + fmt_card(k) + (f"  ← {k['evidencia']}" if k.get("evidencia") else ""))
            print(f"\n{len(sel)} cartão(ões) oculto(s). Nada foi alterado.")
            return
        want = {x.strip() for x in a.status.split(",")} if a.status else None
        sel = [k for k in cards if (not want or k["status"] in want) and (a.todos or k["status"] not in ("feito", "descartado") or want)]
        if a.limit:
            sel = sel[:a.limit]
        if a.json:
            slim = [{k: v for k, v in x.items() if k not in ("sens", "policy")} for x in sel]
            print(json.dumps({"schema": SCHEMA, "colunas": KEYS, "cartoes": slim}, ensure_ascii=False, indent=1))
            return
        for key in KEYS:
            grp = [k for k in sel if k["status"] == key]
            if grp:
                print(f"\n## {LABEL[key]} ({len(grp)})")
                for k in grp:
                    print(fmt_card(k))
        return
    if sub == "ready":
        sel = prontos(cards)
        if a.limit:
            sel = sel[:a.limit]
        if a.json:
            print(json.dumps({"schema": SCHEMA, "cartoes": [{k: v for k, v in x.items() if k not in ("sens", "policy")} for x in sel]}, ensure_ascii=False, indent=1))
            return
        for k in sel:
            print(fmt_card(k))
        print(f"\n{len(sel)} cartão(ões) pronto(s) para começar (em A fazer e sem bloqueio aberto).")
        return
    if sub == "propose":
        cand = propor(c, a.project, dias=a.dias)
        if a.json:
            print(json.dumps({"projeto": a.project, "modo": modo_quadro(c, a.project), "candidatas": cand, "pergunta": PERGUNTA if cand else ""},
                             ensure_ascii=False))
            return
        if not cand:
            print("Nenhuma candidata nova para o quadro.")
            return
        for i, x in enumerate(cand, 1):
            print(f"{i}. {x['titulo'][:110]}  ({x['origem']})")
        print(PERGUNTA + " (só depois do sim: `board add`)")
        return
    if sub == "verificar":
        k = _card_for_change(build(c, a.project, ocultos=True), a.id)
        campos = {"verificado": (a.como or "").strip()}
        path, _ = apply_changes(c, a.project, [change_from_card(k, k["status"], None, None, campos)], confirmo=a.confirmo, dry_run=a.dry_run, propagar_notas=False)
        print(("[simulação] " if a.dry_run else "") + f"{a.id}: verificado = {campos['verificado'] or '(limpo)'} -> {path}")
        return
    if sub == "proposals":
        old = [k for k in cards if k["status"] == "triagem" and k["idade_dias"] >= a.older_than]
        by = defaultdict(list)
        for k in old:
            by[k["projeto"]].append(k)
        print(f"{len(old)} cartões em Triagem com {a.older_than}+ dias, em {len(by)} projetos. Nada foi gravado.")
        for p, lst in sorted(by.items(), key=lambda x: -len(x[1])):
            print(f"  {p:24} {len(lst):4}   ex.: {lst[0]['titulo'][:70]}")
        return
    if sub in ("plan", "prazo"):
        cards = build(c, a.project, ocultos=True)
        k = _card_for_change(cards, a.id)
        if k["status"] in ("feito", "descartado"):
            raise SystemExit(f"quadro: o cartão {a.id} está em {LABEL[k['status']]}; reabra antes de planejar ou dar prazo.")
        try:
            if sub == "plan":
                col, campos = planejar(k, a.semana, a.prazo)
            else:
                col = k["status"]
                campos = {"prazo": "" if a.limpar else sm.resolver_data(a.data or "", date.today()).isoformat()}
        except ValueError as e:
            raise SystemExit(f"quadro: {e}")
        path, text = apply_changes(c, a.project, [change_from_card(k, col, None, None, campos)], confirmo=a.confirmo, dry_run=a.dry_run, propagar_notas=False)
        print(("[simulação] " if a.dry_run else "") + f"{a.id}: " + ", ".join(f"{kk} = {vv or '(limpo)'}" for kk, vv in campos.items()) + f" -> {path}")
        return
    if sub in ("semana", "agenda", "revisao"):
        vis = [k for k in build(c, a.project, cur) if not k.get("oculto")]
        hoje = date.today()
        if sub == "semana":
            try:
                ult = sm.ultima_semana(vis)
                sem = sm.resolver_semana(a.semana, hoje) if a.semana else (ult or sm.semana_iso(hoje))
            except ValueError as e:
                raise SystemExit(f"quadro: {e}")
            if sem == sm.BACKLOG:
                raise SystemExit("quadro: backlog não é uma semana; use `board show` para ver o que está sem semana.")
            abertas, feitas = sm.da_semana(vis, sem)
            cap = config_projetos(c, {a.project})[a.project]["capacidade"] if a.project else 0
            n = sm.carga(vis, sem)
            cheia = bool(cap) and n > cap
            surgiram = sum(1 for k in vis if k.get("surgiu") == sem)
            at = sum(1 for k in abertas if k["flag"] == "atrasado")
            ch_ = sum(1 for k in abertas if k["flag"] in ("chegando", "hoje"))
            if a.json:
                slim = lambda xs: [{kk: vv for kk, vv in x.items() if kk not in ("sens", "policy")} for x in xs]
                print(json.dumps({"schema": SCHEMA, "semana": sem, "rotulo": sm.rotulo(sem), "ultima_semana": ult, "hoje": hoje.isoformat(),
                                  "planejados": n, "capacidade": cap, "cheia": cheia, "surgiram": surgiram, "atrasados": at, "chegando": ch_,
                                  "abertas": slim(abertas), "feitas": slim(feitas)}, ensure_ascii=False, indent=1))
                return
            print(f"# Semana {sem} ({sm.rotulo(sem)})" + (f" · {a.project}" if a.project else " · todos os projetos") + ("   [última com registro]" if sem == ult else ""))
            print(f"Planejados {n}" + (f"/{cap}" if cap else "") + ("  ⚠ semana cheia" if cheia else "")
                  + f" · Surgiram {surgiram} · Feitos {len(feitas)} · Atrasados {at} · Chegando {ch_}")
            for key in KEYS[:5]:
                grp = [k for k in abertas if k["status"] == key]
                if grp:
                    print(f"\n## {LABEL[key]} ({len(grp)})")
                    for k in grp:
                        print(fmt_card(k))
            if feitas:
                print(f"\n## Feitas nesta semana ({len(feitas)})")
                for k in feitas[:30]:
                    print(fmt_card(k))
            if not abertas and not feitas:
                print("\n(nada nesta semana)")
            return
        if sub == "agenda":
            abertos = [k for k in vis if k["status"] not in ("feito", "descartado")]
            por = {j: sorted([k for k in abertos if k["janela"] == j], key=lambda k: (k.get("prazo") or "9999", k["prioridade"] or "P9")) for j, _ in sm.JANELAS}
            if a.json:
                print(json.dumps({"schema": SCHEMA, "hoje": hoje.isoformat(), "janelas": [{"janela": j, "rotulo": r, "n": len(por[j]),
                                  "cartoes": [{kk: vv for kk, vv in x.items() if kk not in ("sens", "policy")} for x in por[j]]} for j, r in sm.JANELAS]},
                                 ensure_ascii=False, indent=1))
                return
            print(f"# Agenda ({hoje.isoformat()})" + (f" · {a.project}" if a.project else " · todos os projetos"))
            for j, r in sm.JANELAS:
                grp = por[j]
                print(f"\n## {r} ({len(grp)})")
                for k in grp[:15]:
                    print(fmt_card(k) + (f"  [{k['prazo']}]" if k.get("prazo") else ""))
                if len(grp) > 15:
                    print(f"  … e mais {len(grp) - 15}")
            return
        props = sm.propostas_revisao(vis, hoje)
        if a.json:
            print(json.dumps({"schema": SCHEMA, "hoje": hoje.isoformat(), "propostas": props}, ensure_ascii=False, indent=1))
            return
        if not a.aplicar:
            print(f"# Revisão semanal ({hoje.isoformat()}): {len(props)} cartão(ões) abertos em semanas que já passaram. Nada foi movido.")
            for crit, rot in (("prazo-futuro", "Segue o prazo (pode aplicar)"), ("em-andamento", "Em andamento (pode aplicar)"), ("prazo-vencido", "Prazo venceu"),
                              ("bloqueado", "Bloqueado"), ("sem-prazo", "Sem prazo: você decide")):
                grp = [p for p in props if p["criterio"] == crit]
                if grp:
                    print(f"\n## {rot} ({len(grp)})")
                    for p in grp[:12]:
                        print(f"- {p['id']} {p['projeto']} {p['de']}" + (f" -> {p['para']}" if p["para"] else "") + f"  {p['titulo'][:80]}\n    {p['texto']}")
                    if len(grp) > 12:
                        print(f"  … e mais {len(grp) - 12}")
            print("\n`board revisao --aplicar --sim` move só os que têm critério mecânico (prazo futuro e em andamento).")
            return
        mec = [p for p in props if p["mecanica"]]
        if not mec:
            print("nada mecânico para aplicar")
            return
        if not a.sim and not a.dry_run:
            raise SystemExit(f"quadro: {len(mec)} cartões mudariam de semana. Confirme com --sim (ou veja antes com --dry-run). Nada foi gravado.")
        por_proj = defaultdict(list)
        for p in mec:
            por_proj[p["projeto"]].append(p)
        by_id = {k["id"]: k for k in vis}
        for proj, lst in por_proj.items():
            chs = [change_from_card(by_id[p["id"]], by_id[p["id"]]["status"], None, None, {"semana": p["para"]}) for p in lst]
            path, _ = apply_changes(c, proj, chs, confirmo=a.confirmo, dry_run=a.dry_run, propagar_notas=False)
            print(("[simulação] " if a.dry_run else "") + f"{proj}: {len(chs)} cartão(ões) -> {path}")
        return
    if sub in ("move", "add", "discard"):
        proj = a.project
        cards = build(c, proj)
        if sub == "move":
            if a.coluna not in KEYS:
                raise SystemExit(f"coluna inválida: {a.coluna} (use: {', '.join(KEYS)})")
            k = _card_for_change(cards, a.id)
            campos = {}
            if a.bloqueado_por:
                campos["bloqueado-por"] = a.bloqueado_por
            campos.update(campos_ao_mover(k, a.coluna))
            ch = [change_from_card(k, a.coluna, a.prioridade, a.etiqueta if a.etiqueta is not None else None, campos)]
        elif sub == "add":
            nid = "m" + hashlib.sha1(f"{proj}\0{a.titulo}\0{datetime.now().isoformat()}".encode()).hexdigest()[:6]
            campos = {"origem": a.origem} if a.origem else {}
            if getattr(a, "responsavel", None):
                campos["responsavel"] = a.responsavel
            if getattr(a, "prazo", None):
                try:
                    campos["prazo"] = sm.resolver_data(a.prazo, date.today()).isoformat()
                except ValueError as e:
                    raise SystemExit(f"quadro: {e}")
            ch = [{"id": nid, "titulo": a.titulo, "col": a.coluna, "prioridade": a.prioridade, "etiquetas": a.etiqueta or [], "campos": campos}]
        else:
            if a.ids:
                ch = [change_from_card(_card_for_change(cards, i), "descartado") for i in a.ids]
            else:
                ch = [change_from_card(k, "descartado") for k in cards if k["status"] == "triagem" and k["idade_dias"] >= a.older_than]
            if not ch:
                print("nada para descartar")
                return
            if not a.sim and not a.dry_run:
                raise SystemExit(f"quadro: {len(ch)} cartões iriam para Descartado em {proj}. Confirme com --sim (ou veja antes com --dry-run). Nada foi gravado.")
        efs = []
        path, text = apply_changes(c, proj, ch, confirmo=a.confirmo, dry_run=a.dry_run, propagar_notas=not a.sem_propagar, efeitos=efs)
        print(("[simulação] " if a.dry_run else "") + f"{len(ch)} cartão(ões) -> {path}")
        if sub == "add":
            print(f"id: {ch[0]['id']}")
        for e in efs:
            print("  " + e)
        if a.dry_run:
            print(text[:1500])
        return


def add_parser(sp):
    s = sp.add_parser("board", help="quadro kanban (cartões derivados + quadro.md por projeto)")
    bs = s.add_subparsers(dest="board_cmd", required=True)
    x = bs.add_parser("show"); x.add_argument("--project"); x.add_argument("--status"); x.add_argument("--limit", type=int, default=0)
    x.add_argument("--todos", action="store_true", help="inclui Feito e Descartado"); x.add_argument("--json", action="store_true"); x.add_argument("--project-atual")
    x.add_argument("--ocultos", action="store_true", help="lista só os cartões ocultos (ruído, repetido, sem-sinal) com o motivo")
    x = bs.add_parser("summary"); x.add_argument("--project"); x.add_argument("--json", action="store_true"); x.add_argument("--project-atual")
    x = bs.add_parser("proposals"); x.add_argument("--project"); x.add_argument("--older-than", type=int, default=TRIAGE_DAYS); x.add_argument("--project-atual")
    x = bs.add_parser("plan", help="planeja o cartão numa semana (esta, proxima, AAAA-Www, backlog)")
    x.add_argument("project"); x.add_argument("id"); x.add_argument("--semana", required=True); x.add_argument("--prazo", help="AAAA-MM-DD, hoje, amanha, +3d, fim-da-semana (padrão: domingo da semana)")
    x.add_argument("--dry-run", action="store_true"); x.add_argument("--confirmo", action="store_true", help="vault sensível ou versionado")
    x = bs.add_parser("prazo", help="define ou limpa o prazo de um cartão")
    x.add_argument("project"); x.add_argument("id"); x.add_argument("data", nargs="?"); x.add_argument("--limpar", action="store_true")
    x.add_argument("--dry-run", action="store_true"); x.add_argument("--confirmo", action="store_true", help="vault sensível ou versionado")
    x = bs.add_parser("ready", help="cartões que podem começar já: em A fazer e sem bloqueio aberto, do mais urgente ao menos")
    x.add_argument("--project"); x.add_argument("--limit", type=int, default=0); x.add_argument("--json", action="store_true"); x.add_argument("--project-atual")
    x = bs.add_parser("propose", help="até 5 candidatas ao quadro (ESTADO e caixas recentes que ainda não estão nele); só sugere, nunca grava")
    x.add_argument("project"); x.add_argument("--dias", type=int, default=PROPOR_DIAS); x.add_argument("--json", action="store_true")
    x = bs.add_parser("verificar", help="registra como o cartão foi verificado (comando ou teste); sem texto, limpa")
    x.add_argument("project"); x.add_argument("id"); x.add_argument("como", nargs="?")
    x.add_argument("--dry-run", action="store_true"); x.add_argument("--confirmo", action="store_true", help="vault sensível ou versionado")
    x = bs.add_parser("semana", help="calendário: abertos e feitos da semana (padrão: a última com registro)")
    x.add_argument("--project"); x.add_argument("--semana"); x.add_argument("--json", action="store_true"); x.add_argument("--project-atual")
    x = bs.add_parser("agenda", help="janelas por prazo: atrasadas, hoje, esta semana, próxima, adiante, sem prazo")
    x.add_argument("--project"); x.add_argument("--json", action="store_true"); x.add_argument("--project-atual")
    x = bs.add_parser("revisao", help="revisão semanal: propõe o que fazer com os abertos de semanas que passaram")
    x.add_argument("--project"); x.add_argument("--json", action="store_true"); x.add_argument("--project-atual")
    x.add_argument("--aplicar", action="store_true", help="aplica só os de critério mecânico"); x.add_argument("--sim", action="store_true")
    x.add_argument("--dry-run", action="store_true"); x.add_argument("--confirmo", action="store_true", help="vault sensível ou versionado")
    for name in ("move", "add", "discard"):
        x = bs.add_parser(name); x.add_argument("project")
        x.add_argument("--dry-run", action="store_true"); x.add_argument("--confirmo", action="store_true", help="vault sensível ou versionado")
        x.add_argument("--sem-propagar", action="store_true", help="só grava o quadro.md; não ajusta a caixa da nota nem marca o ESTADO")
        if name == "move":
            x.add_argument("id"); x.add_argument("coluna"); x.add_argument("--prioridade", choices=PRIORITIES); x.add_argument("--etiqueta", action="append")
            x.add_argument("--bloqueado-por")
        elif name == "add":
            x.add_argument("titulo"); x.add_argument("--coluna", default="a-fazer"); x.add_argument("--prioridade", choices=PRIORITIES)
            x.add_argument("--etiqueta", action="append"); x.add_argument("--origem")
            x.add_argument("--prazo", help="AAAA-MM-DD, hoje, amanha, +3d, fim-da-semana"); x.add_argument("--responsavel")
        else:
            x.add_argument("ids", nargs="*"); x.add_argument("--older-than", type=int, default=TRIAGE_DAYS)
            x.add_argument("--sim", action="store_true", help="confirma a gravação em lote")
    return s
