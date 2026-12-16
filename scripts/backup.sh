#!/usr/bin/env bash
# CEMV — backup dos vaults para HD externo.
#
# Princípios:
#   - SÓ COPIA. Nunca apaga nada no destino (sem --delete). Arquivo alterado na origem tem a
#     versão anterior guardada em _versoes/<data>; arquivo removido na origem continua no backup.
#   - Só escreve em HDs que VOCÊ marcou (arquivo .secondbrain-backup na raiz do HD).
#   - Cópia simples (sem criptografia): quem pegar o HD lê tudo.
#
# Uso:
#   backup.sh init <ponto-de-montagem>   marca um HD como destino de backup
#   backup.sh run [--dry-run] [--force]  copia para todo HD marcado e montado
#   backup.sh auto                       usado pelo systemd ao conectar o HD
#   backup.sh status                     mostra HDs, último backup e fontes
#   backup.sh sources                    lista o que entra no backup
#   backup.sh verify [--all]             confere o backup contra o MANIFEST.sha256 (20 arquivos ao acaso; --all confere todos)
#   backup.sh restore-test               restaura um arquivo ao acaso numa pasta temporária e compara com o manifesto e com a origem
set -u

MARK=".secondbrain-backup"
STATE="${XDG_STATE_HOME:-$HOME/.local/state}/cemv"
OLD_STATE="${XDG_STATE_HOME:-$HOME/.local/state}/secondbrain"   # estado de antes da 0.10: lido como reserva
[ ! -d "$STATE" ] && [ -d "$OLD_STATE" ] && STATE="$OLD_STATE"
LOG="$STATE/backup.log"
MIN_HOURS="${CEMV_BACKUP_MIN_HOURS:-${SECONDBRAIN_BACKUP_MIN_HOURS:-6}}"
MAX_SIZE="${CEMV_BACKUP_MAX_SIZE:-${SECONDBRAIN_BACKUP_MAX_SIZE:-50M}}"
TEST_DRIVE="${CEMV_TEST_DRIVE:-${SECONDBRAIN_TEST_DRIVE:-}}"
HOST="$(hostname -s)"
mkdir -p "$STATE"

log()    { printf '%s %s\n' "$(date '+%F %T')" "$*" | tee -a "$LOG" >&2; }
notify() { command -v notify-send >/dev/null 2>&1 && notify-send -a CEMV "$1" "${2:-}" >/dev/null 2>&1 || true; }

# ---------- fontes (caminhos relativos a $HOME) ----------
sources() {
  local v proj d chave id nome soma raiz item
  local -A bloqueado=()
  while IFS= read -r v; do
    proj="${v%/*}"
    chave=$(printf '%s' "$proj" | sed 's/[^A-Za-z0-9]/-/g')
    if [ -L "$v/_secondbrain.md" ] || grep -qiE '^[[:space:]]*backup:[[:space:]]*false' "$v/_secondbrain.md" 2>/dev/null; then
      bloqueado["$chave"]=1
      continue
    fi
    echo "${v#"$HOME"/}"
    # Mesmo identificador de specs::slug. Aprovações globais ficam de fora.
    if [ "${CEMV_BACKUP_PROVAS:-0}" = 1 ]; then
      nome=$(printf '%s' "${v##*/}" | sed 's/[^A-Za-z0-9_.-]/_/g' | cut -c1-40)
      soma=$(printf '%s' "$v" | sha1sum)
      id="$nome-${soma:0:10}"
      for raiz in "$HOME"/.local/share/{cemv,secondbrain}; do
        for item in "provas/$id.json" "provas/logs/$id" "prevencao/$id.json"; do
          [ -e "$raiz/$item" ] && [ ! -L "$raiz/$item" ] && echo "${raiz#"$HOME"/}/$item"
        done
      done
    fi
    [ -f "$proj/CLAUDE.md" ] && echo "${proj#"$HOME"/}/CLAUDE.md"
  done < <(find "$HOME" -maxdepth 6 -type d -name '*SecondBrain' \
            -not -path '*/node_modules/*' -not -path '*/.git/*' -not -path '*/.claude/*' \
            -not -path '*/backups-secondbrain/*' -not -path '*/backups-cemv/*' 2>/dev/null | sort)
  for d in "$HOME"/.claude/projects/*/memory; do
    [ -d "$d" ] || continue
    chave="${d%/memory}"
    [ -z "${bloqueado[${chave##*/}]:-}" ] || continue
    echo "${d#"$HOME"/}"
  done
}

# sha256 de tudo em current/: sem isso, um arquivo corrompido no HD só aparece no dia em que você precisa dele
manifest() {
  local dest="$1"
  ( cd "$dest/current" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 -r sha256sum ) > "$dest/MANIFEST.sha256.tmp" 2>>"$LOG" \
    && mv "$dest/MANIFEST.sha256.tmp" "$dest/MANIFEST.sha256"
}

# arquivos acima de MAX_SIZE nas fontes: o rsync os pula em silêncio
skipped_big() {
  ( cd "$HOME" && find "$@" -type f -size +"$MAX_SIZE" -not -path '*/node_modules/*' -not -path '*/.git/*' -not -path '*/imports/*' 2>/dev/null | wc -l )
}

