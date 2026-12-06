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
| CA01 | {{criterio_1}} | `npm test -- tests/dominio` | 🔲 Pendente |
| CA02 | A rota recusa entrada inválida com 400 e mensagem clara | `npm test -- tests/rotas` | 🔲 Pendente |
| CA03 | A migração sobe e desce sem perder dado num banco de teste | aplicar e reverter a migração num banco descartável | 🔲 Pendente |

## Arquivos por critério

- CA01: src/dominio/
