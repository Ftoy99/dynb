#!/usr/bin/env bash
# Run dynb as the desktop background on Hyprland: one layer-shell surface per monitor.
# Usage: hyprland/run.sh [preset] [fps] [speed]   (defaults from ~/.config/dynb/settings)
cd "$(dirname "$0")"; here="$PWD"
export QT_WAYLAND_SHELL_INTEGRATION=layer-shell
export QT_FORCE_STDERR_LOGGING=1
logdir="${XDG_RUNTIME_DIR:-/tmp}/dynb"; mkdir -p "$logdir"
[ -f "$HOME/.config/dynb/settings" ] && . "$HOME/.config/dynb/settings"
pkill -f "^/usr/lib/qt6/bin/qml wallpaper.qml" 2>/dev/null
pkill -x dynb 2>/dev/null
app="$here/../app"; bin="$app/target/release/dynb"
if [ -z "$ENGINE" ]; then [ -x "$bin" ] && ENGINE=rust || ENGINE=qml; fi
if [ "$ENGINE" = rust ]; then
  # rebuild (wallpaper + dynb-store) when the binary is missing or older than any source
  if [ ! -x "$bin" ] || [ -n "$(find "$app/src" "$app/store/src" "$app/Cargo.toml" "$app/store/Cargo.toml" -newer "$bin" -print -quit 2>/dev/null)" ]; then
    (cd "$app" && cargo build --release -q) >"$logdir/build.log" 2>&1
  fi
  if [ -x "$bin" ]; then
    exec "$bin" --preset "${1:-${PRESET:-morning_city}}" --fps "${2:-${FPS:-30}}" --speed "${3:-${SPEED:-1}}" 2> "$logdir/rust.log"
  fi
  echo "dynb: rust binary unavailable, falling back to qml (see $logdir/build.log)" >&2
fi
mons=$(hyprctl monitors -j | python3 -c 'import json,sys; print(" ".join(m["name"] for m in sorted(json.load(sys.stdin), key=lambda m: m["x"])))')
back=$(hyprctl monitors -j | python3 -c 'import json,sys; print(next(m["name"] for m in json.load(sys.stdin) if m["focused"]))')
i=0
for m in $mons; do
  hyprctl -q dispatch "hl.dsp.focus({ monitor = \"$m\" })" >/dev/null 2>&1 || hyprctl -q dispatch focusmonitor "$m"
  /usr/lib/qt6/bin/qml wallpaper.qml -- "${1:-${PRESET:-morning_city}}" "${2:-${FPS:-30}}" "${3:-${SPEED:-1}}" "$i" "" fpslog 2> "$logdir/screen$i.log" &
  sleep 1.5
  i=$((i + 1))
done
hyprctl -q dispatch "hl.dsp.focus({ monitor = \"$back\" })" >/dev/null 2>&1 || hyprctl -q dispatch focusmonitor "$back"
wait
