#!/usr/bin/env python3
"""Orçamento de contexto das skills: quanto cada uma custa em caracteres e em tokens estimados (caracteres / 4).

A `description` de toda skill entra no contexto de TODA sessão (é como o Claude decide qual skill usar); o corpo só entra
quando a skill roda. Por isso os dois são medidos separados. A estimativa por caracteres é grosseira (português e código
variam), mas é estável e não precisa de rede nem de modelo: serve para comparar antes e depois.

Uso: orcamento.py [--json] [--raiz <pasta do plugin>]
"""
import json
import math
import os
import re
import sys

ALIAS = "secondbrain-"     # prefixo das skills-alias do nome antigo (até a 1.0)
RAIZ = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))

# Linha de base medida em 2026-12-06 (versão 0.8.4, 19 skills), antes da evolução CEMV. Não mude estes números:
# eles são o "antes" com que cada fase se compara. O teto que o teste cobra fica em TETO_*.
BASE = {"descricoes": 10433, "corpos": 99334}
# Teto cobrado por tests/test_orcamento.py. Só pode descer; subir exige justificar no CHANGELOG. Fase 6 do CEMV: 10.500/101.000 -> 4.600/96.000.
TETO = {"descricoes": 4600, "corpos": 96000}
# Teto por skill (tests/test_orcamento.py): a description entra em toda sessão; o corpo, quando a skill roda.
TETO_SKILL = {"descricao": 400, "corpo": 11000}


def _partes(texto):
    """(description, corpo) de um SKILL.md: a description é o bloco da chave `description:` no frontmatter."""
    m = re.match(r"---\r?\n(.*?)\r?\n---\r?\n?", texto, re.S)
    if not m:
        return "", texto
    fm, corpo = m.group(1), texto[m.end():]
    d = re.search(r"^description:[ \t]*\|?[ \t]*\n?(.*?)(?=^[A-Za-z][A-Za-z0-9_-]*:|\Z)", fm, re.S | re.M)
    return (d.group(1) if d else ""), corpo


def tokens(n_chars):
    return math.ceil(n_chars / 4)


def medir(raiz=RAIZ):
    """{skills: [{nome, descricao, corpo, linhas, tokens_descricao, tokens_corpo}], descricoes, corpos, tokens_*}."""
    base = os.path.join(raiz, "skills")
    out = []
    aliases = 0
    for d in sorted(os.listdir(base)):
        p = os.path.join(base, d, "SKILL.md")
        if not os.path.isfile(p):
            continue
        if d.startswith(ALIAS):
            aliases += 1          # alias fino do nome antigo: `disable-model-invocation`, não entra no contexto (0.10)
            continue
        texto = open(p, encoding="utf-8").read()
        desc, corpo = _partes(texto)
        no_contexto = not re.search(r"^disable-model-invocation:\s*true", texto.split("\n---", 1)[0], re.M)
        out.append({"nome": d, "descricao": len(desc), "corpo": len(corpo), "linhas": len(texto.splitlines()), "no_contexto": no_contexto,
                    "tokens_descricao": tokens(len(desc)), "tokens_corpo": tokens(len(corpo))})
    # a description só pesa em toda sessão quando o modelo pode invocar a skill (sem `disable-model-invocation: true`)
    td, tc = sum(s["descricao"] for s in out if s["no_contexto"]), sum(s["corpo"] for s in out)
    return {"skills": out, "aliases": aliases, "descricoes": td, "corpos": tc, "tokens_descricoes": tokens(td), "tokens_corpos": tokens(tc),
            "base": BASE, "teto": TETO}


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    raiz = RAIZ
    if "--raiz" in argv:
        raiz = argv[argv.index("--raiz") + 1]
    r = medir(raiz)
    if "--json" in argv:
        print(json.dumps(r, ensure_ascii=False, indent=1))
        return 0
    print(f"{'skill':28} {'descr.':>7} {'corpo':>7} {'linhas':>6}")
    for s in sorted(r["skills"], key=lambda s: -s["corpo"]):
        print(f"{s['nome']:28} {s['descricao']:7} {s['corpo']:7} {s['linhas']:6}")
    for k, rot in (("descricoes", "descrições (toda sessão)"), ("corpos", "corpos (quando a skill roda)")):
        dif = r[k] - BASE[k]
        print(f"{rot}: {r[k]} caracteres ≈ {tokens(r[k])} tokens; base {BASE[k]} ({'+' if dif >= 0 else ''}{dif}); teto {TETO[k]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
