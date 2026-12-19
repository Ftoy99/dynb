#!/usr/bin/env bash
# Run dynb as the desktop background on Hyprland: one layer-shell surface per monitor.
# Usage: engine/hyprland/run.sh [background] [fps] [speed]   (defaults from ~/.config/dynb/settings)
here="$(cd "$(dirname "$0")" && pwd)"
engine="$(dirname "$here")"; repo="$(dirname "$engine")"
logdir="${XDG_RUNTIME_DIR:-/tmp}/dynb"; mkdir -p "$logdir"
conf="$HOME/.config/dynb/settings"
[ -f "$conf" ] && . "$conf"
# once: turn a full clone into engine + installed backgrounds (sparse checkout)
[ -f "$HOME/.cache/dynb/migrated" ] || "$here/ctl.sh" migrate >"$logdir/migrate.log" 2>&1
pkill -x dynb 2>/dev/null
bin="${DYNB_TARGET:-$engine/target}/release/dynb"
# rebuild (wallpaper + dynb-store) when the binary is missing or older than any source
"$here/ctl.sh" build --if-stale
if [ ! -x "$bin" ]; then
  command -v notify-send >/dev/null && notify-send dynb "build failed, see $logdir/build.log"
  echo "dynb: no binary, see $logdir/build.log" >&2; exit 1
fi
export DYNB_REPO="$repo"
DYNB_COMMIT="$(git -C "$repo" rev-parse --short HEAD 2>/dev/null || echo '?')"
[ -n "$(git -C "$repo" status --porcelain -- engine backgrounds 2>/dev/null | head -1)" ] && DYNB_COMMIT="$DYNB_COMMIT+dirty"
export DYNB_COMMIT
exec "$bin" --preset "${1:-${PRESET:-morning_city}}" --fps "${2:-${FPS:-30}}" --speed "${3:-${SPEED:-1}}" 2> "$logdir/rust.log"
