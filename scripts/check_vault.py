#!/usr/bin/env python3
"""Verifica a integridade de um vault SecondBrain (somente leitura, sem modelo).

Confere: manifesto x pastas reais, [[links]], frontmatter, INDEX.md, ESTADO.md,
os caminhos citados no CLAUDE.md do projeto e no MEMORY.md da memória, e o ciclo de vida das notas de conhecimento
(nota vigente que cita nota substituída, `revisar-em`/`valido-ate` vencido, nota sem `resumo`) e se o frontmatter é lido
igual com e sem PyYAML.
Uso: check_vault.py <vault> [--json]
     check_vault.py --nota <arquivo.md>     confere UMA nota recém-gravada (frontmatter, status, número, links, segredos); sai com 1 se houver erro
"""
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _vault import (INACTIVE_STATUS, SEGREDOS_ALTA, SKIP_DIRS, divergencias_frontmatter, md_files, numero_da_nota,  # noqa: E402
                    numeros_citados, parse_frontmatter, read_manifest)

LINK = re.compile(r"!?\[\[([^\]\n]+?)\]\]")
FENCE = re.compile(r"```.*?```|`[^`\n]+`", re.S)


def mem_dir(project):
    return os.path.expanduser("~/.claude/projects/" + re.sub(r"[^A-Za-z0-9]", "-", project) + "/memory")


def all_notes(vault):
    out = []
    for root, dirs, files in os.walk(vault):
        dirs[:] = [d for d in dirs if d not in SKIP_DIRS and not d.startswith(".")]
        out += [os.path.join(root, f) for f in files if f.endswith(".md")]
    return out


def build_index(vault):
    """Conjuntos para resolver wikilinks no estilo do Obsidian."""
    rels, base = set(), {}
    for root, dirs, files in os.walk(vault):
        dirs[:] = [d for d in dirs if d not in SKIP_DIRS and not d.startswith(".")]
        for f in files:
            rel = os.path.relpath(os.path.join(root, f), vault)
            rels.add(rel.lower())
            stem = f[:-3] if f.endswith(".md") else f
            base.setdefault(stem.lower(), set()).add(rel.lower())
            base.setdefault(f.lower(), set()).add(rel.lower())
    return rels, base


def resolves(target, rels, base):
    t = target.split("|")[0].split("#")[0].strip().replace("\\", "")
    if not t:
        return True  # [[#cabeçalho]] ou vazio
    t = t.lower()
    cands = [t, t + ".md"]
    if any(c in rels for c in cands):
        return True
    stem = os.path.basename(t)
    stem = stem[:-3] if stem.endswith(".md") else stem
    hits = base.get(stem, set()) | base.get(os.path.basename(t), set())
    if "/" in t:
        suffix = t if t.endswith(".md") else t + ".md"
        return any(h.endswith("/" + suffix) or h == suffix for h in hits)
    return bool(hits)


def broken_links(vault):
    rels, base = build_index(vault)
    bad = []
    for p in all_notes(vault):
        try:
            text = open(p, encoding="utf-8", errors="ignore").read()
        except OSError:
            continue
        body = FENCE.sub("", text)
        for m in LINK.finditer(body):
            if not resolves(m.group(1), rels, base):
                bad.append((os.path.relpath(p, vault), m.group(1)))
    return bad


def bad_frontmatter(vault):
    bad = []
    for p in all_notes(vault):
        try:
            head = open(p, encoding="utf-8", errors="ignore").read(6000)
        except OSError:
            continue
        if head.startswith("---") and not re.match(r"---\r?\n.*?\r?\n---", head, re.S):
            bad.append(os.path.relpath(p, vault))
    return bad


CONHECIMENTO = ("decisoes", "features", "rfcs")         # papéis cujas notas têm ciclo de vida (vigente, substituída, revisão)
ESTADO_MAX_LINHAS = 40                                  # references/estado-format.md
MEMORIA_MAX_LINHAS, MEMORIA_MAX_BYTES = 200, 25_000     # o que o Claude Code carrega do MEMORY.md


