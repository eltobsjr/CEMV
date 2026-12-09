#!/usr/bin/env bash
# CEMV — hook opcional de PostToolUse (Edit/Write), o "tdd-hook". Desligado por padrão: só age com `tdd-hook: true`
# no _secondbrain.md (chave própria, separada de `hooks`). Ao editar um arquivo, avisa quais critérios de spec e quais
# testes ele afeta. Só avisa: nunca roda teste, não chama modelo, não grava nada, e sai em até 3 s.
HERE="$(cd "$(dirname "$0")" && pwd)"
# o `cemv` instalado (scripts/install-tools.sh); na falta dele, o compilado neste repositório
CEMV=""
for c in "$HOME/.local/share/cemv/bin/cemv" "$HERE/../app/src-tauri/target/release/cemv" "$HERE/../core/target/release/cemv"; do
  [ -x "$c" ] && { CEMV="$c"; break; }
done
[ -n "$CEMV" ] || exit 0
timeout 3 "$CEMV" hook-edicao 2>/dev/null
exit 0
