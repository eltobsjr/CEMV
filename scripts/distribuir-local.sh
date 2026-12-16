#!/usr/bin/env bash
# Gera somente pacotes locais. Não instala nem publica.
set -euo pipefail
cd "$(dirname "$0")/.."
# A janela incorpora o diretório do manifesto. Compile a partir de caminho neutro.
if [ "$#" = 0 ]; then
  exec python3 -I -c '
import subprocess, tempfile
with tempfile.TemporaryDirectory(prefix="cemv-build-", dir="/tmp") as src:
    raise SystemExit(subprocess.call(["bash", "scripts/distribuir-local.sh", src]))
'
fi
fonte=$1
git ls-files -z -- desktop | tar --null -T - -cf - | tar -xf - -C "$fonte"
ln -s "$PWD/core" "$fonte/core"
raiz=$PWD
destino="$PWD/desktop/target/distribuicao"
mkdir -p "$destino"
destino=$(mktemp -d "$destino/rc.XXXXXXXX")
echo "$destino"
export CARGO_TARGET_DIR="$raiz/desktop/target/empacotar"
export RUSTFLAGS="--remap-path-prefix=$HOME=/build"
for modo in padrao vetores; do
  flags=()
  if [ "$modo" = vetores ]; then flags+=(--features vetores); fi
  (cd "$fonte/desktop" && cargo build --offline --locked --release "${flags[@]}")
  bin="$CARGO_TARGET_DIR/release/cemv"
  if grep -aFq "$HOME/" "$bin"; then echo "Caminho pessoal no binário" >&2; exit 1; fi
  if ! deps=$(LC_ALL=C ldd "$bin") || [[ "$deps" == *"not found"* ]]; then echo "Dependência ausente" >&2; exit 1; fi
  pasta="$destino/cemv-$modo"
  mkdir -p "$pasta"/{desktop/target/release,scripts,assets}
  install -m755 "$bin" "$pasta/desktop/target/release/cemv"
  cp scripts/{backup,install-backup,install-modelo,install-tools}.sh "$pasta/scripts/"
  mkdir "$pasta/assets/logo"
  cp assets/logo/cemv-icon* "$pasta/assets/logo/"
  git ls-files -z -- LICENSE CHANGELOG.md README.md .claude-plugin hooks skills references modelos docs | tar --null -T - -cf - | tar -xf - -C "$pasta"
  (cd "$destino" && tar -czf "cemv-$modo.tar.gz" "cemv-$modo")
done
(cd "$destino" && sha256sum cemv-*.tar.gz > SHA256SUMS && sha256sum -c SHA256SUMS)
