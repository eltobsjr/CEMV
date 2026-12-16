#!/usr/bin/env bash
# Instala o `cemv` (um binário só: linha de comando e app) em um caminho estável, ~/.local/share/cemv/bin/cemv.
# As skills e os hooks chamam esse caminho como "${SB:-$HOME/.local/share/cemv/bin}/cemv". Rode de novo depois de atualizar.
#
# O binário vem, nesta ordem, de: CEMV_BIN, da janela (desktop/target/release/cemv), do app legado ou do `cemv` só de linha
# de comando (core/target/release/cemv). Para compilar: `cd desktop && cargo build --release` (app + comandos) ou
# `cd core && cargo build --release` (só comandos). Sem binário o instalador para e diz isso: não há mais motor em Python.
# O atalho do menu só é criado quando o binário é o app (ou com CEMV_APP=1).
#
# Uso: install-tools.sh [--check | --limpar-antigo | --reverter PASTA]
#   --check          só confere (nada é copiado) e sai com 1 se faltar ou estiver defasado
#   --limpar-antigo  instala e remove o atalho e os ícones antigos (io.github.eltobsjr.SecondBrain)
# Sobras do motor em Python (até a 0.10) nas pastas das ferramentas são MOVIDAS para ~/.local/share/cemv/backups/, nunca apagadas.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
SB="$HOME/.local/share/cemv/bin"
OLD="$HOME/.local/share/secondbrain/bin"
APP="io.github.eltobsjr.CEMV"
APP_ANTIGO="io.github.eltobsjr.SecondBrain"
SCRIPTS_SH="backup.sh install-backup.sh"
LEGADO="cemv-bin _vault.py xmem.py pend.py semana.py board.py reconcile.py specs.py painel.py automacao.py detectar.py modelos.py orcamento.py guard_publico.py infer_manifest.py add_frontmatter.py build_index.py gen_estado.py check_vault.py gui modelos __pycache__"

achar_binario() {
  local c
  # CEMV_BIN definido (mesmo vazio) manda sozinho: vazio = "não instale binário"
  if [ "${CEMV_BIN+x}" = x ]; then
    if [ -n "$CEMV_BIN" ] && [ -x "$CEMV_BIN" ] && [ ! -d "$CEMV_BIN" ]; then echo "$CEMV_BIN"; return 0; fi
    return 1
  fi
  for c in "$HERE/../desktop/target/release/cemv" "$HERE/../app/src-tauri/target/release/cemv" "$HERE/../core/target/release/cemv"; do
    if [ -x "$c" ] && [ ! -d "$c" ]; then echo "$c"; return 0; fi
  done
  return 1
}
BIN="$(achar_binario || true)"
VER="$(sed -n 's/.*"version"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$HERE/../.claude-plugin/plugin.json" 2>/dev/null | head -n1)"
VER="${VER:-desconhecida}"
e_app() { [ "${CEMV_APP:-}" = 1 ] || case "$BIN" in */desktop/target/*|*/src-tauri/target/*) true;; *) false;; esac; }

sobras() {   # imprime o que sobrou do motor em Python em $1
  local f
  for f in $LEGADO; do [ -e "$1/$f" ] && echo "$1/$f"; done
  return 0
}

# Somente os arquivos gerenciados. Dados de projetos e índices ficam fora da reversão.
RAIZ="$HOME/.local/share"
COPIAS="$RAIZ/cemv/backups"
arquivos=(cemv/bin/{cemv,VERSION,backup.sh,install-backup.sh} "applications/$APP.desktop"
          "icons/hicolor/scalable/apps/$APP.svg" cemv/backup.sh secondbrain/backup.sh
          secondbrain/bin/{cemv,backup.sh,install-backup.sh})
for n in 16 24 32 48 64 128 256 512; do
  arquivos+=("icons/hicolor/${n}x${n}/apps/$APP.png")
done
manifesto() {
  local f
  for f in "${arquivos[@]}"; do
    if [ -L "$f" ]; then
      printf 'link %s ' "$f"
      readlink "$f" | sha256sum
    elif [ -f "$f" ]; then
      sha256sum "$f"
    fi
  done
}
salvar() {
  mkdir -p "$COPIAS"
  copia=$(mktemp -d "$COPIAS/versao.XXXXXXXX")
  for f in "${arquivos[@]}"; do
    if [ -f "$RAIZ/$f" ] || [ -L "$RAIZ/$f" ]; then
      mkdir -p "$copia/${f%/*}"
      cp -a "$RAIZ/$f" "$copia/$f"
    fi
  done
  (cd "$copia" && manifesto) > "$copia.soma"
  mv "$copia.soma" "$copia/SHA256SUMS"
  echo "Cópia para reversão: $copia"
}
case "${1:-}" in
  --reverter)
    origem=${2:-}
    [[ $# = 2 && "${origem%/*}" = "$COPIAS" && "${origem##*/}" =~ ^versao\.[a-zA-Z0-9]+$ &&
       ! -L "$origem" && -x "$origem/cemv/bin/cemv" ]] || { echo "Cópia inválida" >&2; exit 1; }
    (cd "$origem" && manifesto | cmp -s - SHA256SUMS || { echo "Cópia alterada" >&2; exit 1; })
    salvar
    for f in "${arquivos[@]}"; do
      if [ -f "$origem/$f" ] || [ -L "$origem/$f" ]; then
        mkdir -p "$RAIZ/${f%/*}"
        passo=$(mktemp -d "$RAIZ/${f%/*}/.reversao.XXXXXXXX")
        cp -a "$origem/$f" "$passo/arquivo"
        mv -fT "$passo/arquivo" "$RAIZ/$f"
        rmdir "$passo"
      elif [ -f "$RAIZ/$f" ] || [ -L "$RAIZ/$f" ]; then
        mkdir -p "$copia/retirados/${f%/*}"
        mv "$RAIZ/$f" "$copia/retirados/$f"
      fi
    done
    echo "Ferramentas restauradas."
    exit 0;;
  ''|--check|--limpar-antigo) ;;
  *) echo "Opção desconhecida" >&2; exit 1;;