def _inativa(fm):
    st = str(fm.get("status", "")).strip().lower()
    return any(st.startswith(x) for x in INACTIVE_STATUS) or bool(str(fm.get("substituida-por", "")).strip())


def _substituida(fm):
    st = str(fm.get("status", "")).strip().lower()
    return st.startswith(("substitu", "obsolet", "superseded")) or bool(str(fm.get("substituida-por", "")).strip())


def _alvo(target, rels, base):
    """rel (minúsculo) a que um [[link]] se refere, ou None se não existe ou é ambíguo."""
    t = target.split("|")[0].split("#")[0].strip().replace("\\", "").lower()
    if not t:
        return None
    for c in (t, t + ".md"):
        if c in rels:
            return c
    hits = base.get(os.path.basename(t[:-3] if t.endswith(".md") else t), set())
    return next(iter(hits)) if len(hits) == 1 else None


def ciclo_de_vida(vault, hoje=None):
    """Achados sobre as notas de conhecimento (decisões, features, RFCs) e sobre o frontmatter, só leitura:
    vigente_cita_substituida, revisao_vencida, sem_resumo, frontmatter_divergente."""
    from datetime import date
    hoje = hoje or date.today()
    out = {"vigente_cita_substituida": [], "revisao_vencida": [], "sem_resumo": [], "frontmatter_divergente": []}
    try:
        papeis = read_manifest(vault)[0]
    except (OSError, SystemExit):
        papeis = {}
    dirs = [papeis[r].rstrip("/") + "/" for r in CONHECIMENTO if papeis.get(r, "").endswith("/")]
    rels, base = build_index(vault)
    notas = {}
    for p in all_notes(vault):
        try:
            texto = open(p, encoding="utf-8", errors="ignore").read()
        except OSError:
            continue
        rel = os.path.relpath(p, vault)
        fm, corpo = parse_frontmatter(texto)
        notas[rel.lower()] = (rel, fm, corpo)
        dv = divergencias_frontmatter(texto)
        if dv:
            out["frontmatter_divergente"].append((rel, dv))
    for rl, (rel, fm, corpo) in sorted(notas.items()):
        if not any(rel.startswith(d) for d in dirs) or _inativa(fm):
            continue
        for chave in ("valido-ate", "revisar-em"):
            try:
                d = date.fromisoformat(str(fm.get(chave) or "")[:10])
            except ValueError:
                continue
            if d < hoje:
                out["revisao_vencida"].append((rel, chave, d.isoformat()))
        if not (str(fm.get("resumo") or fm.get("description") or "").strip()):
            out["sem_resumo"].append(rel)
        minha, subst = numero_da_nota(rel), str(fm.get("substitui", ""))
        for m in LINK.finditer(FENCE.sub("", corpo)):
            alvo = _alvo(m.group(1), rels, base)
            if not alvo or alvo == rl or alvo not in notas:
                continue
            t_rel, t_fm, _ = notas[alvo]
            if not _substituida(t_fm):
                continue
            t_num = numero_da_nota(t_rel)
            por = str(t_fm.get("substituida-por", "")) + " " + str(t_fm.get("status", ""))
            if (t_num is not None and t_num in numeros_citados(subst)) or os.path.basename(t_rel)[:-3].lower() in subst.lower():
                continue                    # esta nota declara que substitui aquela: citar é o ponto
            if (minha is not None and minha in numeros_citados(por)) or os.path.basename(rel)[:-3].lower() in por.lower():
                continue                    # aquela diz que foi substituída por esta
            out["vigente_cita_substituida"].append((rel, t_rel))
    return out


STATUS_DECISAO = ("proposta", "aceita", "rejeitada", "obsoleta", "substituida", "substituída")
TIPOS_COM_DATA = ("decisao", "feature", "rfc", "postmortem", "devtrack")
TIPOS_COM_RESUMO = ("decisao", "feature", "rfc", "postmortem", "devtrack")


def _vault_de(caminho):
    d = os.path.dirname(os.path.abspath(caminho))
    for _ in range(8):
        if os.path.isfile(os.path.join(d, "_secondbrain.md")):
            return d
        if os.path.dirname(d) == d:
            return None
        d = os.path.dirname(d)
    return None


