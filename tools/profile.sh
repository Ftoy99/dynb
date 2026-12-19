#!/usr/bin/env bash
# Knockout profiler (Hyprland): runs the wallpaper on one monitor with each scene
# component switched off in turn, measures CPU with tools/cpu.py, prints a table
# sorted by how much CPU each component costs. Restarts the normal wallpaper after.
# Usage: tools/profile.sh [seconds per run] [monitor] [env VAR=val ...]
cd "$(dirname "$0")/.."
secs=${1:-12}; mon=${2:-DP-1}; shift 2 2>/dev/null
for kv in "$@"; do export "$kv"; done
export QT_WAYLAND_SHELL_INTEGRATION=layer-shell
comps="stars mesh sats plane clouds flocks rocket reactor city drones skyway prom wind petals"
all=$(echo $comps | tr ' ' ',')
pkill -f "^/usr/lib/qt6/bin/qml wallpaper.qml" 2>/dev/null; sleep 1
hyprctl -q dispatch "hl.dsp.focus({ monitor = \"$mon\" })" >/dev/null 2>&1
run() {   # $1 = off list -> prints cpu % and rss
  (cd hyprland && exec /usr/lib/qt6/bin/qml wallpaper.qml -- morning_city 30 1 0 "$1" >/dev/null 2>&1) &
  sleep 5
  local pid; pid=$(pgrep -f "^/usr/lib/qt6/bin/qml wallpaper.qml" | head -1)
  python3 tools/cpu.py "$secs" "$pid" | awk '/^cpu/{c=$2} /rss/{r=$NF" "$(NF)} /rss/{print c, $(NF-1)}'
  kill "$pid"; wait 2>/dev/null; sleep 1
}
base=$(run ""); bcpu=${base%% *}; bcpu=${bcpu%\%}
empty=$(run "$all"); ecpu=${empty%% *}; ecpu=${ecpu%\%}
echo "all on: $base MB   |   sky only: $empty MB"
printf "%-9s %8s %8s\n" component cpu_off saves
for c in $comps; do
  r=$(run "$c"); v=${r%% *}; v=${v%\%}
  printf "%-9s %7s%% %7.1f\n" "$c" "$v" "$(python3 -c "print($bcpu-$v)")"
done | sort -k3 -n -r
(setsid hyprland/run.sh >/dev/null 2>&1 &)
