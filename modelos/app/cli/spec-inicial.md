---
tipo: feature
data: {{data}}
status: planejada
resumo: {{resumo}}
---

# 001 — {{funcionalidade}}

## Objetivo

{{objetivo}}

## Critérios de aceitação

| # | Critério | Verificação | Status |
|---|---|---|---|
| CA01 | {{criterio_1}} | `python3 -m pytest -q tests/test_nucleo.py` | 🔲 Pendente |
| CA02 | Uso errado sai com código 2 e mostra a ajuda | `python3 -m pytest -q tests/test_cli.py` | 🔲 Pendente |
| CA03 | `--json` produz JSON válido | `python3 -m pytest -q tests/test_saida.py` | 🔲 Pendente |

## Arquivos por critério

- CA01: src/{{pacote}}/nucleo.py
