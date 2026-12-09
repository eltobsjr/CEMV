#!/usr/bin/env bash
# CEMV — hook opcional de SessionEnd (desligado por padrão; liga junto com o de SessionStart, `hooks: true` no manifesto).
# Não chama modelo e não escreve no vault: só deixa um marcador local ("esta sessão terminou sem /cemv-devtrack?") em
# ~/.local/share/cemv/sessoes/, que o hook de SessionStart lê na próxima sessão. O SessionEnd tem pouco tempo, então sai logo.
dir="${CLAUDE_PROJECT_DIR:-$PWD}"
HERE="$(cd "$(dirname "$0")" && pwd)"
# o `cemv` instalado (scripts/install-tools.sh); na falta dele, o compilado neste repositório
CEMV=""
for c in "$HOME/.local/share/cemv/bin/cemv" "$HERE/../app/src-tauri/target/release/cemv" "$HERE/../core/target/release/cemv"; do
  [ -x "$c" ] && { CEMV="$c"; break; }
done
[ -n "$CEMV" ] || exit 0
timeout 3 "$CEMV" session-end --cwd "$dir" >/dev/null 2>&1
exit 0
