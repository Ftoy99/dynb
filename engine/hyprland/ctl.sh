#!/usr/bin/env bash
# dynb control for Hyprland (CLI; the tray icon lives in the app itself).
# Settings: ~/.config/dynb/settings (PRESET, FPS, SPEED, MONITORS=different|same, PRESETS=installed ids,
# UPDATE=engine|auto|off (check | check and install | neither), CHANNEL=release|main, COMPILE=always); run.sh reads them.
# A source install at a release tag takes that release's signed programs instead of compiling
# them; COMPILE=always builds them here anyway.
# Updates follow GitHub releases (tags vX.Y.Z); CHANNEL=main follows the main branch (dev machines).
usage="usage: ctl.sh <command>
  wallpaper:   start | stop | restart | pause | resume | fps N | use ID
               monitors different|same          own scene per monitor, or one for all (less CPU)
  backgrounds: list | install ID | remove ID | new ID [\"Name\"] | preview ID [secs] | thumb ID | index
  engine:      check | update | verify TAG | build [--if-stale] | full
  benchmark:   bench [secs]                        the running wallpaper, live
               bench ID [WxH]                      one background, offscreen
               bench-all [--quick|--thorough] [ID...]   all backgrounds: table, history, HTML report
               bench-baseline                      the latest results become the baseline
               bench-check [--threshold PCT] [ID...]    measure, compare with the baseline, exit 1 if worse
               bench-report                        latest results again, without measuring
               bench-copy [all]                    last bench (or bench-all) as markdown -> clipboard
  problems:    log                                 the last 100 lines of dynb.log
  testing:     DYNB_BIN=FILE uses that binary and never builds; DYNB_SANDBOX=DIR keeps settings,
               caches and results in DIR and allows only list and the offscreen benchmarks"
here="$(cd "$(dirname "$0")" && pwd)"
engine="$(dirname "$here")"; repo="$(dirname "$engine")"; bgdir="$repo/backgrounds"
conf="${DYNB_SANDBOX:-$HOME/.config/dynb}/settings"
case "$DYNB_SANDBOX:$1" in
  :*|*:bench-all|*:bench-check|*:bench-baseline|*:bench-report|*:list|*:log) ;;
  *:bench) case "$2" in *[!0-9]*) ;; *) echo "live bench is off in a sandbox" >&2; exit 1 ;; esac ;;
  *) echo "'$1' is off in a sandbox" >&2; exit 1 ;;
esac
DEFAULT_BG=koi_pond
auto= # set when nobody asked: login, --if-stale, the tray's automatic update
mkdir -p "$(dirname "$conf")"
[ -f "$conf" ] || printf 'PRESET=%s\nFPS=30\nSPEED=1\nPRESETS=%s\nUPDATE=engine\n' $DEFAULT_BG $DEFAULT_BG > "$conf"
. "$conf"
grep -q "^PRESETS=" "$conf" || echo "PRESETS=$DEFAULT_BG" >> "$conf"
grep -q "^UPDATE=" "$conf" || echo "UPDATE=engine" >> "$conf"
rt="${DYNB_SANDBOX:-${XDG_RUNTIME_DIR:-/tmp}/dynb}"; mkdir -p "$rt"
cache="${DYNB_SANDBOX:-$HOME/.cache/dynb}"; mkdir -p "$cache"
state_dir="${DYNB_SANDBOX:-$HOME/.local/state/dynb}"
target="${DYNB_TARGET:-$engine/target}"; bin="${DYNB_BIN:-$target/release/dynb}"
logfile="${DYNB_SANDBOX:-${XDG_STATE_HOME:-$HOME/.local/state}/dynb}/dynb.log"
ere() { printf '%s' "$1" | sed 's/[][\.*^$+?(){}|]/\\&/g'; }
# a line in the log the wallpaper and the store write too (engine/src/log.rs); never fails
log() {
  local m v d=$'\001' end="(/|\\.?\$|\\.[[:space:]]|[][:space:]\"'\`:),;!])" sed=()
  # as log.rs: the home folder (also with its links resolved) is ~, the user name in a path is user
  for v in "$HOME" "$(readlink -f "$HOME" 2>/dev/null)"; do
    [ "${#v}" -gt 1 ] && sed+=(-e "s$d$(ere "$v")$end$d~\\1${d}g")
  done
  for v in "$USER" "$LOGNAME" "${HOME##*/}"; do
    [ "${#v}" -gt 1 ] && [ "$v" != root ] && sed+=(-e "s$d([^[:space:]\"'(=]/)$(ere "$v")$end$d\\1user\\2${d}g")
  done
  m=$(printf '%s' "$1" | LC_ALL=C sed $'s/\e\\[[0-9;?]*[@-~]//g' | tr '\n\r\t' '   ' | tr -d '\000-\037\177' | sed -E "${sed[@]}" -e '')
  # over 1 MB: one old copy, and its last lines stay
  [ "$(stat -c %s "$logfile" 2>/dev/null || echo 0)" -gt 1048576 ] && mv -f "$logfile" "$logfile.old" 2>/dev/null &&
    tail -n 100 "$logfile.old" >> "$logfile"
  { mkdir -p "${logfile%/*}" && printf '%s ctl: %s\n' "$(date '+%F %T')" "$m" >> "$logfile"; } 2>/dev/null
  return 0
}
# DYNB_TEST=1: never restart the wallpaper or pop notifications (scripted tests)
note() { log "$1"; [ -z "$DYNB_TEST" ] && command -v notify-send >/dev/null && notify-send -a DynB "DynB" "$1"; echo "$1"; }
die() { log "$1"; echo "$1" >&2; exit 1; }
# an update must finish even if the store window that started it is closed
trap '' PIPE
setkey() { sed -i "s/^$1=.*/$1=$2/" "$conf"; grep -q "^$1=" "$conf" || echo "$1=$2" >> "$conf"; }