esac

if [ "${1:-}" = "--check" ]; then
  bad=0
  if [ -z "$BIN" ]; then
    [ -x "$SB/cemv" ] || { echo "falta:      cemv (e não há binário compilado para instalar)"; bad=1; }
  elif [ ! -f "$SB/cemv" ]; then echo "falta:      cemv"; bad=1
  elif ! cmp -s "$BIN" "$SB/cemv"; then echo "defasado:   cemv"; bad=1; fi
  for f in $SCRIPTS_SH; do
    [ -f "$HERE/$f" ] || continue
    if [ ! -f "$SB/$f" ]; then echo "falta:      $f"; bad=1
    elif ! cmp -s "$HERE/$f" "$SB/$f"; then echo "defasado:   $f"; bad=1; fi
  done
  inst="$(cat "$SB/VERSION" 2>/dev/null || echo nenhuma)"
  [ "$inst" = "$VER" ] || { echo "versão:     instalada $inst, plugin $VER"; bad=1; }
  s="$(sobras "$SB"; sobras "$OLD")"
  [ -z "$s" ] || echo "aviso:      sobras do motor em Python (rode o instalador para arquivá-las): $(echo "$s" | wc -l) item(ns)"
  [ "$bad" = 0 ] && echo "ferramentas em dia (versão $VER) em $SB" || echo "rode: bash $HERE/install-tools.sh"
  exit "$bad"
fi

if [ -z "$BIN" ]; then
  if [ -x "$SB/cemv" ]; then
    echo "Sem binário novo. Instalação preservada." >&2
    exit 1
  else
    echo "erro: não achei o binário do cemv. Compile um e rode de novo:" >&2
    echo "  (cd $HERE/../desktop && cargo build --release)   # app + comandos" >&2
    echo "  (cd $HERE/../core && cargo build --release)            # só os comandos" >&2
    echo "ou aponte um já pronto: CEMV_BIN=/caminho/cemv bash $0" >&2
    exit 1
  fi
fi

ARQ="$HOME/.local/share/cemv/backups/python-$(date +%Y%m%d-%H%M%S)"
arquivar_sobras() {   # move para o backup (não apaga) o que sobrou do motor em Python em $1
  local d="$1" nome="$2" f feito=0
  for f in $LEGADO; do
    if [ -e "$d/$f" ]; then
      mkdir -p "$ARQ/$nome" && mv -- "$d/$f" "$ARQ/$nome/$f" && feito=1
    fi
  done
  [ "$feito" = 0 ] || echo "motor em Python arquivado (movido, não apagado): $ARQ/$nome"
  return 0
}

