#!/usr/bin/env bash
# dynb live updater: fetch from GitHub, fast-forward, reinstall the KPackage.
# Env overrides: DYNB_URL, DYNB_SRC, DYNB_BRANCH, DYNB_NO_INSTALL=1, DYNB_KPACKAGETOOL, DYNB_STATE_DIR
set -u

URL="${DYNB_URL:-https://github.com/Ftoy99/dynb.git}"
STATE_DIR="${DYNB_STATE_DIR:-$HOME/.local/state/dynb}"
LOG="$STATE_DIR/update.log"
JSON="$STATE_DIR/update.json"
KPT="${DYNB_KPACKAGETOOL:-kpackagetool6}"
mkdir -p "$STATE_DIR"

log() { printf '%s %s\n' "$(date '+%F %T')" "$*" | tee -a "$LOG" >&2; }

# Pick clone: DYNB_SRC > repo this script lives in > default clone dir.
SELF_REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [ -n "${DYNB_SRC:-}" ]; then
  SRC="$DYNB_SRC"
elif [ -d "$SELF_REPO/.git" ] && [ -d "$SELF_REPO/package" ]; then
  SRC="$SELF_REPO"
else
  SRC="$HOME/.local/share/dynb/src"
fi

# One run at a time.
exec 9>"$STATE_DIR/update.lock"
flock -n 9 || { log "another update is running, skip"; exit 0; }

export GIT_TERMINAL_PROMPT=0
GIT=(git -C "$SRC")

write_json() { # status current latest message
  local tmp="$JSON.tmp.$$"
  printf '{\n  "checked": "%s",\n  "status": "%s",\n  "current": "%s",\n  "latest": "%s",\n  "updateAvailable": %s,\n  "message": "%s"\n}\n' \
    "$(date -Iseconds)" "$1" "$2" "$3" \
    "$([ -n "$3" ] && [ "$2" != "$3" ] && echo true || echo false)" "$4" > "$tmp" && mv "$tmp" "$JSON"
}

if [ ! -d "$SRC/.git" ]; then
  mkdir -p "$(dirname "$SRC")"
  if ! git clone --quiet "$URL" "$SRC" 2>>"$LOG"; then
    log "clone failed (offline?), skip"; write_json offline "" "" "clone failed"; exit 0
  fi
  log "cloned $URL to $SRC"
fi

CUR="$("${GIT[@]}" rev-parse --verify --quiet HEAD || true)"

if ! "${GIT[@]}" fetch --quiet origin 2>>"$LOG"; then
  log "fetch failed (offline?), skip"; write_json offline "$CUR" "" "fetch failed"; exit 0
fi

BRANCH="${DYNB_BRANCH:-}"
if [ -z "$BRANCH" ]; then
  BRANCH="$("${GIT[@]}" ls-remote --symref origin HEAD 2>/dev/null | sed -n 's|^ref: refs/heads/\(.*\)\tHEAD$|\1|p' | head -n1)"
fi
LATEST=""
[ -n "$BRANCH" ] && LATEST="$("${GIT[@]}" rev-parse --verify --quiet "refs/remotes/origin/$BRANCH" || true)"
if [ -z "$LATEST" ]; then
  log "remote has no commits yet, nothing to do"; write_json empty "$CUR" "" "remote empty"; exit 0
fi

if [ -n "$CUR" ] && [ "$CUR" = "$LATEST" ]; then
  log "up to date at ${CUR:0:7}"; write_json uptodate "$CUR" "$LATEST" "up to date"; exit 0
fi

# Update needed. Safety checks: never touch local changes, never rewrite history.
if [ -n "$CUR" ]; then
  CURBR="$("${GIT[@]}" symbolic-ref --short -q HEAD || true)"
  if [ "$CURBR" != "$BRANCH" ]; then
    log "clone is on '${CURBR:-detached}', not '$BRANCH', skip"; write_json skipped "$CUR" "$LATEST" "wrong branch"; exit 0
  fi
  if [ -n "$("${GIT[@]}" status --porcelain --untracked-files=no)" ]; then
    log "local changes in $SRC, skip (update available ${LATEST:0:7})"; write_json skipped "$CUR" "$LATEST" "local changes"; exit 0
  fi
  if ! "${GIT[@]}" merge-base --is-ancestor "$CUR" "$LATEST"; then
    log "local history diverged from origin/$BRANCH, skip"; write_json skipped "$CUR" "$LATEST" "diverged"; exit 0
  fi
  if ! "${GIT[@]}" merge --ff-only --quiet "origin/$BRANCH" 2>>"$LOG"; then
    log "fast-forward failed, skip"; write_json skipped "$CUR" "$LATEST" "ff failed"; exit 0
  fi
else
  # Fresh local repo without commits: just check out the remote branch.
  "${GIT[@]}" checkout --quiet -B "$BRANCH" "origin/$BRANCH" 2>>"$LOG" || { log "checkout failed"; exit 0; }
fi
NEW="$("${GIT[@]}" rev-parse HEAD)"
log "updated ${CUR:0:7} -> ${NEW:0:7}"

if [ "${DYNB_NO_INSTALL:-0}" = "1" ]; then
  log "DYNB_NO_INSTALL=1, not installing"; write_json updated "$NEW" "$LATEST" "pulled, not installed"; exit 0
fi

PKG="$SRC/package"
if ! command -v "$KPT" >/dev/null 2>&1; then
  log "$KPT not found, cannot install"; write_json updated "$NEW" "$LATEST" "pulled, kpackagetool6 missing"; exit 0
fi
if "$KPT" --type Plasma/Wallpaper --upgrade "$PKG" >>"$LOG" 2>&1 || "$KPT" --type Plasma/Wallpaper --install "$PKG" >>"$LOG" 2>&1; then
  log "installed package ${NEW:0:7}"
  write_json installed "$NEW" "$LATEST" "installed, reload pending"
  # Reload trigger: main.qml may watch this file's content. Contains the new commit.
  printf '%s\n' "$NEW" > "$STATE_DIR/reload"
else
  log "kpackagetool6 failed, see log"; write_json error "$NEW" "$LATEST" "install failed"
fi
exit 0
