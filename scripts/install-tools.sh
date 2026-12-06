#!/usr/bin/env bash
# Copia as ferramentas do CEMV para um caminho estável (~/.local/share/cemv/bin), que as skills usam como $SB.
# Rode de novo depois de atualizar o plugin. Até a 0.9 o caminho era ~/.local/share/secondbrain/bin: ele recebe a
# mesma cópia, para as skills-alias e o backup antigo continuarem funcionando até a 1.0. Não altera nada fora dessas pastas.
# Uso: install-tools.sh [--check | --limpar-antigo]
#   --check          só confere (nada é copiado) e sai com 1 se faltar ou estiver defasado
#   --limpar-antigo  instala e remove o atalho e os ícones antigos (io.github.eltobsjr.SecondBrain); a cópia antiga das ferramentas fica
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
SB="$HOME/.local/share/cemv/bin"
OLD="$HOME/.local/share/secondbrain/bin"
FILES="_vault.py xmem.py pend.py semana.py board.py reconcile.py specs.py painel.py automacao.py detectar.py modelos.py orcamento.py guard_publico.py infer_manifest.py add_frontmatter.py build_index.py gen_estado.py check_vault.py backup.sh install-backup.sh"
VER="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["version"])' "$HERE/../.claude-plugin/plugin.json" 2>/dev/null || echo desconhecida)"
APP="io.github.eltobsjr.CEMV"
APP_ANTIGO="io.github.eltobsjr.SecondBrain"

if [ "${1:-}" = "--check" ]; then
  bad=0
  for f in $FILES; do
    [ -f "$HERE/$f" ] || continue
    if [ ! -f "$SB/$f" ]; then echo "falta:      $f"; bad=1
    elif ! cmp -s "$HERE/$f" "$SB/$f"; then echo "defasado:   $f"; bad=1; fi
  done
  inst="$(cat "$SB/VERSION" 2>/dev/null || echo nenhuma)"
  [ "$inst" = "$VER" ] || { echo "versão:     instalada $inst, plugin $VER"; bad=1; }
  if [ -d "$HERE/../modelos" ] && ! diff -rq "$HERE/../modelos" "$SB/modelos" >/dev/null 2>&1; then echo "defasado:   modelos/"; bad=1; fi
  if [ -f "$HERE/../gui/cemv_gui.py" ] && ! cmp -s "$HERE/../gui/cemv_gui.py" "$SB/gui/cemv_gui.py" 2>/dev/null; then echo "defasado:   gui/cemv_gui.py"; bad=1; fi
  [ "$bad" = 0 ] && echo "ferramentas em dia (versão $VER) em $SB" || echo "rode: bash $HERE/install-tools.sh"
  exit "$bad"
fi

instalar_em() {   # $1 = pasta de destino
  local dest="$1"
  mkdir -p "$dest"; chmod 700 "$(dirname "$dest")" 2>/dev/null || true
  for f in $FILES; do
    [ -f "$HERE/$f" ] && install -m 755 "$HERE/$f" "$dest/$f"
  done
  echo "$VER" > "$dest/VERSION"
  # modelos do setup (modelos.py os procura em $dest/modelos): cópia inteira, para refletir modelo removido ou renomeado
  if [ -d "$HERE/../modelos" ]; then
    case "$dest" in "$SB"|"$OLD") [ -d "$dest/modelos" ] && rm -r -- "$dest/modelos";; esac   # só a cópia do próprio instalador
    cp -r "$HERE/../modelos" "$dest/modelos"
  fi
  [ -f "$HERE/../gui/cemv_gui.py" ] && mkdir -p "$dest/gui" && cp -r "$HERE/../gui/." "$dest/gui/"
  return 0
}
instalar_em "$SB"
instalar_em "$OLD"          # caminho antigo: skills-alias secondbrain-* e quem ainda chama o caminho de antes da 0.10
# a unidade do systemd (install-backup.sh) chama esta cópia: se existe, acompanha a versão nova (a antiga também)
for b in "$HOME/.local/share/cemv/backup.sh" "$HOME/.local/share/secondbrain/backup.sh"; do
  [ -f "$b" ] && install -m 755 "$HERE/backup.sh" "$b"
done
echo "ferramentas instaladas em $SB (e a cópia de compatibilidade em $OLD)"

APPS="$HOME/.local/share/applications"
ICONS="$HOME/.local/share/icons/hicolor"
# entrada no menu de aplicativos (só se a interface existir)
if [ -f "$SB/gui/cemv_gui.py" ]; then
  mkdir -p "$APPS"
  cat > "$APPS/$APP.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=CEMV
GenericName=Memória e verificação de projetos
Comment=Contexto, especificação, memória e verificação dos seus projetos
Exec=python3 $SB/gui/cemv_gui.py
Icon=$APP
Terminal=false
Categories=Utility;
StartupWMClass=$APP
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
  echo "atalho e ícones antigos ($APP_ANTIGO) removidos; a cópia antiga das ferramentas em $OLD continua (skills-alias)"
elif [ -f "$APPS/$APP_ANTIGO.desktop" ]; then
  echo "aviso: o atalho antigo ($APP_ANTIGO) continua no menu; remova com: install-tools.sh --limpar-antigo"
fi
command -v gtk4-update-icon-cache >/dev/null 2>&1 && gtk4-update-icon-cache -f -t "$ICONS" >/dev/null 2>&1 || true