# ---- wallpaper process ----
pids() { pgrep -x dynb; }
state() {
  pids >/dev/null || { echo off; return; }
  [ "$(cat "$rt/state" 2>/dev/null)" = paused ] && echo paused || echo running
}
start() { (setsid "$here/run.sh" >/dev/null 2>&1 &); sleep 0.5; }
# only the shell running run.sh (also while it builds), not an editor with that file open
stop() {
  pkill -f "^([^ ]*/)?bash $(printf '%s' "$here/run.sh" | sed 's/[][\.*^$+?(){}|]/\\&/g')( |\$)" 2>/dev/null
  pkill -TERM -x dynb 2>/dev/null
}
# the new dynb stops the old one once it is on screen (no blank frame)
restart_if_running() { [ -z "$DYNB_TEST" ] && [ "$(state)" != off ] && start; return 0; }
# dynb toggles pause on SIGUSR1 (keeps the tray alive)
toggle_pause() { pkill -USR1 -x dynb; }
# SIGUSR2: dynb takes over the new FPS and the scene goes on. Only to one that catches it
# (bit 11 of SigCgt): it would end an older one, which is restarted instead, or a benchmark.
fps_changed() {
  local p mask told=
  [ -z "$DYNB_TEST" ] || return 0
  for p in $(pids); do
    mask=$(sed -n 's/^SigCgt:[[:space:]]*//p' "/proc/$p/status" 2>/dev/null)
    (( 0x${mask:-0} & 0x800 )) && kill -USR2 "$p" 2>/dev/null && told=1
  done
  [ -n "$told" ] || restart_if_running
}

# ---- build ----
# the release programs put here for the commit now checked out, nothing changed since
ready_mark() { echo "$(git -C "$repo" rev-parse HEAD 2>/dev/null) $(stat -c '%i.%s.%Y' "$bin" 2>/dev/null)"; }
# what cargo and build.rs read: the files that can end up in the program
SOURCES=(engine/build.rs engine/Cargo.toml engine/Cargo.lock engine/store/Cargo.toml engine/.cargo
  ':(glob)engine/src/**/*.rs' ':(glob)engine/store/src/**/*.rs' ':(glob)backgrounds/*/manifest.json'
  ':(glob)backgrounds/*/src/**/*.rs' ':(glob)backgrounds/*/src/**/*.glsl' ':(glob)backgrounds/*/src/**/*.frag'
  ':(glob)backgrounds/*/src/**/*.vert' ':(glob)backgrounds/*/assets/**/*.png')
# the first of them that is not the release's. ls-files without exclude rules:
# .git/info/exclude or a global one must not hide a local file
changed() {
  { git -C "$repo" status --porcelain --untracked-files=no -- "${SOURCES[@]}" | cut -c4-
    git -C "$repo" ls-files --others -- "${SOURCES[@]}"; } 2>/dev/null | head -1
}
clean() { [ -z "$(changed)" ]; }
# they have every background built in: a newly checked out one needs nothing
is_ready() { [ -f "$bin.ready" ] && [ "$(cat "$bin.ready")" = "$(ready_mark)" ] && clean; }
# sets tag: the release HEAD is at, when its programs are what would be built here.
# Fails: build; why says what is in the way when HEAD is at a release.
ready_tag() {
  local file
  why=
  [ -z "$DYNB_SANDBOX" ] || return 1
  tag=$(git -C "$repo" describe --tags --exact-match --match 'v[0-9]*' HEAD 2>/dev/null) || return 1
  [[ "$tag" =~ ^v[0-9]+(\.[0-9]+)*$ ]] || return 1
  file=$(changed)
  if [ "$CHANNEL" = main ]; then why="CHANNEL=main"
  elif [ "$COMPILE" = always ]; then why="COMPILE=always"
  elif [ -n "$file" ]; then why="$file is not the release's"
  elif [ "$(verify_tag "$tag" 2>/dev/null)" != "$(git -C "$repo" rev-parse HEAD)" ]; then why="the tag $tag is not signed with the DynB release key"
  else return 0; fi
  return 1
}
# Put the release's programs in place of a build. 1: build, 4: GitHub not reached.
fetch_ready() (
  say() { log "$1"; echo "$1"; }
  ready_tag || { [ -n "$why" ] && say "no ready program: $why"; exit 1; }
  if [ -n "$auto" ] && held "$tag"; then
    say "no ready program: $(sed -n 2p "$cache/refused") (found before; ctl.sh build tries again)"; exit 1
  fi
  mkdir -p "$target/release" || exit 1
  # left by a cut one
  find "$target/release" -maxdepth 1 -name '.ready.*' -mmin +60 -exec rm -rf {} + 2>/dev/null
  tmp=$(mktemp -d "$target/release/.ready.XXXXXX") || exit 1
  trap 'rm -rf "$tmp"' EXIT
  get_release "$tag" "$tmp"
  case $? in
    0) ;;
    2) hold "$tag" "$why"; note "no ready program: $why, so DynB is built from source"; exit 1 ;;
    3) hold "$tag" "$why"; say "no ready program: $why"; exit 1 ;;
    4) say "no ready program: $why"; exit 4 ;;
    *) say "no ready program: $why"; exit 1 ;;
  esac
  new="$tmp/dynb/engine/target/release"
  touch "$new/dynb" "$new/dynb-store" # newer than the checkout
  # renamed into place (a running one is not disturbed), the window first: a cut in between
  # never leaves a new wallpaper with an old window
  mv -f "$new/dynb-store" "$target/release/dynb-store" && mv -f "$new/dynb" "$bin" || exit 1
  ready_mark > "$bin.ready"
  rm -f "$cache/unbuilt"
  log "took the ready program of $tag"
)
stale() {
  [ -x "$bin" ] || return 0
  # fetched ones are stale only for who wants their own build
  if is_ready; then [ "$COMPILE" = always ]; return; fi
  [ -n "$(find "$engine/src" "$engine/store/src" "$engine/build.rs" "$engine/Cargo.toml" "$engine/store/Cargo.toml" -newer "$bin" -print -quit 2>/dev/null)" ] && return 0
  # any background folder added/removed/changed (previews and docs do not count)
  [ -n "$(find "$bgdir" \( -name preview.png -o -name index.json -o -name README.md \) -prune -o -newer "$bin" -print -quit 2>/dev/null)" ]
}
build() {
  [ -n "$DYNB_BIN" ] && { [ -x "$bin" ] || die "DYNB_BIN: no program at $bin"; return 0; }
  # binary-only install (release tarball): nothing to build
  [ -d "$engine/src" ] && [ -f "$engine/Cargo.toml" ] || { [ -x "$bin" ]; return; }
  # the default background may be new to an older sparse checkout (offline: next start tries again)
  if is_sparse && tracked "$DEFAULT_BG" && ! present "$DEFAULT_BG"; then apply_sparse; fi
  case "$1" in
    --if-stale | --start) stale || return 0 ;;
    *) is_ready && ! stale && return 0 ;;
  esac
  # at login (run.sh) a download may not take long
  [ "$1" = --start ] && local DL_SIG=10 DL_MAX=20
  net_failed=
  fetch_ready
  case $? in
    0) return 0 ;;
    4) net_failed=1
       [ "$1" = --start ] && "$bin" --version >/dev/null 2>&1 && { echo "starting the program already here"; return 0; } ;;
  esac
  echo "building (log: $rt/build.log)..."
  : > "$cache/unbuilt" # until a build succeeds
  log "building the program"
  if (cd "$engine" && CARGO_TERM_COLOR=never CARGO_TARGET_DIR="$target" nice -n 10 cargo build --release) >"$rt/build.log" 2>&1; then
    rm -f "$cache/unbuilt" "$bin.ready"; touch "$bin"; log "build finished"; return 0
  fi
  # a half-finished build may have written the program: keep it stale, so it is built again
  [ -f "$bin" ] && touch -d @0 "$bin"
  log "build failed: $(grep -m1 '^error' "$rt/build.log" || tail -n 1 "$rt/build.log")"
  tail -20 "$rt/build.log" >&2; return 1
}
# --shot render of background ID: shot ID SECS RENDER_WxH OUT [SAVE_WxH]
shot() {
  build --if-stale || return 1
  "$bin" --preset "$1" --shot "$4" "$2" "$3" $5
}

