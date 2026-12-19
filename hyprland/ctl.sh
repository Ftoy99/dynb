#!/usr/bin/env bash
# dynb control for Hyprland (CLI; the Waybar tray icon lives in the app itself).
# Usage: ctl.sh status|toggle|start|stop|restart|pause|resume|menu|fps N|preset NAME|engine rust|qml|update
# Settings live in ~/.config/dynb/settings (PRESET, FPS, SPEED, ENGINE=rust|qml); run.sh reads them.
here="$(cd "$(dirname "$0")" && pwd)"
conf="$HOME/.config/dynb/settings"
mkdir -p "$(dirname "$conf")"
[ -f "$conf" ] || printf 'PRESET=morning_city\nFPS=30\nSPEED=1\nENGINE=qml\n' > "$conf"
. "$conf"
grep -q "^ENGINE=" "$conf" || echo "ENGINE=qml" >> "$conf"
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
  update) git -C "$here/.." pull --ff-only -q && notify-send "dynb" "Updated from GitHub" ; [ "$(state)" != off ] && { stop; sleep 0.5; start; } ;;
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
  *) echo "usage: $0 status|toggle|start|stop|restart|pause|resume|menu|fps N|preset NAME|engine rust|qml|update"; exit 1 ;;
esac
