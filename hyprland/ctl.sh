#!/usr/bin/env bash
# dynb control for Hyprland (CLI; the Waybar tray icon lives in the app itself).
# Usage: ctl.sh status|toggle|start|stop|restart|pause|resume|menu|fps N|preset NAME|engine rust|qml|check|update|bench [secs]
# Settings live in ~/.config/dynb/settings (PRESET, FPS, SPEED, ENGINE=rust|qml,
# PRESETS=installed ids, UPDATE=engine|off); run.sh reads them.
here="$(cd "$(dirname "$0")" && pwd)"
conf="$HOME/.config/dynb/settings"
mkdir -p "$(dirname "$conf")"
[ -f "$conf" ] || printf 'PRESET=morning_city\nFPS=30\nSPEED=1\nENGINE=qml\nPRESETS=morning_city\nUPDATE=engine\n' > "$conf"
. "$conf"
grep -q "^ENGINE=" "$conf" || echo "ENGINE=qml" >> "$conf"
grep -q "^PRESETS=" "$conf" || echo "PRESETS=morning_city" >> "$conf"
grep -q "^UPDATE=" "$conf" || echo "UPDATE=engine" >> "$conf"
rt="${XDG_RUNTIME_DIR:-/tmp}/dynb"
cache="$HOME/.cache/dynb"
[ -n "$ENGINE" ] || ENGINE=qml
pat="^/usr/lib/qt6/bin/qml wallpaper.qml"
refresh() { true; }  # tray icon updates itself
pids() { pgrep -f "$pat"; pgrep -x dynb; }
sig() { pkill "-$1" -f "$pat"; pkill "-$1" -x dynb; }
# pause/resume: dynb pauses itself on SIGUSR1 (toggle, keeps the tray alive); qml gets STOP/CONT
pausesig() { pkill -STOP -f "$pat"; pkill -USR1 -x dynb; }
resumesig() { pkill -CONT -f "$pat"; pkill -USR1 -x dynb; }
state() {
  local p; p=$(pids | head -1)
  [ -z "$p" ] && { echo off; return; }
  # rust app writes its pause state; qml engine is paused with SIGSTOP
  if pgrep -x dynb >/dev/null; then
    [ "$(cat "${XDG_RUNTIME_DIR:-/tmp}/dynb/state" 2>/dev/null)" = paused ] && echo paused || echo running; return
  fi
  [ "$(ps -o stat= -p "$p" | cut -c1)" = T ] && echo paused || echo running
}
setkey() { sed -i "s/^$1=.*/$1=$2/" "$conf"; grep -q "^$1=" "$conf" || echo "$1=$2" >> "$conf"; }
start() { (setsid "$here/run.sh" >/dev/null 2>&1 &); sleep 0.5; refresh; }
stop() { pkill -f "$here/run.sh" 2>/dev/null; pkill -CONT -f "$pat" 2>/dev/null; sig TERM 2>/dev/null; refresh; }
# live benchmark: CPU since last call (% of one core), RSS, real frames/s per screen
stats() {
  local d="${XDG_RUNTIME_DIR:-/tmp}/dynb" now t=0 r=0 p f fps="" prev pt pc cpu
  mkdir -p "$d"
  for p in $(pids); do
    t=$((t + $(awk '{print $14+$15}' /proc/$p/stat 2>/dev/null || echo 0)))
    r=$((r + $(awk '/VmRSS/{print $2}' /proc/$p/status 2>/dev/null || echo 0)))
  done
  now=$(date +%s%N)
  prev=$(cat "$d/cpu.prev" 2>/dev/null); echo "$now $t" > "$d/cpu.prev"
  pt=${prev% *}; pc=${prev#* }
  if [ -n "$prev" ] && [ "$now" -gt "$pt" ] && [ "$t" -ge "$pc" ]; then
    cpu=$(( (t - pc) * 1000000000 / $(getconf CLK_TCK) * 100 / (now - pt) ))
  else cpu="?"; fi
  rl="$d/rust.log"
  if pgrep -x dynb >/dev/null && [ -f "$rl" ]; then
    fps=$(grep '^FPS ' "$rl" | tail -1 | cut -d' ' -f2- | tr ' ' '/')"/"
    [ "$(wc -l < "$rl")" -gt 500 ] && tail -20 "$rl" > "$rl.t" && cat "$rl.t" > "$rl"
  else for f in "$d"/screen*.log; do
    [ -f "$f" ] || continue
    fps="$fps$(grep -o 'FPS [0-9.]*' "$f" | tail -1 | cut -d' ' -f2)/"
    [ "$(wc -l < "$f")" -gt 500 ] && : > "$f"
  done; fi
  fps=${fps%/}
  S_CPU=$cpu; S_LONG="CPU ${cpu}% of a core · RAM $((r / 1024)) MB · drawn fps ${fps:-?}"
}
# engine update check: git fetch only, result in ~/.cache/dynb/update (read by the tray and the store)
check() {
  local repo="$here/.." br ahead=0 msg
  mkdir -p "$cache"
  br=$(git -C "$repo" rev-parse --abbrev-ref HEAD 2>/dev/null || echo main)
  if git -C "$repo" fetch -q origin "$br" 2>/dev/null; then
    ahead=$(git -C "$repo" rev-list --count "HEAD..origin/$br" 2>/dev/null || echo 0)
    if [ "$ahead" -gt 0 ]; then msg="update available: $ahead new commit(s) on origin/$br"; else msg="up to date"; fi
  else
    msg="check failed (offline?)"; ahead=0
  fi
  printf 'checked=%s\nahead=%s\nresult=%s\n' "$(date +%s)" "$ahead" "$msg" > "$cache/update"
  echo "$msg"
}
# engine update: fast-forward the repo; run.sh rebuilds on start. Installed presets (PRESETS) are untouched.
update() {
  local repo="$here/.."
  if git -C "$repo" pull --ff-only -q; then
    printf 'checked=%s\nahead=0\nresult=%s\n' "$(date +%s)" "updated $(date '+%F %H:%M')" > "$cache/update"
    command -v notify-send >/dev/null && notify-send "dynb" "Engine updated from GitHub"
    echo "updated"
  else
    command -v notify-send >/dev/null && notify-send "dynb" "Update failed (local changes or offline)"
    echo "update failed"; return 1
  fi
  [ "$(state)" != off ] && { stop; sleep 0.5; start; }
  return 0
}
# read-only benchmark of the running rust wallpaper over N seconds
bench() {
  local secs="${1:-20}" pid t0 t1 tck i r peak=0 sum=0 n=0 cpu last="" samples out sum1 stamp
  pid=$(pgrep -x dynb | head -1)
  [ -z "$pid" ] && { echo "dynb (rust) not running"; return 1; }
  mkdir -p "$rt" "$HOME/.local/state/dynb"
  samples=$(mktemp)
  tck=$(getconf CLK_TCK)
  t0=$(awk '{print $14+$15}' "/proc/$pid/stat")
  for i in $(seq "$secs"); do
    sleep 1
    [ -d "/proc/$pid" ] || { rm -f "$samples"; echo "dynb exited during benchmark"; return 1; }
    r=$(awk '/VmRSS/{print $2}' "/proc/$pid/status")
    sum=$((sum + r)); n=$((n + 1)); [ "$r" -gt "$peak" ] && peak=$r
    # one sample per new usage file (written every ~3 s)
    if [ -f "$rt/usage" ] && [ "$(stat -c %Y "$rt/usage")" != "$last" ]; then
      last=$(stat -c %Y "$rt/usage"); cat "$rt/usage" >> "$samples"; echo "--" >> "$samples"
    fi
  done
  t1=$(awk '{print $14+$15}' "/proc/$pid/stat")
  cpu=$(awk -v a="$t0" -v b="$t1" -v k="$tck" -v s="$secs" 'BEGIN{printf "%.1f", (b-a)/k/s*100}')
  stamp=$(date '+%F %H:%M')
  out="$rt/bench.txt"
  {
    echo "date $stamp"
    echo "secs $secs"
    echo "preset ${PRESET:-morning_city}"
    echo "target_fps ${FPS:-30}"
    echo "cpu $cpu"
    echo "rss_avg $((sum / n / 1024))"
    echo "rss_peak $((peak / 1024))"
    # fps: last sample; parts/total/flush/step: averaged over all samples
    awk '$1=="fps"{f=$2} END{print "fps " (f==""?"?":f)}' "$samples"
    awk '$1=="--"||$1=="fps"{next} {k=$1; if(NF<3) x[k]=1; gsub("%","",$3); ms[k]+=$2; sh[k]+=$3; c[k]++}
      END{for(k in ms){ if(x[k]) printf "%s %.3f\n", k, ms[k]/c[k];
                         else printf "part %s %.3f %.1f\n", k, ms[k]/c[k], sh[k]/c[k] }}' "$samples" | sort -k1,1 -k3,3nr
  } > "$out"
  rm -f "$samples"
  sum1="$stamp ${PRESET:-morning_city} @${FPS:-30}fps ${secs}s: CPU ${cpu}% RAM avg $(awk '$1=="rss_avg"{print $2}' "$out") MB peak $(awk '$1=="rss_peak"{print $2}' "$out") MB fps $(awk '$1=="fps"{print $2}' "$out") frame $(awk '$1=="total"{print $2}' "$out") ms"
  echo "$sum1" >> "$HOME/.local/state/dynb/bench.log"
  command -v notify-send >/dev/null && notify-send "dynb benchmark" "$sum1"
  cat "$out"
}
bench_copy() {
  f="${XDG_RUNTIME_DIR:-/tmp}/dynb/bench.txt"
  [ -f "$f" ] || { echo "no benchmark yet"; return 1; }
  out=$(awk '
    $1=="date"{d=$2" "$3} $1=="secs"{s=$2} $1=="preset"{p=$2} $1=="target_fps"{tf=$2}
    $1=="cpu"{c=$2} $1=="rss_avg"{ra=$2} $1=="rss_peak"{rp=$2} $1=="fps"{f=$2}
    $1=="part"{parts=parts sprintf("| %s | %s | %s%% |\n",$2,$3,$4)}
    $1=="flush"||$1=="step"||$1=="swap"{extra=extra sprintf("| %s | %s | |\n",$1,$2)}
    $1=="total"{t=$2}
    END{
      printf "dynb benchmark %s (%s s, preset %s, target %s fps)\n", d, s, p, tf
      printf "CPU %s%% of one core, RAM avg %s MB (peak %s MB), drawn fps %s, frame %s ms\n\n", c, ra, rp, f, t
      printf "| part | ms/frame | share |\n|---|---|---|\n%s%s", parts, extra
    }' "$f")
  if command -v wl-copy >/dev/null; then printf '%s\n' "$out" | wl-copy; echo "copied"; else printf '%s\n' "$out"; fi
  command -v notify-send >/dev/null && notify-send -a dynb "dynb" "Benchmark result copied to clipboard"
}

case "$1" in
  status)
    s=$(state)
    case $s in
      running) stats; txt="󰸉 ${S_CPU}%"; tip="dynb ($ENGINE): $PRESET, target ${FPS} fps\\n$S_LONG\\nclick pause, right-click menu" ;;
      paused)  txt="󰏤"; tip="dynb paused — click resume, right-click menu" ;;
      off)     txt="󰸉"; tip="dynb off — click start, right-click menu" ;;
    esac
    printf '{"text":"%s","class":"%s","tooltip":"%s"}\n' "$txt" "$s" "$tip" ;;
  toggle)
    case $(state) in running) pausesig ;; paused) resumesig ;; off) start ;; esac; refresh ;;
  pause) [ "$(state)" = running ] && pausesig; refresh ;;
  resume) [ "$(state)" = paused ] && resumesig; refresh ;;
  start) [ "$(state)" = off ] && start ;;
  stop) stop ;;
  restart) stop; sleep 0.5; start ;;
  engine) setkey ENGINE "$2"; [ "$(state)" != off ] && { stop; sleep 0.5; start; } ;;
  fps) setkey FPS "$2"; [ "$(state)" != off ] && { stop; sleep 0.5; start; } ;;
  preset) setkey PRESET "$2"; [ "$(state)" != off ] && { stop; sleep 0.5; start; } ;;
  check) check ;;
  update) update ;;
  bench) bench "$2" ;;
  bench-copy) bench_copy ;;
  menu)
    s=$(state)
    case $s in running) first="󰏤  Pause" ;; paused) first="󰐊  Resume" ;; off) first="󰐊  Start" ;; esac
    presets=$(ls "$here/../package/contents/ui/presets")
    stats
    opts="$first\n󰑓  Restart\n󰓛  Stop\n󰔛  FPS 60\n󰔛  FPS 30 (smooth)\n󰔛  FPS 20 (lighter)\n󰔛  FPS 12\n󰔛  FPS 10\n󰔛  FPS 5 (lightest)\n󰘳  Engine: $ENGINE -> $([ "$ENGINE" = rust ] && echo qml || echo rust)\n󰓅  Benchmark: $S_LONG"
    for p in $presets; do opts="$opts\n󰸉  Preset: $p"; done
    opts="$opts\n󰚰  Update from GitHub"
    pick=$(printf "$opts" | rofi -dmenu -i -p "dynb ($s, $ENGINE, $PRESET, ${FPS} fps)")
    case "$pick" in
      *Pause) "$0" pause ;; *Resume) "$0" resume ;; *Start) "$0" start ;;
      *Restart) "$0" restart ;; *Stop) "$0" stop ;;
      *"FPS 60"*) "$0" fps 60 ;; *"FPS 30"*) "$0" fps 30 ;; *"FPS 20"*) "$0" fps 20 ;; *"FPS 12"*) "$0" fps 12 ;; *"FPS 10"*) "$0" fps 10 ;; *"FPS 5"*) "$0" fps 5 ;;
      *"Engine: "*) "$0" engine "$([ "$ENGINE" = rust ] && echo qml || echo rust)" ;;
      *"Preset: "*) "$0" preset "${pick##*Preset: }" ;;
      *Update*) "$0" update ;;
    esac ;;
  *) echo "usage: $0 status|toggle|start|stop|restart|pause|resume|menu|fps N|preset NAME|engine rust|qml|check|update|bench [secs]"; exit 1 ;;
esac