# ---- backgrounds + sparse checkout ----
valid_id() { [[ "$1" =~ ^[A-Za-z0-9_-]+$ ]] || die "bad id \"$1\" (letters, digits, _ and - only)"; }
is_sparse() { [ "$(git -C "$repo" config --bool core.sparseCheckout 2>/dev/null)" = true ]; }
tracked() { git -C "$repo" cat-file -e "${2:-HEAD}:backgrounds/$1/manifest.json" 2>/dev/null; } # ID [COMMIT]
present() { [ -f "$bgdir/$1/manifest.json" ] && { system || [ -f "$bgdir/$1/src/mod.rs" ]; }; }
# release tarball or distro package: marked by .system, the code of every background is in
# the program (install only lists it in PRESETS),
# no sources to rebuild from. Only the tarball has VERSION: it updates itself.
system() { [ -f "$repo/.system" ]; }
prebuilt() { system && [ -f "$repo/VERSION" ]; }
pkg_only() { system && { note "This DynB is a distro package: update it with your package manager." >&2; exit 1; }; return 0; }
installed_ids() {
  local cur=; system && cur="$PRESET" # used before it had to be installed
  printf '%s\n' $DEFAULT_BG ${PRESETS//,/ } $cur | awk 'NF && !s[$0]++'
}
save_installed() { setkey PRESETS "$(printf '%s\n' "$@" | awk 'NF && !s[$0]++' | paste -sd,)"; . "$conf"; }
# checked out: the files in the root and in backgrounds/, engine/ and backgrounds/<installed>/.
# Not --cone, which deletes your ignored files (pictures, builds) in every folder it leaves out.
apply_sparse() {
  { printf '%s\n' '/*' '!/*/' /engine/ /backgrounds/ '!/backgrounds/*/'; installed_ids | sed 's#.*#/backgrounds/&/#'; } \
    | git -C "$repo" sparse-checkout set --no-cone --stdin
}

full() {
  git -C "$repo" sparse-checkout disable && echo "full checkout (all backgrounds)"
}

install_bg() {
  local id="$1"
  valid_id "$id"
  if system; then
    present "$id" || update || exit 1
    present "$id" || die "no background \"$id\" in the latest DynB"
    save_installed $(installed_ids) "$id"
    note "installed $id"; return 0
  fi
  if present "$id" && ! tracked "$id"; then echo "$id is a local folder, already built in"; return 0; fi
  if ! tracked "$id"; then
    # newer than this version: update first, then go on with the new ctl.sh
    pull_source "$id"; [ $? = 1 ] && exit 1
    tracked "$id" || die "no background \"$id\" in the latest DynB"
    DYNB_PULLED=1 exec "$0" install "$id"
  fi
  save_installed $(installed_ids) "$id"
  if is_sparse; then apply_sparse || die "sparse checkout failed"; fi
  build || die "build failed, see $rt/build.log"
  note "installed $id"
  [ -n "$DYNB_PULLED" ] && restart_if_running
  return 0
}
remove_bg() {
  local id="$1" cur="$PRESET"
  valid_id "$id"
  [ "$id" = "$DEFAULT_BG" ] && die "$id is the default background, it cannot be removed"
  if ! system && present "$id" && ! tracked "$id"; then die "$id is a local folder (not from GitHub); delete backgrounds/$id yourself if you want it gone"; fi
  save_installed $(installed_ids | grep -vx "$id")
  [ "$cur" = "$id" ] && setkey PRESET "$DEFAULT_BG"
  if is_sparse; then apply_sparse || die "sparse checkout failed"; fi
  build || die "build failed, see $rt/build.log"
  [ "$cur" = "$id" ] && restart_if_running
  note "removed $id"
}
use_bg() {
  valid_id "$1"
  present "$1" && { ! system || installed_ids | grep -qx "$1"; } || die "$1 is not installed: ctl.sh install $1"
  setkey PRESET "$1"
  log "background changed to $1"
  build --if-stale || die "build failed, see $rt/build.log"
  restart_if_running
  echo "using $1"
}
list_bg() {
  python3 - "$bgdir" "$(installed_ids | paste -sd,)" "${PRESET:-$DEFAULT_BG}" <<'EOF'
import json, os, sys
d, inst, cur = sys.argv[1], sys.argv[2].split(","), sys.argv[3]
try: idx = json.load(open(f"{d}/index.json")).get("backgrounds", [])
except Exception: idx = []
ids = [b["id"] for b in idx]
local = sorted(x for x in os.listdir(d) if os.path.isfile(f"{d}/{x}/manifest.json") and x not in ids) if os.path.isdir(d) else []
for i in ids + local:
    st = "local" if i in local else ("installed" if i in inst else "available")
    print(f"{'*' if i == cur else ' '} {i:20} {st}")
EOF
}
new_bg() {
  local id="$1" name="${2:-$1}"
  valid_id "$id"
  [ -e "$bgdir/$id" ] && die "backgrounds/$id already exists"
  cp -r "$engine/template" "$bgdir/$id"
  python3 - "$bgdir/$id/manifest.json" "$id" "$name" "$(git -C "$repo" config user.name || true)" "$(source_version)" <<'EOF'
import json, sys
p, i, n, a, v = sys.argv[1:]
m = json.load(open(p)); m.update(id=i, name=n, author=a, version="0.1.0", min_dynb=v, default=False)
json.dump(m, open(p, "w"), indent=2); open(p, "a").write("\n")
EOF
  build || die "build failed, see $rt/build.log"
  echo "created backgrounds/$id (edit src/mod.rs; API: backgrounds/README.md)"
  echo "next: ctl.sh preview $id | ctl.sh use $id | ctl.sh thumb $id | ctl.sh bench $id"
}
preview_bg() {
  local out="$cache/preview_$1.png"
  valid_id "$1"; present "$1" || die "no backgrounds/$1"
  shot "$1" "${2:-30}" 1920x1080 "$out" >/dev/null && echo "$out"
}
thumb_bg() {
  local out="$bgdir/$1/preview.png" sz
  valid_id "$1"; present "$1" || die "no backgrounds/$1"
  shot "$1" "${2:-30}" 1920x1080 "$out" 640x360 >/dev/null || return 1
  sz=$(stat -c %s "$out")
  echo "$out ($((sz / 1024)) KB)"; [ "$sz" -gt 153600 ] && echo "warning: over 150 KB"
  return 0
}
# backgrounds/index.json (the store catalogue) from the manifests checked out here
index_bg() {
  python3 - "$bgdir" <<'EOF'
import json, os, sys
d = sys.argv[1]; p = f"{d}/index.json"
try: old = json.load(open(p)).get("backgrounds", [])
except Exception: old = []
byid = {b["id"]: b for b in old}
keys = ["id", "name", "description", "author", "version", "min_dynb", "default"]
for x in sorted(os.listdir(d)):
    m = f"{d}/{x}/manifest.json"
    if os.path.isfile(m):
        j = json.load(open(m)); j["id"] = x
        byid[x] = {k: j.get(k, False if k == "default" else "") for k in keys}
bgs = sorted(byid.values(), key=lambda b: (not b.get("default"), b["id"]))
json.dump({"version": 2, "backgrounds": bgs}, open(p, "w"), indent=2); open(p, "a").write("\n")
print(f"{p}: {len(bgs)} backgrounds")
EOF
}

# ---- engine updates ----
API="https://api.github.com/repos/Ftoy99/dynb/releases/latest"
DOWNLOADS="https://github.com/Ftoy99/dynb/releases/download"
# version of the sources here (on main: the next release)
source_version() { sed -n 's/^version = "\(.*\)"/\1/p' "$engine/Cargo.toml" 2>/dev/null | head -1; }
# X.Y.Z: release tag checked out, else the built binary, else Cargo.toml
local_version() {
  local v
  if prebuilt; then v=$(cat "$repo/VERSION"); echo "${v#v}"; return; fi
  v=$(git -C "$repo" describe --tags --abbrev=0 2>/dev/null)
  [ -z "$v" ] && [ -x "$bin" ] && v=$("$bin" --version 2>/dev/null | awk '{print $2}')
  [ -z "$v" ] && v=$(source_version)
  echo "${v#v}"
}
# Public key(s) that sign release tags, one per line. The private key is not on GitHub, so a
# taken-over account cannot push an update that installed copies accept.
RELEASE_KEYS="ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIbYK5YOELZhhY7FHU/8x8rd5l+OLv1H3U96++rydh+N"
# signed NAMESPACE SIG < CONTENT: 0 signed with a release key, 1 it is not, 2 cannot tell here
signed() {
  local k rc; k=$(mktemp) || return 2
  printf '%s\n' "$RELEASE_KEYS" | sed "s/^/dynb-release namespaces=\"$1\" /" > "$k" || { rm -f "$k"; return 2; }
  ssh-keygen -Y verify -f "$k" -I dynb-release -n "$1" -s "$2" >/dev/null 2>&1; rc=$?
  rm -f "$k"
  # ssh-keygen says 255 for a signature that does not fit; an old or missing one says something else
  case $rc in 0) return 0 ;; 255) return 1 ;; *) return 2 ;; esac
}
# verify_tag TAG: check the signature of a local tag, print the commit it signs.
# Fails on lightweight, unsigned, wrong-key or renamed tags (exit 1), and when this PC
# cannot check (exit 2).
verify_tag() (
  command -v ssh-keygen >/dev/null || { echo "ssh-keygen not found: install openssh to verify updates" >&2; exit 2; }
  d=$(mktemp -d) || exit 2; trap 'rm -rf "$d"' EXIT
  git -C "$repo" cat-file tag "refs/tags/$1" > "$d/raw" 2>/dev/null || {
    echo "$1 is not a signed tag" >&2
    [ "$(git -C "$repo" cat-file -t "refs/tags/$1" 2>/dev/null)" = commit ] && exit 1; exit 2; }
  awk -v p="$d/payload" -v s="$d/sig" '/^-----BEGIN SSH SIGNATURE-----$/{on=1} {print > (on ? s : p)}' "$d/raw" || exit 2
  [ -s "$d/sig" ] && [ -s "$d/payload" ] || { echo "$1 is not signed" >&2; exit 1; }
  signed git "$d/sig" < "$d/payload"
  case $? in
    0) ;;
    1) echo "$1 is not signed with the DynB release key" >&2; exit 1 ;;
    *) echo "cannot check the signature of $1" >&2; exit 2 ;;
  esac
  # the signed name must match too: an old signed tag cannot be republished as a newer version
  awk -v t="$1" '/^$/{exit} $1=="object"{o=$2} $1=="type"{y=$2} $1=="tag"{n=$2}
    END{ if(y!="commit" || n!=t || o=="") exit 1; print o }' "$d/payload" \
    || { echo "$1: signed content does not match the tag name" >&2; exit 1; }
)
# newest published (non-prerelease) release tag, e.g. v1.2.0; empty when there is none
# (sets HTTP: 200 found, 404 no release yet, 000 offline)
latest_tag() {
  local body; body=$(mktemp)
  HTTP=$(curl -sS --max-time 10 -o "$body" -w '%{http_code}' -H 'Accept: application/vnd.github+json' "$API" 2>/dev/null)
  echo "$HTTP" > "$rt/tag.http"
  [ "$HTTP" = 200 ] && python3 -c 'import json,sys; print(json.load(open(sys.argv[1])).get("tag_name",""))' "$body" 2>/dev/null
  rm -f "$body"
}
newer() { [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -1)" = "$1" ]; }  # $1 > $2
write_update() { [ "$3" = "$(last_check result)" ] || log "updates: $3"; printf 'checked=%s\nahead=%s\nlatest=%s\nresult=%s\n' "$(date +%s)" "$1" "$2" "$3" > "$cache/update"; }
last_check() { sed -n "s/^$1=//p" "$cache/update" 2>/dev/null; }
# a failed check keeps what the last one found; the tray tries again in 15 minutes
check_failed() { write_update "$(last_check ahead)" "$(last_check latest)" "check failed (offline?)"; echo "check failed (offline?)"; }
# What failed for a release: $cache/refused, the tag and why. What runs by itself (login,
# --if-stale, automatic updates) leaves that release alone for a week; by hand it is tried again.
hold() { printf '%s\n%s\n' "$1" "$2" > "$cache/refused"; }
held() { [ "$(head -1 "$cache/refused" 2>/dev/null)" = "$1" ] && [ -n "$(find "$cache/refused" -mtime -7)" ]; }
# a build that failed or was cut off: the sources are newer than the program
unbuilt() { [ -f "$cache/unbuilt" ] && stale; }
# result in ~/.cache/dynb/update (read by the tray and the store)
check() {
  local cur tag ahead=0 msg
  [ -n "$(find "$cache/refused" -mtime +6 2>/dev/null)" ] && rm -f "$cache/refused"
  cur=$(local_version)
  if [ "$CHANNEL" = main ]; then
    if git -C "$repo" fetch -q origin main 2>/dev/null; then
      ahead=$(git -C "$repo" rev-list --count "HEAD..origin/main" 2>/dev/null || echo 0)
      if [ "$ahead" -gt 0 ]; then msg="main: $ahead new commit(s)"
      elif unbuilt; then ahead=1; msg="main: not built yet"
      else msg="main: up to date"; fi
    else check_failed; return 0; fi
    write_update "$ahead" main "$msg"; echo "$msg"; return 0
  fi
  latest_tag > "$rt/tag"; tag=$(cat "$rt/tag")
  HTTP=$(cat "$rt/tag.http" 2>/dev/null)
  local sig=200
  if [ -n "$tag" ] && newer "${tag#v}" "$cur" && prebuilt; then
    sig=$(curl -fsSL --max-time 10 -o /dev/null -w '%{http_code}' "$DOWNLOADS/$tag/$(tarball "$tag").sig" 2>/dev/null)
    case "$sig" in 200 | 404) ;; *) check_failed; return 0 ;; esac
  fi
  if [ "$sig" = 404 ]; then
    msg="$tag is out, its signed download is not ready yet"
  elif [ -n "$tag" ] && newer "${tag#v}" "$cur"; then ahead=1; msg="update available: $tag (you have v$cur)"
  elif [ -n "$tag" ] && unbuilt; then ahead=1; msg="v$cur is not built yet (log: $rt/build.log)"
  elif [ -n "$tag" ]; then msg="up to date (v$cur)"
  elif [ "$HTTP" = 404 ]; then msg="no release"
  else check_failed; return 0; fi
  write_update "$ahead" "$tag" "$msg"; echo "$msg"
}
# Get the newest sources, without building. Returns 0 new sources, 1 failed (reason on stderr),
# 2 nothing newer. Release: check out the newest release tag if its signature is good (detached;
# the sparse set stays). CHANNEL=main: fast-forward main (dev machines, no signature check).
pull_source() {
  local tag cur commit
  if [ "$CHANNEL" = main ]; then
    cur=$(git -C "$repo" rev-parse HEAD)
    git -C "$repo" fetch -q origin main || { note "Update failed (offline?)" >&2; return 1; }
    commit=$(git -C "$repo" rev-parse FETCH_HEAD)
    [ -z "$1" ] || tracked "$1" "$commit" || die "no background \"$1\" in the latest DynB"
    git -C "$repo" checkout -q main 2>/dev/null
    git -C "$repo" merge --ff-only -q "$commit" || { note "Update failed (local changes?)" >&2; return 1; }
    write_update 0 main "updated to main $(git -C "$repo" rev-parse --short HEAD) $(date '+%F %H:%M')"
    [ "$cur" != "$(git -C "$repo" rev-parse HEAD)" ] || return 2
    return 0
  fi
  cur=$(local_version); tag=$(latest_tag)
  [ -z "$tag" ] && { log "update failed: no release found (offline?)"; echo "no release found (offline?)" >&2; return 1; }
  newer "${tag#v}" "$cur" || { echo "up to date (v$cur)"; write_update 0 "$tag" "up to date (v$cur)"; return 2; }
  git -C "$repo" fetch -q --tags origin || { note "Update failed (offline?)" >&2; return 1; }
  commit=$(verify_tag "$tag") || {
    if [ $? = 1 ]; then
      hold "$tag" "its tag is not signed with the DynB release key"; write_update 0 "$tag" "$tag refused: bad signature"
      note "Update refused: $tag is not signed with the DynB release key. Nothing was changed." >&2
    else note "Update failed: cannot check the signature of $tag. Nothing was changed." >&2; fi
    return 1; }
  [ -z "$1" ] || tracked "$1" "$commit" || die "no background \"$1\" in $tag"
  git -C "$repo" checkout -q --detach "$commit" || { note "Update failed (local changes?)" >&2; return 1; }
  write_update 0 "$tag" "updated to $tag $(date '+%F %H:%M')"
}
tarball() { echo "dynb-$1-linux-$(uname -m).tar.gz"; }
# get_release TAG DIR: unpack into DIR/dynb the Linux download of TAG, if it is signed with a
# release key, is that version and starts here. A download that passes is kept, so it is
# fetched once. Sets why. 1 could not get or check it, 2 the release itself is wrong, 3 it
# does not start here, 4 GitHub not reached.
get_release() {
  local tag="$1" dir="$2" f v rc code cached=1 keep="$cache/download"
  f=$(tarball "$tag")
  command -v ssh-keygen >/dev/null || { why="ssh-keygen not found, install openssh"; return 1; }
  cp "$keep/$f" "$dir/tar" 2>/dev/null && cp "$keep/$f.sig" "$dir/sig" 2>/dev/null || cached=
  while :; do
    if [ -z "$cached" ]; then
      echo "downloading $tag..."
      # only a 404 says there is none: a server error or a rate limit is GitHub not reached
      code=$(curl -fsSL --max-time "${DL_SIG:-30}" -w '%{http_code}' -o "$dir/sig" "$DOWNLOADS/$tag/$f.sig") \
        || { [ "$code" = 404 ] && { why="$tag has no signed download yet"; return 1; }; why="$tag: GitHub not reached"; return 4; }
      curl -fsSL --max-time "${DL_MAX:-900}" -o "$dir/tar" "$DOWNLOADS/$tag/$f" || { why="the download stopped"; return 4; }
    fi
    signed dynb-release "$dir/sig" < "$dir/tar"; rc=$?
    [ $rc = 1 ] && [ -n "$cached" ] || break
    cached= # a damaged copy: fetch it again
  done
  # nothing is unpacked unless the very files here were just found signed
  case $rc in
    0) ;;
    1) why="$tag is not signed with the DynB release key"; return 2 ;;
    *) why="cannot check the signature of $tag"; return 1 ;;
  esac
  # kept again only when all is well: a fixed re-upload of the same tag must be able to arrive
  rm -f "$keep"/*
  tar -xzf "$dir/tar" --no-same-owner -C "$dir" || { why="cannot unpack $tag"; return 1; }
  # an old signed file cannot be passed off as a newer version
  [ "$(cat "$dir/dynb/VERSION")" = "$tag" ] || { why="the download is not $tag"; return 2; }
  # not starting may be this PC's fault (a missing library), another version number is the release's
  v=$("$dir/dynb/engine/target/release/dynb" --version 2>/dev/null) || { why="$tag does not run on this system"; return 3; }
  [ "$v" = "dynb ${tag#v}" ] || { why="the download is not $tag"; return 2; }
  # the tarball under its name last: half a pair is not used
  mkdir -p "$keep" && cp "$dir/sig" "$keep/$f.sig" && cp "$dir/tar" "$keep/part" && mv "$keep/part" "$keep/$f"
  return 0
}
# Release tarball install: download the next one, check its signature and that it runs here,
# then put its files over this copy. Until that last step nothing is changed.
# Returns 0 updated, 1 failed, 2 nothing newer.
update_prebuilt() (
  cur=$(local_version); tag=$(latest_tag)
  fail() { note "Update failed: $1. Nothing was changed." >&2; exit 1; }
  [[ "$tag" =~ ^v[0-9]+(\.[0-9]+)*$ ]] || fail "no release found (offline?)"
  newer "${tag#v}" "$cur" || { echo "up to date (v$cur)"; write_update 0 "$tag" "up to date (v$cur)"; exit 2; }
  # next to the files it replaces, so they can be linked into place
  tmp=$(mktemp -d "$repo/.update.XXXXXX") || fail "cannot write to $repo"
  trap 'rm -rf "$tmp"' EXIT
  get_release "$tag" "$tmp"
  case $? in
    0) ;;
    2 | 3) hold "$tag" "$why"; fail "$why" ;;
    *) fail "$why" ;;
  esac
  new="$tmp/dynb"
  # VERSION last: an interrupted copy is seen as the old version and done again
  rm "$new/VERSION"
  cp -al --remove-destination "$new/." "$repo/" 2>/dev/null || cp -a --remove-destination "$new/." "$repo/" \
    || { note "Update failed while copying (disk full?). Run the update again." >&2; exit 1; }
  echo "$tag" > "$repo/VERSION"
  write_update 0 "$tag" "updated to $tag $(date '+%F %H:%M')"
)
update() {
  log "update started (have v$(local_version))"
  if prebuilt; then
    update_prebuilt
    case $? in 1) return 1 ;; 2) return 0 ;; esac
    note "DynB updated to v$(local_version)"
    restart_if_running
    return 0
  fi
  pkg_only
  pull_source
  case $? in 1) return 1 ;; 2) [ "$CHANNEL" = main ] || stale || return 0 ;; esac
  # without the download there was no second way: that is not the release's fault
  build || { [ -n "$net_failed" ] || held "v$(local_version)" || hold "v$(local_version)" "its build failed"; note "Updated, but the build failed: see $rt/build.log" >&2; return 1; }
  note "DynB updated to v$(local_version)"
  restart_if_running
}

# ---- benchmark ----
# system lines shared by live + offline results
sysinfo() {
  echo "version v$(local_version) (${CHANNEL:-release} channel)"
  echo "commit $(git -C "$repo" rev-parse --short HEAD 2>/dev/null || echo '?')"
  echo "cpu_model $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ *//')"
  echo "kernel $(uname -r)"
  if command -v hyprctl >/dev/null; then
    echo "monitors $(hyprctl monitors -j 2>/dev/null | python3 -c 'import json,sys; print(", ".join("%s %dx%d@%.0fHz scale %g" % (m["name"], m["width"], m["height"], m["refreshRate"], m["scale"]) for m in json.load(sys.stdin)))' 2>/dev/null)"
  fi
}
bg_version() { python3 -c 'import json,sys; print(json.load(open(sys.argv[1])).get("version",""))' "$bgdir/$1/manifest.json" 2>/dev/null; }
# live: the running wallpaper over N seconds (read-only)
bench_live() {
  local secs="${1:-20}" pid t0 t1 tck r peak=0 sum=0 n=0 cpu last="" samples out
  pid=$(pgrep -x dynb | head -1)
  [ -z "$pid" ] && { echo "DynB not running"; return 1; }
  mkdir -p "$state_dir"
  samples=$(mktemp)
  tck=$(getconf CLK_TCK)
  t0=$(awk '{print $14+$15}' "/proc/$pid/stat")
  for _ in $(seq "$secs"); do
    sleep 1
    [ -d "/proc/$pid" ] || { rm -f "$samples"; echo "DynB exited during benchmark"; return 1; }
    r=$(awk '/VmRSS/{print $2}' "/proc/$pid/status")
    sum=$((sum + r)); n=$((n + 1)); [ "$r" -gt "$peak" ] && peak=$r
    # one sample per new usage file (written every ~3 s)
    if [ -f "$rt/usage" ] && [ "$(stat -c %Y "$rt/usage")" != "$last" ]; then
      last=$(stat -c %Y "$rt/usage"); cat "$rt/usage" >> "$samples"; echo "--" >> "$samples"
    fi
  done
  t1=$(awk '{print $14+$15}' "/proc/$pid/stat")
  cpu=$(awk -v a="$t0" -v b="$t1" -v k="$tck" -v s="$secs" 'BEGIN{printf "%.1f", (b-a)/k/s*100}')
  out="$rt/bench.txt"
  {
    echo "date $(date '+%F %H:%M')"
    echo "mode live $secs s, running wallpaper, ms summed over outputs per render tick"
    sysinfo
    awk '$1=="commit"{print "commit_running " $2} $1=="gl_renderer"||$1=="gl_version"' "$rt/info" 2>/dev/null
    local bg; bg=$(awk '$1=="background"{print $2}' "$rt/info" 2>/dev/null); bg=${bg:-${PRESET:-$DEFAULT_BG}}
    echo "background $bg v$(bg_version "$bg")"
    echo "target_fps ${FPS:-30}"
    echo "cpu $cpu"
    echo "rss_avg $((sum / n / 1024))"
    echo "rss_peak $((peak / 1024))"
    # per-output fps from the last sample
    awk '$1=="fps"{f=$2} $1=="outputs"{o=$2} END{ if(f=="") {print "fps ?"; exit}
      nf=split(f,a,"/"); no=split(o,b,"/"); s=""; for(i=1;i<=nf;i++) s=s (i>1?", ":"") (i<=no?b[i]" ":"") a[i]; print "fps " s }' "$samples"
    # parts/flush/step/swap/total averaged over all samples
    awk '$1=="--"||$1=="fps"||$1=="outputs"{next} {k=$1; if(NF<3) x[k]=1; gsub("%","",$3); ms[k]+=$2; sh[k]+=$3; c[k]++}
      END{for(k in ms){ if(x[k]) printf "%s %.3f\n", k, ms[k]/c[k];
                         else printf "part %s %.3f %.1f\n", k, ms[k]/c[k], sh[k]/c[k] }}' "$samples" | sort -k1,1 -k3,3nr
  } > "$out"
  rm -f "$samples"
  local line="$(date '+%F %H:%M') ${PRESET:-$DEFAULT_BG} @${FPS:-30}fps ${secs}s: CPU ${cpu}% RAM avg $(awk '$1=="rss_avg"{print $2}' "$out") MB peak $(awk '$1=="rss_peak"{print $2}' "$out") MB frame $(awk '$1=="total"{print $2}' "$out") ms"
  echo "$line" >> "$state_dir/bench.log"
  command -v notify-send >/dev/null && notify-send -a DynB "DynB benchmark" "$line"
  cat "$out"
}
# offscreen suite (engine/tools/bench.py): suite CMD [ARGS]; results in $state_dir/bench
suite() {
  command -v python3 >/dev/null || die "the offscreen benchmark needs python3"
  build --if-stale || die "build failed, see $rt/build.log"
  DYNB_BIN="$bin" DYNB_STATE="$state_dir/bench" python3 "$engine/tools/bench.py" "$@"
}
# one background, offscreen, at the biggest output size; also the "last result" of the tray and store
bench_offline() {
  local id="$1" size
  valid_id "$id"; present "$id" || die "no backgrounds/$id (ctl.sh install $id)"
  size=$(hyprctl monitors -j 2>/dev/null | python3 -c 'import json,sys; m=max(json.load(sys.stdin), key=lambda m: m["width"]*m["height"]); print("%dx%d" % (m["width"], m["height"]))' 2>/dev/null)
  suite run "$id" --size "${2:-${size:-2560x1440}}" --kv "$rt/bench.part" || return 1
  { echo "date $(date '+%F %H:%M')"; sysinfo; cat "$rt/bench.part"; } > "$rt/bench.txt"; rm -f "$rt/bench.part"
}
# last result as markdown -> clipboard
bench_copy() {
  local f="$rt/bench.txt" out
  if [ "$1" = all ]; then out=$(suite md) || return 1; else
  [ -f "$f" ] || { echo "no benchmark yet"; return 1; }
  out=$(python3 - "$f" <<'EOF'
import sys
kv, parts, extra = {}, [], []
for l in open(sys.argv[1]):
    f = l.split()
    if not f: continue
    if f[0] == "part": parts.append(f[1:4])
    elif f[0] in ("flush", "swap", "step", "total", "worst", "gpu"): extra.append((f[0], f[1]))
    else: kv[f[0]] = l.split(None, 1)[1].strip() if len(f) > 1 else ""
g = kv.get
o = ["### DynB benchmark", ""]
o.append(f"- date: {g('date','?')}")
o.append(f"- mode: {g('mode','?')}")
c = g("commit", "?")
if g("commit_running") and g("commit_running") != c: c += f" (running build: {g('commit_running')})"
o.append(f"- DynB: {g('version','?')}, commit {c}")
o.append(f"- background: {g('background','?')}")
o.append(f"- GPU: {g('gl_renderer','?')} | {g('gl_version','?')}")
o.append(f"- outputs: {g('monitors','?')}")
o.append(f"- CPU: {g('cpu_model','?')}, kernel {g('kernel','?')}")
if "target_fps" in kv: o.append(f"- target fps: {g('target_fps')}")
if "fps" in kv: o.append(f"- drawn fps per output: {g('fps')}")
if "cpu" in kv: o.append(f"- process: CPU {g('cpu')}% of one core, RAM avg {g('rss_avg','?')} MB (peak {g('rss_peak','?')} MB)")
o += ["", "| part | ms/frame | share of draw |", "|---|---|---|"]
cap = lambda k: k.replace("_", " ")[:1].upper() + k.replace("_", " ")[1:]
o += [f"| {cap(k)} | {ms} | {sh}% |" for k, ms, sh in parts]
o += [f"| {cap(k)} | {v} | |" for k, v in extra]
print("\n".join(o))
EOF
)
  fi
  if command -v wl-copy >/dev/null; then printf '%s\n' "$out" | wl-copy; echo "copied"; else printf '%s\n' "$out"; fi
  command -v notify-send >/dev/null && notify-send -a DynB "DynB" "Benchmark result copied"
  return 0
}

