# Modelos

Biblioteca de modelos do setup. Quem preenche é o script (`scripts/modelos.py`): o agente só passa as respostas, e o script troca cada `{{chave}}` pelo valor. Chave sem resposta vira `[NEEDS CLARIFICATION: chave]`, nunca um chute.

- `app/mobile`, `app/web-banco`, `app/cli`: estrutura sugerida, spec inicial (tabela de critérios com a coluna Verificação), esqueleto de teste e comandos de verificação.
- `doc/`: README, visão geral, decisão, RFC, onboarding, runbook, API e changelog. Todo documento declara a **fonte de verdade** (de onde o fato vem: código, comando, painel) e a **data da última conferência** (`conferido-em:`). Documento sem fonte envelhece sem aviso.

Regras: o script nunca sobrescreve um arquivo que já existe; um modelo do próprio vault (`{vault}/templates/{papel}.md`) vence o modelo daqui; `modelos.py conferir` acusa chave sem preencher, `[NEEDS CLARIFICATION]` aberto e documento sem fonte ou sem data.
