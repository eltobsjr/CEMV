#!/usr/bin/env bash
# Instala (ou remove) o gatilho automático do backup do CEMV: ao conectar um HD
# que VOCÊ marcou com `backup.sh init`, o systemd (do seu usuário, sem sudo) roda o backup.
# Sem HD marcado, nada acontece. Uso: install-backup.sh [install|uninstall|status|--limpar-antigo]
# Até a 0.9 as unidades se chamavam secondbrain-backup.*: elas continuam funcionando (o instalador de ferramentas mantém
# a cópia antiga do backup.sh) e só são removidas com `--limpar-antigo`.
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
BIN="$HOME/.local/share/cemv"
UNITS="${CEMV_UNIT_DIR:-${SECONDBRAIN_UNIT_DIR:-$HOME/.config/systemd/user}}"
TESTE="${CEMV_UNIT_DIR:-${SECONDBRAIN_UNIT_DIR:-}}"
cmd="${1:-install}"

write_units() {
  mkdir -p "$UNITS"
  cat > "$UNITS/cemv-backup.service" <<UNIDADE
[Unit]
Description=CEMV: backup para HD externo marcado

[Service]
Type=oneshot
ExecStart=%h/.local/share/cemv/backup.sh auto
Nice=10
IOSchedulingClass=idle
TimeoutStartSec=2h
UNIDADE
  cat > "$UNITS/cemv-backup.path" <<UNIDADE
[Unit]
Description=CEMV: detectar HD externo conectado

[Path]
PathChanged=/run/media/%u
PathChanged=/media/%u
Unit=cemv-backup.service

[Install]
WantedBy=default.target
UNIDADE
}

case "$cmd" in
  install)
    mkdir -p "$BIN"; install -m 755 "$HERE/backup.sh" "$BIN/backup.sh"
    write_units
    if [ -z "$TESTE" ]; then
      systemctl --user daemon-reload
      systemctl --user enable --now cemv-backup.path
      echo "instalado. Marque um HD com:  $BIN/backup.sh init /run/media/$USER/<nome-do-HD>"
    else
      echo "unidades geradas em $UNITS (modo teste)"
    fi
    if [ -f "$UNITS/secondbrain-backup.path" ]; then
      echo "aviso: as unidades antigas secondbrain-backup.* continuam ativas; remova-as com: install-backup.sh --limpar-antigo"
    fi ;;
  --limpar-antigo)
    [ -z "$TESTE" ] && { systemctl --user disable --now secondbrain-backup.path 2>/dev/null || true; }
    rm -f "$UNITS/secondbrain-backup.service" "$UNITS/secondbrain-backup.path"
    [ -z "$TESTE" ] && systemctl --user daemon-reload
    echo "unidades antigas secondbrain-backup.* removidas (os backups nos HDs foram mantidos)" ;;
  uninstall)
    systemctl --user disable --now cemv-backup.path 2>/dev/null || true
    rm -f "$UNITS/cemv-backup.service" "$UNITS/cemv-backup.path"
    systemctl --user daemon-reload
    echo "removido (o script em $BIN e os backups nos HDs foram mantidos)" ;;
  status)
    systemctl --user status cemv-backup.path --no-pager 2>&1 | head -8
    systemctl --user cat secondbrain-backup.path >/dev/null 2>&1 && { echo "--- unidade antiga (secondbrain-backup.path) ainda instalada:"; systemctl --user status secondbrain-backup.path --no-pager 2>&1 | head -4; } ;;
  *) echo "uso: install-backup.sh [install|uninstall|status|--limpar-antigo]"; exit 2 ;;
esac
