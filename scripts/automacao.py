#!/usr/bin/env python3
"""Automação que só propõe: rascunhos de devtrack e de ESTADO a partir do git, "feito" proposto para pendências que o git
confirma, avisos de fato velho e de spec parada, revisão semanal (para agendar) e migração de vault antigo com cópia antes.

Nunca automatiza: gravar memória, mudar status por passo manual, rodar comando novo ou alterado, apagar ou substituir nota,
commitar ou publicar. Os rascunhos saem na tela; quem grava é o dono (ou a skill, depois do sim dele).

Uso (via xmem):
  xmem.py auto rascunho-devtrack [projeto]     xmem.py auto rascunho-estado [projeto]
  xmem.py auto avisos [projeto] [--json]       xmem.py auto semanal [projeto] [--json]
  xmem.py auto migrar <vault> [--sim]          (cópia completa do vault antes; sem --sim só mostra o plano)
"""
import json
import os
import re
import shutil
import subprocess
import sys
from datetime import date, datetime

xm = sys.modules.get("xmem") or sys.modules.get("__main__")
if not hasattr(xm, "detect_project"):
    import xmem as xm  # noqa: E402
import painel  # noqa: E402
import specs  # noqa: E402

DIAS_ESTADO = 14          # ESTADO.md mais velho que isso, com commits depois, é fato velho
DIAS_SPEC = 30            # spec com critério aberto e sem prova nem mudança há tanto tempo está parada


def _git(cwd, *args):
    try:
        r = subprocess.run(["git", "-C", cwd, *args], capture_output=True, text=True, timeout=5)
        return r.stdout.strip() if r.returncode == 0 else ""
    except (OSError, subprocess.SubprocessError):
        return ""


def _vault(c, projeto):
    r = c.execute("select min(vault) v from notes where project=?", (projeto,)).fetchone()
    if not r or not r["v"]:
        raise SystemExit(f"auto: projeto desconhecido: {projeto}")
    return r["v"]


def rascunho_devtrack(c, projeto, hoje=None):
    """Rascunho do devtrack da sessão: commits desde o último devtrack, arquivos tocados e a situação das specs.
    O resumo e o que ficou aberto são do dono: saem como [NEEDS CLARIFICATION]. Sem caixas (o quadro as leria)."""
    hoje = hoje or date.today()
    vault = _vault(c, projeto)
    proj = os.path.dirname(vault)
    ult = c.execute("select max(data) d from notes where project=? and kind='devtrack'", (projeto,)).fetchone()["d"] or ""
    desde = (ult or "")[:10]
    log = _git(proj, "log", "--format=%h %s", *([f"--since={desde} 23:59"] if desde else ["-15"])).splitlines()[:30]
    arqs = _git(proj, "diff", "--stat", "--stat-width=100", f"HEAD~{max(1, len(log))}", "HEAD").splitlines()[-12:] if len(log) > 1 else \
        _git(proj, "show", "--stat", "--format=", "HEAD").splitlines()[-12:]
    sit = specs.situacao(vault)
    linhas_specs = [f"- {s['titulo']}: " + ", ".join(f"{v} {k}" for k, v in s["resumo"].items() if v) for s in sit]
    out = ["---", "tipo: devtrack", f"data: {hoje.isoformat()}", "resumo: \"[NEEDS CLARIFICATION: uma frase do que mudou e do que ficou aberto]\"", "origem: rascunho do git (xmem.py auto rascunho-devtrack)", "---", "",
           f"# {hoje.isoformat()} — [NEEDS CLARIFICATION: título]", "", f"## Commits desde o último devtrack ({desde or 'nenhum'})", ""]
    out += [f"- `{ln}`" for ln in log] or ["- (nenhum commit)"]
    out += ["", "## Arquivos tocados", "", "```", *arqs, "```", "", "## Specs", ""] + (linhas_specs or ["- (nenhuma spec com critérios)"])
    out += ["", "## Status", "", "[NEEDS CLARIFICATION: o que ficou aberto; confirme com o usuário antes de gravar]", ""]
    return "\n".join(out)


