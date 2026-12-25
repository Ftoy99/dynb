#!/usr/bin/env bash
# Install dynb from its latest release (AGENTS.md says how an agent uses this).
# It never uses sudo and never changes the compositor config: it prints what you have to do.
usage="usage: install.sh check | install | verify
  check     what is missing, and the command that installs it; changes nothing
  install   clone the latest release into ~/dynb, get its programs, start it, verify
  verify    is it running: process, layer, tray icon, cost"
set -uo pipefail
github=https://github.com/Ftoy99/dynb.git
api=https://api.github.com/repos/Ftoy99/dynb/releases/latest
dir=$HOME/dynb ctl=$HOME/dynb/engine/hyprland/ctl.sh
stop() { echo "STOP: $1" >&2; exit 1; }
have() { command -v "$1" >/dev/null; }
hyprland() { hyprctl layers >/dev/null 2>&1; }

# command, then its package on Arch, Debian/Ubuntu, Fedora
tools="git git git git
curl curl curl curl
python3 python python3 python3
ssh-keygen openssh openssh-client openssh
wl-copy wl-clipboard wl-clipboard wl-clipboard
notify-send libnotify libnotify-bin libnotify"
distro() {
  case " $(. /etc/os-release 2>/dev/null; echo "${ID:-} ${ID_LIKE:-}") " in
    *" arch "*) column=2 add="sudo pacman -S --needed" build="rust wayland libxkbcommon mesa pkgconf" ;;
    *" debian "* | *" ubuntu "*) column=3 add="sudo apt install" build="libwayland-dev libxkbcommon-dev libegl-dev libgles-dev pkg-config (and Rust from rustup)" ;;
    *" fedora "*) column=4 add="sudo dnf install" build="rust cargo wayland-devel libxkbcommon-devel mesa-libEGL-devel mesa-libGLES-devel pkgconf-pkg-config" ;;
    *) column=1 add="install with your package manager:" build="Rust, pkg-config and the development files of wayland, xkbcommon, EGL and GLES" ;;
  esac
}
check() {
  local missing="" line rust
  distro
  case "${XDG_SESSION_TYPE:-}" in wayland | x11) ;; *) stop "no desktop session here (XDG_SESSION_TYPE=${XDG_SESSION_TYPE:-})" ;; esac
  hyprland || echo "note: this is not Hyprland; the desktops it works on: https://github.com/Ftoy99/dynb#where-it-runs"
  pgrep -x waybar >/dev/null || echo "note: the tray icon needs a system tray, for example Waybar's tray module"
  while read -r line; do
    have "${line%% *}" || missing+=" $(cut -d' ' -f$column <<< "$line")"
  done <<< "$tools"
  rust=$(cargo --version 2>/dev/null | cut -d' ' -f2)
  if [ "$(printf '1.95\n%s\n' "${rust:-0}" | sort -V | head -1)" != 1.95 ] ||
    ! pkg-config --exists wayland-client egl glesv2 xkbcommon 2>/dev/null; then
    echo "note: needed only if the release's ready programs do not run here (Rust 1.95 or newer): $add $build"
  fi
  [ -z "$missing" ] || stop "missing. Ask the user before running: $add$missing"
  echo "ok: everything needed is here"
}
# a git tag can exist before its release is public, so git is asked only when the API is not reached
latest() {
  local tag
  tag=$(curl -fsSL --max-time 20 "$api" | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p')
  [ -n "$tag" ] || tag=$(git ls-remote --tags --refs --sort=-v:refname "$github" 'v*' | sed 's#.*/##' | grep -xE 'v[0-9]+\.[0-9]+\.[0-9]+' | head -1)
  [[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || stop "no release found (offline?)"
  echo "$tag"
}
autostart() {
  local run="$dir/engine/hyprland/run.sh" other
  other=$(pgrep -lx 'hyprpaper|swww-daemon|awww-daemon|swaybg|mpvpaper' | cut -d' ' -f2 | paste -sd' ')
  echo "To start it at login, show the user this and add it only after a yes:"
  if [ -n "$other" ]; then
    echo "($other also draws a wallpaper: the one that starts last is on top, so DynB waits 3 s. Ask before stopping $other.)"
    run="bash -c \"sleep 3; exec $run\""
  fi
  if ! hyprland; then
    printf '%s\n' "$run" "How on this desktop: https://github.com/Ftoy99/dynb#linux-download"
  elif hyprctl systeminfo 2>/dev/null | grep -q 'configProvider.*lua'; then
    echo "~/.config/hypr/hyprland.lua (only the hl.exec_cmd line if there is a hyprland.start block already):"
    printf 'hl.on("hyprland.start", function()\n    hl.exec_cmd("%s")\nend)\n' "${run//\"/\\\"}"
  else
    printf '%s\n' "~/.config/hypr/hyprland.conf:" "exec-once = $run"
  fi
}
verify() {
  local bad=
  see() { if eval "$2" >/dev/null 2>&1; then echo "ok: $1"; else echo "FAILED: $1"; bad=1; fi; }
  see "dynb is running" "pgrep -x dynb"
  ! hyprland || see "it has a background layer" "hyprctl layers | grep -i dynb"
  see "tray icon" "busctl --user list | grep StatusNotifierItem | grep -w dynb"
  "$ctl" bench 10 | grep -E '^(version|background|cpu|rss_avg|fps) ' || bad=1
  [ -z "$bad" ] || stop "see ~/.local/state/dynb/dynb.log and ${XDG_RUNTIME_DIR:-/tmp}/dynb/{rust,build}.log"
}
install() {
  local tag
  [ ! -e "$dir" ] || stop "$dir exists already. Leave it and ask the user (to update it: $ctl update)"
  check
  tag=$(latest) || exit 1
  echo "installing $tag"
  { git clone -q --filter=blob:none --no-checkout "$github" "$dir" &&
    git -C "$dir" sparse-checkout set engine backgrounds/koi_pond &&
    git -C "$dir" checkout -q --detach "$tag"; } || { rm -rf "$dir"; stop "could not clone $tag"; }
  "$ctl" build || stop "no programs. After fixing it: $ctl build && $ctl start"
  "$ctl" start
  sleep 3
  verify
  autostart
}

[ "$(id -u)" != 0 ] || stop "run this as the user, without sudo"
case "${1:-}" in
  check | install | verify) "$1" ;;
  *) echo "$usage"; exit 1 ;;
esac
