#!/usr/bin/env python3
"""Preenche os modelos do setup (pasta `modelos/` do plugin). O agente só passa as respostas; o script troca cada `{{chave}}`
pelo valor e marca o que falta com `[NEEDS CLARIFICATION: chave]`. Nunca sobrescreve arquivo existente. Um modelo do próprio
vault (`{vault}/templates/{papel}.md`) vence o do plugin.

Uso:
  modelos.py listar [--json]
  modelos.py preencher <id> --respostas <arquivo.json|-> --destino <arquivo> [--vault <vault>]
  modelos.py conferir <arquivo ou pasta>... [--documentos]     acusa chave aberta, NEEDS CLARIFICATION e documento sem fonte/data
"""
import json
import os
import re
import sys
from datetime import date

HERE = os.path.dirname(os.path.abspath(__file__))

# id -> (caminho dentro de modelos/, papel para o modelo do vault, descrição)
CATALOGO = {}
for _t, _ext in (("mobile", "teste-esqueleto.dart"), ("web-banco", "teste-esqueleto.test.ts"), ("cli", "test_esqueleto.py")):
    CATALOGO[f"app/{_t}/estrutura"] = (f"app/{_t}/estrutura.md", None, f"estrutura de pastas sugerida ({_t})")
    CATALOGO[f"app/{_t}/spec-inicial"] = (f"app/{_t}/spec-inicial.md", "feature", f"spec inicial com critérios e verificação ({_t})")
    CATALOGO[f"app/{_t}/teste"] = (f"app/{_t}/{_ext}", None, f"esqueleto de teste ({_t})")
    CATALOGO[f"app/{_t}/verificacao"] = (f"app/{_t}/verificacao.md", None, f"comandos de verificação ({_t})")
for _d, _p, _desc in (("readme", "readme", "README do projeto"), ("visao-geral", "visao", "visão geral"), ("decisao", "decisao", "decisão (MADR)"),
                      ("rfc", "rfc", "RFC com contrato e fatias"), ("onboarding", "onboarding", "onboarding de quem chega"),
                      ("runbook", "runbook", "runbook de operação"), ("api", "api", "referência de API"), ("changelog", "changelog", "changelog")):
    CATALOGO[f"doc/{_d}"] = (f"doc/{_d}.md", _p, _desc)

CHAVE = re.compile(r"\{\{\s*([a-z0-9_]+)\s*\}\}")


def pasta_modelos():
    for c in (os.path.join(HERE, "..", "modelos"), os.path.join(HERE, "modelos")):
        if os.path.isdir(c):
            return os.path.abspath(c)
    raise SystemExit("modelos: pasta `modelos/` não encontrada (rode o instalador de novo)")


def listar():
    base = pasta_modelos()
    return [{"id": k, "arquivo": os.path.join(base, v[0]), "papel": v[1], "descricao": v[2]} for k, v in CATALOGO.items()]


def achar(mid):
    if mid not in CATALOGO:
        raise SystemExit(f"modelos: modelo desconhecido: {mid} (veja `modelos.py listar`)")
    return next(x for x in listar() if x["id"] == mid)


def preencher(mid, respostas, destino, vault=None, hoje=None):
    """Grava `destino` a partir do modelo. FileExistsError se o destino já existe. -> {destino, faltando, do_vault}."""
    if os.path.exists(destino):
        raise FileExistsError(destino)
    m = achar(mid)
    origem, do_vault = m["arquivo"], False
    if vault and m["papel"]:
        proprio = os.path.join(vault, "templates", m["papel"] + ".md")
        if os.path.isfile(proprio):
            origem, do_vault = proprio, True
    with open(origem, encoding="utf-8") as fh:
        texto = fh.read()
    valores = {"data": (hoje or date.today()).isoformat()}
    valores.update({k: str(v) for k, v in (respostas or {}).items() if v is not None and str(v).strip()})
    faltando = []

    def troca(mm):
        k = mm.group(1)
        if k in valores:
            return valores[k]
        faltando.append(k)
        return f"[NEEDS CLARIFICATION: {k}]"
    saida = CHAVE.sub(troca, texto)
    os.makedirs(os.path.dirname(os.path.abspath(destino)), exist_ok=True)
    with open(destino, "x", encoding="utf-8") as fh:          # "x": falha se alguém criou o arquivo no meio do caminho
        fh.write(saida)
    return {"destino": destino, "faltando": sorted(dict.fromkeys(faltando)), "do_vault": do_vault, "modelo": origem}