def rascunho_estado(c, projeto, hoje=None):
    """Rascunho do ESTADO.md a partir do painel (`status: rascunho`: o hook avisa e o /cemv-devtrack reescreve)."""
    hoje = hoje or date.today()
    d = painel.painel(c, projeto)
    e, q = d["estado"], d["quadro"]
    agora = e.get("agora") or "[NEEDS CLARIFICATION: em que ponto o trabalho está]"
    prox = e.get("proximo_passo") or (q["prontos"][0]["titulo"] if q["prontos"] else "[NEEDS CLARIFICATION: próximo passo]")
    bloq = "; ".join(q["bloqueado"]) or "nenhum registrado"
    return "\n".join(["---", "tipo: estado", f"atualizado: {hoje.isoformat()}", "status: rascunho", "---", "", f"# Estado — {projeto}", "",
                      "## Agora", agora, "", "## Próximo passo", prox, "", "## Bloqueios e dependências", f"- {bloq}", "",
                      f"(Último devtrack: {d['devtrack'].get('data', '?')} — {d['devtrack'].get('titulo', '?')}. Rascunho: confira antes de gravar.)", ""])


def avisos(c, projeto, hoje=None):
    """Fato velho (ESTADO desatualizado com commits depois, revisão vencida) e spec parada. Só leitura."""
    hoje = hoje or date.today()
    vault = _vault(c, projeto)
    proj = os.path.dirname(vault)
    out = []
    est = painel._estado(vault)
    try:
        idade = (hoje - date.fromisoformat(est.get("atualizado", "")[:10])).days
    except ValueError:
        idade = None
    if est and idade is not None and idade > DIAS_ESTADO:
        n = len(_git(proj, "log", "--format=%h", f"--since={est['atualizado'][:10]} 23:59").splitlines())
        if n:
            out.append(f"ESTADO.md tem {idade} dias e o projeto teve {n} commit(s) depois: fato velho, rode /cemv-devtrack.")
    for chave in ("revisar-em", "valido-ate"):
        for r in c.execute("select n.rel, m.v from notes n join meta m on m.k='fm:' || n.id where n.project=? and n.inactive=0", (projeto,)):
            try:
                v = json.loads(r["v"]).get(chave, "")
                if v and date.fromisoformat(str(v)[:10]) < hoje:
                    out.append(f"{r['rel']}: {chave} vencido em {str(v)[:10]}.")
            except (ValueError, TypeError):
                continue
    pv = specs.provas(vault)
    for s in specs.situacao(vault):
        abertos = [cr for cr in s["criterios"] if cr["situacao"] in ("pendente", "em-progresso")]
        if not abertos:
            continue
        ultimas = [((pv.get(s["rel"]) or {}).get(cr["ca"]) or {}).get("ultima", {}).get("data", "")[:10] for cr in s["criterios"]]
        mt = datetime.fromtimestamp(os.path.getmtime(os.path.join(vault, s["rel"]))).date().isoformat()
        ref = max([x for x in ultimas if x] + [mt])
        dias = (hoje - date.fromisoformat(ref)).days
        if dias > DIAS_SPEC:
            num = f"{s['numero']:03d}" if s["numero"] is not None else s["rel"]
            out.append(f"Spec {num} parada há {dias} dias com {len(abertos)} critério(s) aberto(s): retome ou descarte os critérios.")
    return list(dict.fromkeys(out))


def feito_proposto(c, projeto):
    """Pendências que o git confirma (nível A do reconcile): só proposta; quem fecha é `xmem.py reconcile --aplicar A --sim`."""
    try:
        import reconcile
        import _vault
        repos = [r for r in _vault.read_repos(_vault_de(c, projeto)) if r["valido"] and r["papel"] == "ativo"]
        if not repos:
            return []
        props, _ = reconcile.propor(c, projeto, repos)
        return [{"id": p["id"], "titulo": p["titulo"][:100], "nivel": p["nivel"]} for p in props if p["nivel"] == "A"][:10]
    except Exception:  # noqa: BLE001  proposta é bônus: sem git ou sem repositório, fica vazio
        return []


def _vault_de(c, projeto):
    return _vault(c, projeto)


def relatorio_markdown(vault):
    return specs.relatorio_markdown(vault)


