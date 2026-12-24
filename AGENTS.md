# AGENTS.md: installing dynb

Instructions for AI coding agents (Claude Code and others) installing dynb for a user. Follow the steps in order. Each step has a check; stop and report if a check fails.

Paths used below: repo `~/dynb`, engine `~/dynb/engine`, control script `~/dynb/engine/hyprland/ctl.sh`.

## Rules

- Install only the latest official release tag `vX.Y.Z`. Never check out `main`.
- Build as the user. **No `sudo`** for cloning, building or running.
- **Do not edit the user's compositor config** (`~/.config/hypr/*`) without asking. Show the exact line and where it goes, and wait for a yes.
- Ask before installing system packages; give the user the exact command for their distro.
- Do not change `~/.config/dynb/settings` by hand; use `ctl.sh`.
- Do not delete an existing `~/dynb`. If it exists, report it and ask.

## 1. Check dependencies

Run each line; every one must succeed.

```sh
echo "$XDG_SESSION_TYPE"                 # must print: wayland
hyprctl version                          # Hyprland running (other wlroots compositors: check they support wlr-layer-shell)
git --version
curl --version | head -1
python3 --version                        # ctl.sh uses it to list and update
command -v ssh-keygen                    # openssh, verifies updates
command -v wl-copy                       # wl-clipboard
command -v notify-send                   # libnotify
```

Step 4 downloads the release's ready programs. Only if it has to compile (it says `building`, for example on a processor or system the download does not run on) are these needed too:

```sh
cargo --version && rustc --version       # Rust stable toolchain, 1.95 or newer
pkg-config --exists wayland-client egl glesv2 xkbcommon && echo ok   # build libs
```

If something is missing, tell the user the package names. Typical:

| Distro | Command |
|---|---|
| Arch | `sudo pacman -S --needed rust git curl python openssh wl-clipboard libnotify wayland libxkbcommon mesa pkgconf` |
| Debian/Ubuntu | `sudo apt install git curl python3 openssh-client wl-clipboard libnotify-bin libwayland-dev libxkbcommon-dev libegl-dev libgles-dev pkg-config` plus Rust from rustup |
| Fedora | `sudo dnf install rust cargo git curl python3 openssh wl-clipboard libnotify wayland-devel libxkbcommon-devel mesa-libEGL-devel mesa-libGLES-devel pkgconf-pkg-config` |

A system tray host (for example Waybar with the `tray` module) is needed to see the tray icon. Check: `pgrep -x waybar` or ask the user what bar they use.

## 2. Find the latest release tag

```sh
tag=$(curl -fsSL https://api.github.com/repos/Ftoy99/dynb/releases/latest \
      | grep -m1 '"tag_name"' | cut -d'"' -f4)
echo "$tag"                              # check: matches ^v[0-9]+\.[0-9]+\.[0-9]+$
```

`/releases/latest` never returns drafts or prereleases. Cross-check it against the newest stable tag in git:

```sh
newest=$(git ls-remote --tags --refs --sort=-v:refname https://github.com/Ftoy99/dynb.git 'v*' \
      | awk -F/ '{print $3}' | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | head -1)
echo "$newest"                           # check: same as $tag
```

If they differ, a release is being published or the API answer is cached (about a minute): wait two minutes and run both again. Still different: stop and ask the user. If the API is rate-limited, use `tag=$newest`.

## 3. Clone (sparse, release tag only)

```sh
git clone --filter=blob:none --no-checkout https://github.com/Ftoy99/dynb.git ~/dynb
cd ~/dynb
git sparse-checkout set engine backgrounds/koi_pond
git checkout "$tag"
```

Checks:

```sh
git -C ~/dynb describe --tags --exact-match    # prints $tag
test -x ~/dynb/engine/hyprland/run.sh && test -x ~/dynb/engine/hyprland/ctl.sh && echo ok
test -f ~/dynb/backgrounds/index.json && test -f ~/dynb/backgrounds/koi_pond/manifest.json && echo ok
```

The sparse set holds the engine and the default background only; `ctl.sh install <id>` adds other backgrounds later.

## 4. Get the programs

```sh
~/dynb/engine/hyprland/ctl.sh build
```

Downloads them, or compiles them (under a minute to a few minutes). Check:

```sh
test -x ~/dynb/engine/target/release/dynb && test -x ~/dynb/engine/target/release/dynb-store && echo ok
```

## 5. Autostart (ask first)

Find the live config: `hyprctl systeminfo | grep configProvider` says `lua` when Hyprland uses `hyprland.lua`; otherwise it is `hyprland.conf`. Both files can exist, only one is used. Show the user the line for that file. Do not write it yourself unless they say yes.

`~/.config/hypr/hyprland.conf`:

```ini
exec-once = ~/dynb/engine/hyprland/run.sh
```

`~/.config/hypr/hyprland.lua` (if it already has a `hyprland.start` block, add only the `hl.exec_cmd` line there):

```lua
hl.on("hyprland.start", function()
    hl.exec_cmd(os.getenv("HOME") .. "/dynb/engine/hyprland/run.sh")
end)
```

If another wallpaper program (hyprpaper, swww) also starts at login, the one that starts last is drawn on top. Launched in the same block, the other one often wins and covers DynB (seen at a real login with hyprpaper). Use the delayed command by default whenever such a program starts at login, in place of the plain path:

```sh
bash -c "sleep 3; exec $HOME/dynb/engine/hyprland/run.sh"
```

In Lua, escape the inner quotes: `hl.exec_cmd("bash -c \"sleep 3; exec $HOME/dynb/engine/hyprland/run.sh\"")`.

## 6. Start

```sh
~/dynb/engine/hyprland/ctl.sh start
sleep 3
```

## 7. Verify

```sh
pgrep -x dynb                                  # a PID
hyprctl layers | grep -i dynb                  # one background layer per monitor
busctl --user list | grep StatusNotifierItem | grep -w dynb   # DynB's own tray item, not another app's
~/dynb/engine/hyprland/ctl.sh bench 10         # prints cpu, rss_avg, fps, per-part costs
```

Report to the user: the tag installed, the `bench` output (cpu, rss_avg, fps), and whether the tray icon shows. Logs if anything fails: `~/.local/state/dynb/dynb.log` (`ctl.sh log`), `$XDG_RUNTIME_DIR/dynb/rust.log` and `$XDG_RUNTIME_DIR/dynb/build.log`.

## Update

```sh
~/dynb/engine/hyprland/ctl.sh update
```

Moves to the latest release tag (refused if it is not signed with the DynB release key), downloads or rebuilds the programs and restarts. Never `git pull` main.

## Uninstall

```sh
~/dynb/engine/hyprland/ctl.sh stop
rm -rf ~/dynb ~/.config/dynb ~/.cache/dynb ~/.local/state/dynb "${XDG_RUNTIME_DIR:-/tmp}/dynb"
```

Then ask the user to remove the autostart line from their Hyprland config (or remove it with their OK).

## Do not

- Use `sudo` for anything except system packages the user approved.
- Check out or build `main`, or `git pull` inside `~/dynb`.
- Edit the compositor config, systemd units or shell profiles without asking.
- Kill other wallpaper daemons (hyprpaper, swww) without asking; tell the user they may cover or be covered by dynb.
- Commit, push or open issues on the user's behalf.