RSYNC_BASE=(rsync -rtR --safe-links --no-perms --no-owner --no-group
            --exclude=imports/ --exclude=node_modules/ --exclude=.git/ "--max-size=$MAX_SIZE")

# ---------- HDs marcados e montados ----------
marked_drives() {
  local m
  # Um teste nunca deve alcançar os discos montados do usuário.
  if [ -n "$TEST_DRIVE" ]; then
    [ -f "$TEST_DRIVE/$MARK" ] && echo "$TEST_DRIVE"
    return 0
  fi
  for m in "/run/media/$USER"/* "/media/$USER"/*; do
    [ -d "$m" ] && [ -f "$m/$MARK" ] && mountpoint -q "$m" 2>/dev/null && echo "$m"
  done
}

backup_one() {
  local mount="$1" dry="$2" force="$3"
  local dest="$mount/secondbrain-backup/$HOST" stamp; stamp="$(date +%F_%H%M%S)"
  # exFAT/FAT guardam mtime com precisão de 2 s; nos demais sistemas a comparação é exata
  local fst win=0; fst="$(findmnt -no FSTYPE -T "$mount" 2>/dev/null)"
  case "$fst" in vfat|exfat|msdos|fuseblk) win=2;; esac
  local -a copiar=("${RSYNC_BASE[@]}" "--modify-window=$win")
  # Em discos POSIX propagar inclusive a restrição de acesso sem mudança do conteúdo.
  case "$fst" in
    vfat|exfat|msdos|fuseblk|ntfs|ntfs3) ;;
    *) copiar+=(--perms) ;;
  esac
  mkdir -p "$dest/current" || { log "ERRO: não consegui escrever em $dest"; return 1; }

  if [ "$force" = 0 ] && [ -f "$dest/ULTIMO_BACKUP" ]; then
    local age=$(( $(date +%s) - $(stat -c %Y "$dest/ULTIMO_BACKUP") ))
    if [ "$age" -lt $(( MIN_HOURS * 3600 )) ]; then
      log "pulado: último backup em $mount tem $(( age / 60 )) min (mínimo ${MIN_HOURS}h; use --force)"
      return 0
    fi
  fi

  mapfile -t SRC < <(sources)
  [ "${#SRC[@]}" -eq 0 ] && { log "nenhuma fonte encontrada"; return 1; }

  # espaço: estimativa com dry-run
  local need avail
  need=$(cd "$HOME" && "${copiar[@]}" --dry-run --stats --backup "--backup-dir=$dest/_versoes/$stamp" \
          "${SRC[@]}" "$dest/current/" 2>/dev/null | awk -F': ' '/Total transferred file size/{gsub(/[^0-9]/,"",$2); print $2}')
  avail=$(df -B1 --output=avail "$mount" | tail -1 | tr -d ' ')
  if [ -n "$need" ] && [ -n "$avail" ] && [ "$need" -gt "$avail" ]; then
    log "ERRO: espaço insuficiente em $mount (precisa ${need} B, livre ${avail} B)"; notify "Backup CEMV falhou" "Espaço insuficiente em $mount"; return 1
  fi

  local extra=(); [ "$dry" = 1 ] && extra=(--dry-run -v)
  log "copiando ${#SRC[@]} fontes para $dest/current$([ "$dry" = 1 ] && echo " (dry-run)")"
  (cd "$HOME" && "${copiar[@]}" --backup "--backup-dir=$dest/_versoes/$stamp" "${extra[@]}" \
      "${SRC[@]}" "$dest/current/") >>"$LOG" 2>&1
  local rc=$?
  if [ $rc -eq 0 ] || [ $rc -eq 24 ]; then
    if [ "$dry" = 0 ]; then
      date '+%F %T' > "$dest/ULTIMO_BACKUP"
      cat > "$dest/LEIAME.txt" <<'EOF'
Backup do CEMV (cópia simples, sem criptografia).
  current/   espelho atual, com os mesmos caminhos relativos a $HOME (restaurar = copiar de volta)
  _versoes/  versões anteriores de arquivos que mudaram (uma pasta por backup)
MANIFEST.sha256  sha256 de tudo em current/ (conferido por `backup.sh verify`)
Nada é apagado por este backup: arquivos removidos na origem permanecem em current/.
Gerado por cemv/scripts/backup.sh
EOF
      manifest "$dest" || log "aviso: não consegui gerar o MANIFEST.sha256 em $dest"
      big=$(skipped_big "${SRC[@]}")
      if [ "${big:-0}" -gt 0 ]; then
        log "AVISO: $big arquivo(s) acima de $MAX_SIZE ficaram fora do backup (limite CEMV_BACKUP_MAX_SIZE)"
        notify "Backup CEMV: $big arquivo(s) grande(s) ficaram de fora" "Limite $MAX_SIZE"
      fi
      log "ok: $mount (${#SRC[@]} fontes)"
      notify "Backup CEMV concluído" "$mount"
    fi
    return 0
  fi
  log "ERRO: rsync saiu com código $rc (veja $LOG)"; notify "Backup CEMV falhou" "rsync código $rc"; return $rc
}

cmd="${1:-run}"; shift || true
dry=0; force=0; all=0
for a in "$@"; do case "$a" in --dry-run) dry=1;; --force) force=1;; --all) all=1;; esac; done

case "$cmd" in
  init)
    m="${1:-}"; [ -z "$m" ] && { echo "uso: backup.sh init <ponto-de-montagem>"; exit 2; }
    { mountpoint -q "$m" || [ "$m" = "$TEST_DRIVE" ]; } || { echo "$m não é um ponto de montagem (HD conectado e montado?)"; exit 1; }
    [ -f "$m/$MARK" ] && { echo "já marcado: $m"; exit 0; }
    printf 'criado=%s\nmaquina=%s\n' "$(date '+%F')" "$HOST" > "$m/$MARK" && echo "HD marcado: $m (backups em $m/secondbrain-backup/$HOST)"
    ;;
  sources) sources ;;
  status)
    echo "Fontes ($(sources | wc -l)):"; sources | sed 's/^/  /'
    echo; echo "HDs marcados e montados:"; d=$(marked_drives); [ -z "$d" ] && echo "  (nenhum)" || echo "$d" | sed 's/^/  /'
    while IFS= read -r m; do [ -z "$m" ] && continue; f="$m/secondbrain-backup/$HOST/ULTIMO_BACKUP"; echo "  último em $m: $( [ -f "$f" ] && cat "$f" || echo nunca)"; done <<< "$d"
    echo; echo "Log: $LOG"; tail -5 "$LOG" 2>/dev/null | sed 's/^/  /'
    ;;
  auto)
    sleep 8   # deixa o HD terminar de montar
    exec 9>"$STATE/lock"; flock -n 9 || exit 0
    while IFS= read -r m; do [ -n "$m" ] && backup_one "$m" 0 0; done < <(marked_drives)       # ponto de montagem pode ter espaço
    ;;
  run)
    exec 9>"$STATE/lock"; flock -n 9 || { echo "outro backup em andamento"; exit 0; }
    d=$(marked_drives)
    [ -z "$d" ] && { echo "Nenhum HD marcado e montado. Conecte o HD e rode: backup.sh init /run/media/$USER/<nome-do-HD>"; exit 1; }
    while IFS= read -r m; do [ -n "$m" ] && backup_one "$m" "$dry" "$force"; done <<< "$d"
    ;;
  verify)
    d=$(marked_drives); [ -z "$d" ] && { echo "Nenhum HD marcado e montado."; exit 1; }
    rc=0
    while IFS= read -r m; do
      [ -z "$m" ] && continue
      dest="$m/secondbrain-backup/$HOST"
      [ -f "$dest/MANIFEST.sha256" ] || { echo "$m: sem MANIFEST.sha256 (rode um backup)"; rc=1; continue; }
      total=$(wc -l < "$dest/MANIFEST.sha256")
      if [ "$all" = 1 ]; then sel=$(cat "$dest/MANIFEST.sha256"); else sel=$(shuf -n 20 "$dest/MANIFEST.sha256"); fi
      if out=$(cd "$dest/current" && printf '%s\n' "$sel" | sha256sum -c --quiet 2>&1); then
        echo "$m: ok ($(printf '%s\n' "$sel" | wc -l) de $total arquivos conferidos)"
      else
        echo "$m: ERRO na conferência:"; printf '%s\n' "$out" | sed 's/^/  /'; rc=1
      fi
    done <<< "$d"
    exit "$rc"
    ;;
  restore-test)
    d=$(marked_drives); [ -z "$d" ] && { echo "Nenhum HD marcado e montado."; exit 1; }
    rc=0
    while IFS= read -r m; do
      [ -z "$m" ] && continue
      dest="$m/secondbrain-backup/$HOST"
      [ -f "$dest/MANIFEST.sha256" ] || { echo "$m: sem MANIFEST.sha256 (rode um backup)"; rc=1; continue; }
      line=$(shuf -n 1 "$dest/MANIFEST.sha256"); want=${line%% *}; rel=${line#*  }; rel=${rel#./}
      tmp=$(mktemp -d); cp -- "$dest/current/$rel" "$tmp/restaurado" 2>/dev/null || { echo "$m: ERRO ao copiar $rel"; rm -rf "$tmp"; rc=1; continue; }
      got=$(sha256sum "$tmp/restaurado" | cut -d' ' -f1)
      if [ "$got" != "$want" ]; then echo "$m: ERRO: $rel restaurado não bate com o manifesto"; rc=1
      elif [ -f "$HOME/$rel" ] && ! cmp -s "$tmp/restaurado" "$HOME/$rel"; then echo "$m: $rel restaurado bate com o manifesto, mas a origem mudou desde o backup (esperado se você editou o arquivo)"
      else echo "$m: ok, $rel restaurado e conferido"; fi
      rm -rf "$tmp"
    done <<< "$d"
    exit "$rc"
    ;;
  *) echo "comando desconhecido: $cmd"; exit 2;;
esac
