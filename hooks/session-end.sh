#!/usr/bin/env bash
# CEMV — hook opcional de SessionEnd (desligado por padrão; liga junto com o de SessionStart, `hooks: true` no manifesto).
# Não chama modelo e não escreve no vault: só deixa um marcador local ("esta sessão terminou sem /cemv-devtrack?") em
# ~/.local/share/cemv/sessoes/, que o hook de SessionStart lê na próxima sessão. O SessionEnd tem pouco tempo, então sai logo.
dir="${CLAUDE_PROJECT_DIR:-$PWD}"
HERE="$(cd "$(dirname "$0")" && pwd)"
# o lançador `cemv`: o instalado (que usa o binário, se houver) primeiro; senão o do plugin (Python); por último o caminho antigo
SB="$HOME/.local/share/cemv/bin"
if [ -x "$SB/cemv-bin" ]; then CEMV="$SB/cemv"
elif [ -x "$HERE/../scripts/cemv" ]; then CEMV="$HERE/../scripts/cemv"
elif [ -x "$SB/cemv" ]; then CEMV="$SB/cemv"
elif [ -x "$HOME/.local/share/secondbrain/bin/cemv" ]; then CEMV="$HOME/.local/share/secondbrain/bin/cemv"
else CEMV=""; fi
[ -n "$CEMV" ] || exit 0
timeout 3 "$CEMV" session-end --cwd "$dir" >/dev/null 2>&1
exit 0