def conferir(caminhos, documentos=False):
    """{arquivo: [achados]}: chave `{{x}}` sem preencher, `[NEEDS CLARIFICATION` aberto e, com documentos=True, falta de
    `fonte-de-verdade:` ou `conferido-em:` no frontmatter."""
    arqs = []
    for c in caminhos:
        if os.path.isdir(c):
            for raiz, dirs, fs in os.walk(c):
                dirs[:] = [d for d in dirs if not d.startswith(".")]
                arqs += [os.path.join(raiz, f) for f in sorted(fs) if f.endswith(".md")]
        else:
            arqs.append(c)
    out = {}
    for a in arqs:
        try:
            with open(a, encoding="utf-8") as fh:
                t = fh.read()
        except OSError as e:
            out[a] = [f"não consegui ler: {e}"]
            continue
        ach = [f"chave sem preencher: {m.group(0)}" for m in CHAVE.finditer(t)]
        n = t.count("[NEEDS CLARIFICATION")
        if n:
            ach.append(f"{n} [NEEDS CLARIFICATION] em aberto")
        if documentos:
            fm = re.match(r"---\r?\n(.*?)\r?\n---", t, re.S)
            fm = fm.group(1) if fm else ""
            for k in ("fonte-de-verdade", "conferido-em"):
                if not re.search(rf"^{k}:\s*\S", fm, re.M):
                    ach.append(f"sem `{k}:` no frontmatter")
        out[a] = ach
    return out


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    if not argv or argv[0] not in ("listar", "preencher", "conferir"):
        print(__doc__.strip().split("\n\n", 1)[1], file=sys.stderr)
        return 2
    cmd, resto = argv[0], argv[1:]

    def opt(nome):
        if nome in resto:
            i = resto.index(nome)
            v = resto[i + 1] if i + 1 < len(resto) else None
            del resto[i:i + 2]
            return v
        return None
    if cmd == "listar":
        d = listar()
        print(json.dumps(d, ensure_ascii=False, indent=1) if "--json" in resto else "\n".join(f"{x['id']:28} {x['descricao']}" for x in d))
        return 0
    if cmd == "preencher":
        resp, dest, vault = opt("--respostas"), opt("--destino"), opt("--vault")
        if not resto or not dest:
            print("uso: modelos.py preencher <id> --respostas <arquivo.json|-> --destino <arquivo> [--vault V]", file=sys.stderr)
            return 2
        if resp == "-":
            dados = json.load(sys.stdin)
        elif resp:
            with open(resp, encoding="utf-8") as fh:
                dados = json.load(fh)
        else:
            dados = {}
        try:
            r = preencher(resto[0], dados, dest, vault=vault)
        except FileExistsError:
            print(f"já existe, nada foi gravado: {dest}")
            return 1
        print(f"gravado: {r['destino']}" + (" (modelo do vault)" if r["do_vault"] else ""))
        if r["faltando"]:
            print("sem resposta (ficou [NEEDS CLARIFICATION]): " + ", ".join(r["faltando"]))
        return 0
    docs = "--documentos" in resto
    achados = conferir([x for x in resto if not x.startswith("--")], documentos=docs)
    ruins = {a: x for a, x in achados.items() if x}
    for a, x in ruins.items():
        print(f"{a}:\n  - " + "\n  - ".join(x))
    print(f"{len(achados) - len(ruins)} de {len(achados)} arquivo(s) sem pendência")
    return 1 if ruins else 0


if __name__ == "__main__":
    sys.exit(main())