if [ -x "$SB/cemv" ] && ! bash "$HERE/install-tools.sh" --check >/dev/null; then
  salvar
fi
mkdir -p "$SB"; chmod 700 "$(dirname "$SB")" 2>/dev/null || true
if [ -n "$BIN" ]; then
  # por cima de um temporário e renomeado: um cemv em uso nunca fica pela metade
  install -m 755 "$BIN" "$SB/cemv.novo" && mv -f "$SB/cemv.novo" "$SB/cemv"
fi
for f in $SCRIPTS_SH; do
  [ -f "$HERE/$f" ] && install -m 755 "$HERE/$f" "$SB/$f"
done
echo "$VER" > "$SB/VERSION"
arquivar_sobras "$SB" cemv-bin
# caminho de antes da 0.10 (skills-alias e quem ainda o chama): aponta para o mesmo binário
if [ -d "$OLD" ]; then
  arquivar_sobras "$OLD" secondbrain-bin
  ln -sfn "$SB/cemv" "$OLD/cemv"
  for f in $SCRIPTS_SH; do [ -f "$OLD/$f" ] && install -m 755 "$HERE/$f" "$OLD/$f"; done
fi
# a unidade do systemd (install-backup.sh) chama esta cópia: se existe, acompanha a versão nova (a antiga também)
for b in "$HOME/.local/share/cemv/backup.sh" "$HOME/.local/share/secondbrain/backup.sh"; do
  [ -f "$b" ] && install -m 755 "$HERE/backup.sh" "$b"
done
echo "cemv instalado em $SB/cemv (versão $VER)"

APPS="$HOME/.local/share/applications"
ICONS="$HOME/.local/share/icons/hicolor"
# entrada no menu de aplicativos, só quando o binário é o app
if e_app; then
  mkdir -p "$APPS"
  CLASSE=dev.cemv.desktop
  case "$BIN" in */app/src-tauri/*) CLASSE=dev.koto.opensidian;; esac
  cat > "$APPS/$APP.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=CEMV
GenericName=Memória e verificação de projetos
Comment=Contexto, especificação, memória e verificação dos seus projetos
Exec="$SB/cemv"
Icon=$APP
Terminal=false
Categories=Utility;
StartupWMClass=$CLASSE
DESK
  echo "atalho criado: $APPS/$APP.desktop"
fi

# ícones do logo (corte pequeno para 16-48 px, normal para o resto)
LOGO="$HERE/../assets/logo"
if [ -f "$LOGO/cemv-icon.svg" ]; then
  mkdir -p "$ICONS/scalable/apps"; cp "$LOGO/cemv-icon.svg" "$ICONS/scalable/apps/$APP.svg"
  for n in 16 24 32 48 64 128 256 512; do
    [ -f "$LOGO/cemv-icon-$n.png" ] && mkdir -p "$ICONS/${n}x${n}/apps" && cp "$LOGO/cemv-icon-$n.png" "$ICONS/${n}x${n}/apps/$APP.png"
  done
  echo "ícones instalados em $ICONS"
fi

if [ "${1:-}" = "--limpar-antigo" ]; then
  rm -f "$APPS/$APP_ANTIGO.desktop" "$ICONS/scalable/apps/$APP_ANTIGO.svg"
  for n in 16 24 32 48 64 128 256 512; do rm -f "$ICONS/${n}x${n}/apps/$APP_ANTIGO.png"; done
  echo "atalho e ícones antigos ($APP_ANTIGO) removidos"
elif [ -f "$APPS/$APP_ANTIGO.desktop" ]; then
  echo "aviso: o atalho antigo ($APP_ANTIGO) continua no menu; remova com: install-tools.sh --limpar-antigo"
fi
# o menu de aplicativos (GNOME e outros) lê estes caches: sem atualizá-los o ícone novo só aparece depois de sair e entrar na sessão
for c in gtk-update-icon-cache gtk4-update-icon-cache; do
  command -v "$c" >/dev/null 2>&1 && "$c" -f -t "$ICONS" >/dev/null 2>&1 || true
done
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APPS" >/dev/null 2>&1 || true
touch "$ICONS" "$APPS" 2>/dev/null || true