def validar_nota(caminho, hoje=None):
    """Confere uma nota recém-gravada, só leitura. Devolve (erros, avisos), listas de texto.
    Erros: sem frontmatter ou sem fechamento, sem `tipo`, `data` inválida, `status` fora da lista (decisão), número repetido na pasta,
    `substitui`/`substituida-por` apontando para número que não existe, possível segredo. Avisos: sem `resumo`, link que não resolve,
    substituída sem `substituida-por`, feature sem coluna Verificação ou com [NEEDS CLARIFICATION] aberto."""
    from datetime import date
    erros, avisos = [], []
    try:
        texto = open(caminho, encoding="utf-8").read()
    except OSError as e:
        return [f"não consegui ler: {e}"], []
    if not re.match(r"---\r?\n(.*?)\r?\n---", texto, re.S):
        return ["sem frontmatter (ou sem o `---` que o fecha)"], []
    fm, corpo = parse_frontmatter(texto)
    tipo = str(fm.get("tipo", "")).strip()
    if not tipo:
        erros.append("falta `tipo:` no frontmatter")
    if tipo in TIPOS_COM_DATA:
        try:
            date.fromisoformat(str(fm.get("data", ""))[:10])
        except ValueError:
            erros.append(f"`data:` ausente ou inválida ({fm.get('data', '')!r}); use AAAA-MM-DD")
    if tipo in TIPOS_COM_RESUMO and not str(fm.get("resumo") or fm.get("description") or "").strip():
        avisos.append("sem `resumo:` (uma frase: é o que a busca e o hook leem primeiro)")
    pasta, nome = os.path.dirname(os.path.abspath(caminho)), os.path.basename(caminho)
    num = numero_da_nota(nome)
    irmaos = [f for f in os.listdir(pasta) if f.endswith(".md") and f != nome]
    if num is not None:
        rep = [f for f in irmaos if numero_da_nota(f) == num]
        if rep:
            erros.append(f"número {num:03d} repetido na pasta: {rep[0]}")
        for chave in ("substitui", "substituida-por"):
            for n in sorted(numeros_citados(fm.get(chave, ""))):
                if n != num and not any(numero_da_nota(f) == n for f in irmaos):
                    erros.append(f"`{chave}:` aponta para {n:03d}, que não existe nesta pasta")
    if tipo == "decisao":
        st = str(fm.get("status", "")).strip().lower()
        if not (st in STATUS_DECISAO or re.match(r"substitu[ií]da por\s+\d+", st)):
            erros.append(f"`status: {fm.get('status', '')}` fora da lista ({' | '.join(STATUS_DECISAO[:5])})")
        if st.startswith("substitu") and not str(fm.get("substituida-por", "")).strip() and "por" not in st:
            avisos.append("status `substituida` sem `substituida-por:` (diga por qual decisão)")
    if tipo == "feature":
        if "| Verificação |" not in texto and "| Verificacao |" not in texto:
            avisos.append("tabela de critérios sem a coluna Verificação")
        k = len(re.findall(r"\[NEEDS CLARIFICATION", texto))
        if k:
            avisos.append(f"{k} [NEEDS CLARIFICATION] em aberto: a spec não está pronta para implementar")
    vault = _vault_de(caminho)
    if vault:
        rels, base = build_index(vault)
        for m in LINK.finditer(FENCE.sub("", corpo)):
            if not resolves(m.group(1), rels, base):
                avisos.append(f"link que não resolve: [[{m.group(1)}]]")
    for padrao, nome_seg in SEGREDOS_ALTA:
        if re.search(padrao, texto):
            erros.append(f"possível segredo na nota ({nome_seg}): tire antes de seguir")
    return erros, avisos


def estado_longo(vault):
    """Linhas do ESTADO.md se passa do limite do formato; senão None."""
    try:
        n = len(open(os.path.join(vault, "ESTADO.md"), encoding="utf-8").read().splitlines())
    except OSError:
        return None
    return n if n > ESTADO_MAX_LINHAS else None


