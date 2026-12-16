#!/usr/bin/env bash
# Baixa o modelo e o ONNX Runtime da busca por significado (opcional, Linux x86_64, ~140 MB), em versões
# fixadas e conferidas por SHA-256. Depois disso a busca não usa a rede.
# Requer o `cemv` compilado com `--features vetores`.
#
# Uso: install-modelo.sh [PASTA]   (padrão: ~/.local/share/cemv/modelo; outra pasta exige CEMV_MODELO)
# Para desativar: remova a pasta. A busca volta a ser só por palavras.
set -eu
DESTINO="${1:-$HOME/.local/share/cemv/modelo}"
[ "$(uname -sm)" = "Linux x86_64" ] || { echo "erro: só Linux x86_64 por enquanto" >&2; exit 1; }
[ ! -e "$DESTINO/modelo.json" ] || { echo "já existe um modelo em $DESTINO; remova a pasta para reinstalar" >&2; exit 1; }

REV=2c4055b12046f11709e9df2c122e59ffbdc2f900
HF="https://huggingface.co/Xenova/paraphrase-multilingual-MiniLM-L12-v2/resolve/$REV"
ORT=onnxruntime-linux-x64-1.32.0

mkdir -p "$(dirname "$DESTINO")"
TMP="$(mktemp -d "$(dirname "$DESTINO")/.modelo.XXXXXX")"
trap 'rm -rf -- "$TMP"' EXIT
baixar() {  # URL arquivo sha256
  curl -fL --proto '=https' --progress-bar -o "$TMP/$2" "$1"
  echo "$3  $TMP/$2" | sha256sum -c --quiet
}
baixar "$HF/onnx/model_int8.onnx" model.onnx d6ea442ff6a891daefed7c83b2f596fc5dc66bf697e4d006236f64f34bbcf4c8
baixar "$HF/tokenizer.json" tokenizer.json b60b6b43406a48bf3638526314f3d232d97058bc93472ff2de930d43686fa441
baixar "https://github.com/microsoft/onnxruntime/releases/download/v1.32.0/$ORT.tgz" ort.tgz bb169b7e374731730d2ae406fb39de7be4b315f413a9132efe896261c31bb503
mkdir "$TMP/ort"
tar -xzf "$TMP/ort.tgz" -C "$TMP/ort"
cp "$TMP/ort/$ORT/lib/libonnxruntime.so.1.32.0" "$TMP/libonnxruntime.so"
rm -rf -- "$TMP/ort" "$TMP/ort.tgz"
# limiares calibrados para este modelo (docs/FASE-4.md): trocar o modelo exige calibrar de novo
cat > "$TMP/modelo.json" <<JSON
{"nome": "paraphrase-multilingual-MiniLM-L12-v2-int8", "revisao": "${REV:0:8}", "limiar": 0.25, "evidencia": 0.6}
JSON
[ ! -d "$DESTINO" ] || rmdir -- "$DESTINO"
mv -- "$TMP" "$DESTINO"
chmod 700 "$DESTINO"
trap - EXIT
echo "modelo instalado em $DESTINO"
