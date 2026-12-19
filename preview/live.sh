#!/usr/bin/env bash
# Live preview window: restarts whenever a file under package/ or preview/ changes.
# Usage: preview/live.sh [preset] [width] [height]
cd "$(dirname "$0")/.."
PRESET=${1:-morning_city}; W=${2:-1280}; H=${3:-720}
sum() { find package preview -type f \( -name '*.qml' -o -name '*.js' -o -name '*.svg' -o -name '*.png' \) -printf '%T@ %p\n' | sort | md5sum; }
pid=""
trap '[ -n "$pid" ] && kill $pid 2>/dev/null; exit' INT TERM EXIT
last=""
while true; do
  now=$(sum)
  if [ "$now" != "$last" ]; then
    [ -n "$pid" ] && kill "$pid" 2>/dev/null
    sleep 0.2
    /usr/lib/qt6/bin/qml preview/preview.qml -- "$PRESET" "" 0 "$W" "$H" &
    pid=$!
    last=$now
    echo "[live] (re)started pid $pid"
  fi
  sleep 1
done