HOME = os.path.expanduser("~")
PATH_TOKEN = re.compile(r"(?:(?<=`)|(?<=\s)|^)((?:" + re.escape(HOME) + r"|~)/[^\s`'\")\]]+)")


def claude_md_paths(project, claude_files):
    missing = []
    for cf in claude_files:
        text = open(cf, encoding="utf-8", errors="ignore").read()
        for raw in set(PATH_TOKEN.findall(text)):
            p = raw.rstrip(".,;:)")
            if any(c in p for c in "*{}<>$|") or "…" in p or "..." in p:
                continue
            full = os.path.expanduser(p.replace(HOME, "~", 1))
            if not os.path.exists(full):
                missing.append((os.path.relpath(cf, os.path.dirname(project)) if cf.startswith(project) else cf, raw))
    return missing


def memory_issues(project):
    md = mem_dir(project)
    idx = os.path.join(md, "MEMORY.md")
    if not os.path.isdir(md):
        return {"sem_memoria": True}
    out = {"links_quebrados": [], "orfas": [], "linhas": 0, "bytes": 0}
    if not os.path.isfile(idx):
        out["sem_indice"] = True
        return out
    text = open(idx, encoding="utf-8", errors="ignore").read()
    out["linhas"], out["bytes"] = text.count("\n") + 1, len(text.encode())
    out["grande"] = out["linhas"] > MEMORIA_MAX_LINHAS or out["bytes"] > MEMORIA_MAX_BYTES
    linked = set(re.findall(r"\]\(([^)]+\.md)\)", text))
    for f in linked:
        if not os.path.isfile(os.path.join(md, f)):
            out["links_quebrados"].append(f)
    files = {f for f in os.listdir(md) if f.endswith(".md") and f != "MEMORY.md"}
    out["orfas"] = sorted(files - linked)
    return out


RASCUNHO_MAX_DIAS = 7


def estado_rascunho_antigo(vault, hoje=None):
    """Dias de idade do ESTADO.md quando ele ainda é rascunho de migração e passou de RASCUNHO_MAX_DIAS; senão None."""
    from datetime import date
    est = os.path.join(vault, "ESTADO.md")
    if not os.path.isfile(est):
        return None
    try:
        import xmem
        fm = xmem.parse_note(open(est, encoding="utf-8").read())[0]
        if not xmem.estado_rascunho(fm):
            return None
        d = date.fromisoformat(str(fm.get("atualizado") or "")[:10])
    except (ImportError, OSError, ValueError):
        return None
    idade = ((hoje or date.today()) - d).days
    return idade if idade > RASCUNHO_MAX_DIAS else None


def check(vault):
    vault = vault.rstrip("/")
    project = os.path.dirname(vault)
    res = {"vault": os.path.basename(vault), "projeto": project}
    mf = os.path.join(vault, "_secondbrain.md")
    res["manifesto"] = os.path.isfile(mf)
    res["papeis_ausentes"], res["extras_ausentes"], res["manifesto_invalido"] = [], [], []
    if res["manifesto"]:
        try:
            import xmem
            res["manifesto_invalido"] = xmem.manifest_scalars(vault)["invalidos"]     # valor que a privacidade leu como o mais restrito
        except (ImportError, OSError):
            pass
        papeis, extras = read_manifest(vault)
        for role, path in papeis.items():
            if not os.path.exists(os.path.join(vault, path)):
                res["papeis_ausentes"].append(f"{role}: {path}")
        for path, _ in extras:
            if not os.path.exists(os.path.join(vault, path)):
                res["extras_ausentes"].append(path)
    res["estado_rascunho_antigo"] = estado_rascunho_antigo(vault)
    res["estado_longo"] = estado_longo(vault)
    res.update(ciclo_de_vida(vault))
    res["links_quebrados"] = broken_links(vault)
    res["frontmatter_quebrado"] = bad_frontmatter(vault)
    claudes = []
    is_global = False
    if res["manifesto"]:
        mtxt = open(mf, encoding="utf-8").read()
        is_global = bool(re.search(r"^tipo-vault:\s*global", mtxt, re.M))
    for root, dirs, files in ([] if is_global else os.walk(project)):
        dirs[:] = [d for d in dirs if d not in SKIP_DIRS | {"build", "dist", ".dart_tool", "Pods"}
                   and not d.startswith(".") and not d.endswith("SecondBrain")]
        if root.count(os.sep) - project.count(os.sep) > 2:
            dirs[:] = []
        if "CLAUDE.md" in files:
            claudes.append(os.path.join(root, "CLAUDE.md"))
    res["claude_md"] = [os.path.relpath(c, project) for c in claudes]
    res["claude_md_caminhos_ausentes"] = claude_md_paths(project, claudes)
    res["memoria"] = {"sem_memoria": True} if is_global else memory_issues(project)
    return res