case "$1" in
  pause) [ "$(state)" = running ] && toggle_pause ;;
  resume) [ "$(state)" = paused ] && toggle_pause ;;
  start) [ "$(state)" = off ] && start ;;
  stop) pids >/dev/null && log "stopping the wallpaper"; stop ;;
  restart) start ;;
  monitors)
    case "$2" in different | same) ;; *) die "usage: ctl.sh monitors different|same" ;; esac
    setkey MONITORS "$2"; restart_if_running ;;
  fps) f=${2:-30}; [ "$f" -ge 30 ] 2>/dev/null || f=30; setkey FPS "$f"; fps_changed ;;
  use) use_bg "$2" ;;
  list) list_bg ;;
  install) install_bg "$2" ;;
  remove) remove_bg "$2" ;;
  new) new_bg "$2" "$3" ;;
  preview) preview_bg "$2" "$3" ;;
  thumb) thumb_bg "$2" "$3" ;;
  index) index_bg ;;
  check) check ;;
  update) [ "$2" = auto ] && auto=1; update ;;
  verify) verify_tag "$2" ;;
  build) case "$2" in --if-stale | --start) auto=1 ;; esac; build "$2" ;;
  full) full ;;
  log) tail -n 100 "$logfile" 2>/dev/null || echo "no log yet" ;;
  bench) if [ -z "$2" ] || [[ "$2" =~ ^[0-9]+$ ]]; then bench_live "$2"; else bench_offline "$2" "$3"; fi ;;
  bench-all) suite run "${@:2}" ;;
  bench-check) suite check "${@:2}" ;;
  bench-baseline) suite baseline ;;
  bench-report) suite show ;;
  bench-copy) bench_copy "$2" ;;
  *) echo "$usage"; exit 1 ;;
esac
