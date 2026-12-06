#!/usr/bin/env bash
# CEMV — hook opcional de SessionEnd (desligado por padrão; liga junto com o de SessionStart, `hooks: true` no manifesto).
# Não chama modelo e não escreve no vault: só deixa um marcador local ("esta sessão terminou sem /cemv-devtrack?") em
# ~/.local/share/cemv/sessoes/, que o hook de SessionStart lê na próxima sessão. O SessionEnd tem pouco tempo, então sai logo.
dir="${CLAUDE_PROJECT_DIR:-$PWD}"
HERE="$(cd "$(dirname "$0")" && pwd)"
XM="$HERE/../scripts/xmem.py"; [ -f "$XM" ] || XM="$HOME/.local/share/cemv/bin/xmem.py"; [ -f "$XM" ] || XM="$HOME/.local/share/secondbrain/bin/xmem.py"
[ -f "$XM" ] || exit 0
timeout 3 python3 -I "$XM" session-end --cwd "$dir" >/dev/null 2>&1
exit 0
