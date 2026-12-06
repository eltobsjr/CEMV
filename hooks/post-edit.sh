#!/usr/bin/env bash
# CEMV — hook opcional de PostToolUse (Edit/Write), o "tdd-hook". Desligado por padrão: só age com `tdd-hook: true`
# no _secondbrain.md (chave própria, separada de `hooks`). Ao editar um arquivo, avisa quais critérios de spec e quais
# testes ele afeta. Só avisa: nunca roda teste, não chama modelo, não grava nada, e sai em até 3 s.
HERE="$(cd "$(dirname "$0")" && pwd)"
S="$HERE/../scripts/specs.py"; [ -f "$S" ] || S="$HOME/.local/share/cemv/bin/specs.py"; [ -f "$S" ] || S="$HOME/.local/share/secondbrain/bin/specs.py"
[ -f "$S" ] || exit 0
timeout 3 python3 -I "$S" hook-edicao 2>/dev/null
exit 0
