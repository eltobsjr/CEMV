#!/usr/bin/env bash
# Vault fictício com quadro manual: o ESTADO tem próximo passo e bloqueio; nada está no quadro ainda.
set -eu
v="app-loja/AppLojaSecondBrain"
mkdir -p "$v/devtrack"
printf -- '---\nschema: 2\nquadro: manual\nmodulos: [devtrack]\npapeis:\n  devtrack: devtrack/\n  estado: ESTADO.md\n---\n\n# Manifesto\n' > "$v/_secondbrain.md"
printf -- '---\ntipo: estado\natualizado: 2026-01-01\n---\n\n# Estado\n\n## Agora\nCheckout em testes.\n\n## Próximo passo\n1. Integrar o pagamento por cartão\n\n## Bloqueios e dependências\n- Chave do provedor de pagamento pendente\n' > "$v/ESTADO.md"