def main():
    if "--nota" in sys.argv:
        i = sys.argv.index("--nota")
        if i + 1 >= len(sys.argv):
            sys.exit("uso: check_vault.py --nota <arquivo.md>")
        erros, avisos = validar_nota(sys.argv[i + 1])
        for e in erros:
            print(f"ERRO: {e}")
        for a in avisos:
            print(f"AVISO: {a}")
        if not erros and not avisos:
            print("ok")
        sys.exit(1 if erros else 0)
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if not args or not os.path.isdir(args[0]):
        sys.exit("uso: check_vault.py <vault> [--json]")
    r = check(args[0])
    if "--json" in sys.argv:
        print(json.dumps(r, ensure_ascii=False, indent=1))
        sys.exit(1 if r["estado_rascunho_antigo"] is not None else 0)
    print(f"== {r['vault']}")
    print(f"  manifesto: {'ok' if r['manifesto'] else 'AUSENTE'}; papéis ausentes: {r['papeis_ausentes'] or 'nenhum'}; extras ausentes: {r['extras_ausentes'] or 'nenhum'}")
    if r["manifesto_invalido"]:
        print(f"  ⚠ manifesto com valor inválido (tratado como o mais restrito): {', '.join(r['manifesto_invalido'])}")
    if r["estado_rascunho_antigo"] is not None:
        print(f"  ✗ ESTADO.md é rascunho de migração há {r['estado_rascunho_antigo']} dias (limite {RASCUNHO_MAX_DIAS}): rode /cemv-devtrack para reescrevê-lo")
    if r["estado_longo"]:
        print(f"  ⚠ ESTADO.md tem {r['estado_longo']} linhas (limite {ESTADO_MAX_LINHAS}): corte o que é histórico, que mora no devtrack")
    for rel, alvo in r["vigente_cita_substituida"][:15]:
        print(f"  ⚠ nota vigente cita nota substituída: {rel} -> {alvo}")
    for rel, chave, d in r["revisao_vencida"][:15]:
        print(f"  ⚠ {chave} vencido ({d}): {rel}")
    if r["sem_resumo"]:
        print(f"  · {len(r['sem_resumo'])} nota(s) de conhecimento sem `resumo:` (ex.: {r['sem_resumo'][0]})")
    for rel, chaves in r["frontmatter_divergente"][:10]:
        print(f"  ⚠ frontmatter lido diferente com e sem PyYAML ({', '.join(chaves)}): {rel}")
    print(f"  links quebrados: {len(r['links_quebrados'])}; frontmatter quebrado: {len(r['frontmatter_quebrado'])}")
    print(f"  CLAUDE.md: {r['claude_md'] or 'nenhum'}; caminhos inexistentes citados: {len(r['claude_md_caminhos_ausentes'])}")
    m = r["memoria"]
    print(f"  memória: {m if m.get('sem_memoria') or m.get('sem_indice') else str(m['linhas']) + ' linhas, ' + str(m['bytes']) + ' B, links quebrados ' + str(len(m['links_quebrados'])) + ', órfãs ' + str(len(m['orfas']))}")
    if m.get("grande"):
        print(f"  ⚠ MEMORY.md passa do que o Claude Code carrega ({MEMORIA_MAX_LINHAS} linhas ou {MEMORIA_MAX_BYTES // 1000} KB): o resto não entra na sessão")
    if r["estado_rascunho_antigo"] is not None:
        sys.exit(1)


if __name__ == "__main__":
    main()
