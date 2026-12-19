#!/usr/bin/env bash
# Measure the full scene on one monitor under different Qt env settings.
# Usage: tools/envbench.sh [seconds] [monitor] "VAR=a VAR2=b" "VAR=c" ...   ("" = plain)
cd "$(dirname "$0")/.."
secs=${1:-12}; mon=${2:-DP-1}; shift 2
export QT_WAYLAND_SHELL_INTEGRATION=layer-shell
pkill -f "^/usr/lib/qt6/bin/qml wallpaper.qml" 2>/dev/null; sleep 1
hyprctl -q dispatch "hl.dsp.focus({ monitor = \"$mon\" })" >/dev/null 2>&1
for cfg in "$@"; do
  (cd hyprland && exec env $cfg QSG_RENDER_TIMING=0 /usr/lib/qt6/bin/qml wallpaper.qml -- morning_city 30 1 0 "" >/dev/null 2>&1) &
  sleep 5
  pid=$(pgrep -f "^/usr/lib/qt6/bin/qml wallpaper.qml" | head -1)
  r=$(python3 tools/cpu.py "$secs" "$pid" | awk '/^cpu/{c=$2} /^gpu/{g=$4} END{print c, "gpu", g}')
  printf "%-60s %s\n" "${cfg:-plain}" "$r"
  kill "$pid"; wait 2>/dev/null; sleep 1
done
(setsid hyprland/run.sh >/dev/null 2>&1 &)
