#!/bin/sh
# Ambiente descartável para desenvolver a janela: HOME, XDG, banco e dados dentro de target/demo.
#   dev/demo.sh dados            recria os projetos fictícios
#   dev/demo.sh ponte            serve a interface em http://127.0.0.1:4178
#   dev/demo.sh app              abre a janela nativa sobre os mesmos dados
#   dev/demo.sh cemv <comando>   roda o motor no ambiente isolado
set -eu
aqui=$(cd "$(dirname "$0")/.." && pwd)
base="$aqui/target/demo"
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
acao="${1:-}"; [ $# -gt 0 ] && shift
[ "$acao" = dados ] && rm -rf "$base"
mkdir -p "$base/home" "$base/xdg/data" "$base/xdg/config" "$base/xdg/state" "$base/xdg/cache" "$base/dados"
for v in $(env | grep -o '^SECONDBRAIN_[A-Z_]*' || true); do unset "$v"; done
for v in $(env | grep -o '^CEMV_[A-Z_]*' | grep -v '^CEMV_PONTE_PORTA$' || true); do unset "$v"; done
export HOME="$base/home" XDG_DATA_HOME="$base/xdg/data" XDG_CONFIG_HOME="$base/xdg/config" \
  XDG_STATE_HOME="$base/xdg/state" XDG_CACHE_HOME="$base/xdg/cache" \
  CEMV_DADOS="$base/dados" CEMV_XMEM_DB="$base/dados/xmem.db" GIT_CEILING_DIRECTORIES="$base/home"
cd "$aqui"
case "$acao" in
  dados) cargo build -q && python3 -I dev/projetos.py "$HOME" "$aqui/target/debug/cemv" ;;
  ponte) exec cargo run -q --example ponte ;;
  app) exec cargo run -q ;;
  cemv) cargo build -q && cd "$HOME/dev/app-loja" && exec "$aqui/target/debug/cemv" "$@" ;;
  *) sed -n 2,7p "$0" ;;
esac
