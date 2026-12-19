#!/usr/bin/env bash
# Headless preview perf: fails if simMs > BUDGET_SIM_MS or fps < MIN_FPS.
# usage: tests/perf.sh [secs=15] [preset=morning_city]
cd "$(dirname "$0")/.." || exit 2
SECS=${1:-15}; PRESET=${2:-morning_city}
BUDGET_SIM_MS=${BUDGET_SIM_MS:-4}; MIN_FPS=${MIN_FPS:-55}
OUT=$(mktemp --suffix=.png)
for attempt in 1 2; do
  LOG=$(QT_FORCE_STDERR_LOGGING=1 timeout $((SECS + 60)) /usr/lib/qt6/bin/qml preview/preview.qml -- "$PRESET" "$OUT" "$SECS" 2560 1440 2>&1)
  LINE=$(printf '%s\n' "$LOG" | grep 'PERF fps=' | tail -1)
  [ -n "$LINE" ] && break
  echo "no PERF line (attempt $attempt), retrying"; sleep 3
done
rm -f "$OUT"
if [ -z "$LINE" ]; then printf '%s\n' "$LOG" | tail -15; echo "PERF FAIL: no PERF output"; exit 1; fi
echo "$LINE"
FPS=$(sed -E 's/.*fps=([0-9.]+).*/\1/' <<<"$LINE")
SIM=$(sed -E 's/.*simMs=([0-9.]+).*/\1/' <<<"$LINE")
TICKS=$(sed -E 's/.*ticks=([0-9]+).*/\1/' <<<"$LINE")
fail=0
awk -v v="$SIM" -v b="$BUDGET_SIM_MS" 'BEGIN{exit !(v<=b)}' || { echo "FAIL simMs $SIM > $BUDGET_SIM_MS"; fail=1; }
awk -v v="$FPS" -v b="$MIN_FPS" 'BEGIN{exit !(v>=b)}' || { echo "FAIL fps $FPS < $MIN_FPS"; fail=1; }
[ "$TICKS" -gt 0 ] || { echo "FAIL ticks=0 (sim not running)"; fail=1; }
[ $fail = 0 ] && echo "PERF OK: fps=$FPS (>=$MIN_FPS) simMs=$SIM (<=$BUDGET_SIM_MS) ticks=$TICKS"
exit $fail
