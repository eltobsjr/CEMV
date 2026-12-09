#!/usr/bin/env bash
# CEMV — hook opcional de PostToolUse (Edit/Write), o "tdd-hook". Desligado por padrão: só age com `tdd-hook: true`
# no _secondbrain.md (chave própria, separada de `hooks`). Ao editar um arquivo, avisa quais critérios de spec e quais
# testes ele afeta. Só avisa: nunca roda teste, não chama modelo, não grava nada, e sai em até 3 s.
HERE="$(cd "$(dirname "$0")" && pwd)"
# o lançador `cemv`: o instalado (que usa o binário, se houver) primeiro; senão o do plugin (Python); por último o caminho antigo
SB="$HOME/.local/share/cemv/bin"
if [ -x "$SB/cemv-bin" ]; then CEMV="$SB/cemv"
elif [ -x "$HERE/../scripts/cemv" ]; then CEMV="$HERE/../scripts/cemv"
elif [ -x "$SB/cemv" ]; then CEMV="$SB/cemv"
elif [ -x "$HOME/.local/share/secondbrain/bin/cemv" ]; then CEMV="$HOME/.local/share/secondbrain/bin/cemv"
else CEMV=""; fi
[ -n "$CEMV" ] || exit 0
timeout 3 "$CEMV" hook-edicao 2>/dev/null
exit 0