def migrar(vault, sim=False):
    """Vault sem manifesto: copia o vault inteiro para fora dele e só então grava o manifesto inferido.
    Sem `sim`, devolve o plano (texto) e não toca em nada."""
    vault = os.path.abspath(vault)
    if os.path.isfile(os.path.join(vault, "_secondbrain.md")):
        raise SystemExit("auto migrar: o vault já tem _secondbrain.md; nada a migrar.")
    dest = os.path.join(specs.dados(), "backups", "migracao", f"{os.path.basename(vault)}-{datetime.now():%Y%m%d-%H%M%S}")
    plano = (f"Plano: 1) copia completa de {vault} para {dest}; 2) inferir o manifesto (infer_manifest.py) e gravar só o "
             "_secondbrain.md. Nada é movido, renomeado ou apagado. Confirme com --sim.")
    if not sim:
        return plano
    shutil.copytree(vault, dest)
    r = subprocess.run([sys.executable, "-I", os.path.join(os.path.dirname(os.path.abspath(__file__)), "infer_manifest.py"), vault, "--write"],
                       capture_output=True, text=True, timeout=60)
    if r.returncode != 0:
        raise SystemExit(f"auto migrar: a inferência falhou (a cópia ficou em {dest}): {r.stderr.strip()[:300]}")
    return {"copia": dest, "manifesto": os.path.join(vault, "_secondbrain.md")}


def migrar_dados(sim=False):
    """~/.local/share/secondbrain -> ~/.local/share/cemv, arquivo por arquivo: só copia o que ainda não existe no novo;
    nunca sobrescreve nem apaga. Sem `sim`, devolve só o plano."""
    import _vault
    plano = _vault.plano_migracao_dados()
    if sim:
        for o, d in plano:
            os.makedirs(os.path.dirname(d), mode=0o700, exist_ok=True)
            shutil.copy2(o, d)
    return plano


def cmd(a, c):
    sub = a.auto_cmd
    if sub == "migrar-dados":
        import _vault
        plano = migrar_dados(sim=a.sim)
        if not plano:
            print(f"nada a copiar de {_vault.pasta_dados(True)} para {_vault.pasta_dados()}")
            return
        print(("copiado" if a.sim else "plano (nada foi copiado; confirme com --sim)") + f": {len(plano)} arquivo(s) de "
              f"{_vault.pasta_dados(True)} para {_vault.pasta_dados()}. A pasta antiga fica intacta.")
        for o, _ in plano[:30]:
            print("- " + os.path.relpath(o, _vault.pasta_dados(True)))
        if len(plano) > 30:
            print(f"- … mais {len(plano) - 30}")
        return
    if sub == "migrar":
        r = migrar(a.vault, sim=a.sim)
        print(r if isinstance(r, str) else f"cópia: {r['copia']}\nmanifesto gravado: {r['manifesto']}")
        return
    projeto = getattr(a, "project", None) or xm.detect_project(c)
    if not projeto:
        raise SystemExit("auto: não sei qual é o projeto (rode na pasta dele ou passe o nome)")
    if sub == "rascunho-devtrack":
        print(rascunho_devtrack(c, projeto) + "\n(rascunho: nada foi gravado; mostre ao usuário e grave só com o sim)")
    elif sub == "rascunho-estado":
        print(rascunho_estado(c, projeto) + "\n(rascunho: nada foi gravado; mostre ao usuário e grave só com o sim)")
    elif sub in ("avisos", "semanal"):
        d = {"projeto": projeto, "avisos": avisos(c, projeto)}
        if sub == "semanal":
            d["feito_proposto"] = feito_proposto(c, projeto)
            d["specs"] = painel.painel(c, projeto)["specs"]
        if getattr(a, "json", False):
            print(json.dumps(d, ensure_ascii=False, indent=1))
            return
        print(f"## {'Revisão semanal' if sub == 'semanal' else 'Avisos'} — {projeto}")
        print("\n".join(f"- {x}" for x in d["avisos"]) or "- nenhum aviso")
        if sub == "semanal":
            fp = d["feito_proposto"]
            print(f"\nO git confirma {len(fp)} pendência(s) (proposta; feche com `xmem.py reconcile {projeto} --aplicar A --sim`):")
            print("\n".join(f"- {x['id']} {x['titulo']}" for x in fp) or "- nenhuma")


def add_parser(sp):
    s = sp.add_parser("auto", help="rascunhos do git, avisos, revisão semanal e migração com cópia: só propõe")
    ss = s.add_subparsers(dest="auto_cmd", required=True)
    for nome in ("rascunho-devtrack", "rascunho-estado", "avisos", "semanal"):
        x = ss.add_parser(nome)
        x.add_argument("project", nargs="?")
        x.add_argument("--json", action="store_true")
    x = ss.add_parser("migrar-dados", help="copia os dados locais de ~/.local/share/secondbrain para ~/.local/share/cemv; só com --sim")
    x.add_argument("--sim", action="store_true")
    x = ss.add_parser("migrar", help="vault sem manifesto: cópia completa antes, depois o manifesto inferido (só com --sim)")
    x.add_argument("vault"); x.add_argument("--sim", action="store_true")
