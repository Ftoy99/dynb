# dynb

Animated wallpaper for KDE Plasma 6, written in QML. Scenes are presets; the
first one is "Morning City" (commuters, a train, a plane with a contrail,
satellites, bird flocks, steam, flickering lamps, cherry petals).

## Features
- Several presets, picked in the wallpaper settings
- Speed multiplier, FPS cap (default 30), petals on/off, pause switch
- Simulation stops while the wallpaper is hidden
- Pure QML, no compiled parts

## Install
Needs Plasma 6 and `kpackagetool6`.

    ./install.sh      # install or upgrade under ~/.local
    ./apply.sh        # optional: set dynb as wallpaper on all desktops
    ./uninstall.sh    # remove (switch to another wallpaper first)

Or choose "dynb" in Desktop and Wallpaper settings.

## Presets
| id | name |
|---|---|
| `morning_city` | Morning City |

## Add a preset
1. Create `package/contents/ui/presets/<id>/Scene.qml`. Root item must expose
   the properties `speed` (real), `fps` (int), `running` (bool), `petals`
   (bool); optional `simMs` and `ticks` for perf checks. Use components from
   `package/contents/ui/common/`.
2. Add `{ id: "<id>", name: "<Name>" }` to `package/contents/ui/presets.js`.
3. Preview it, then `./install.sh`.

## Preview tools
    qml preview/preview.qml -- <preset> [shot.png] [seconds] [w] [h] [speed]
    preview/live.sh [preset] [w] [h]      # window that reloads on file changes

With a shot path the preview renders for the given seconds, saves a PNG and
prints `PERF fps=... simMs=... ticks=...`.

## Store and updates (Hyprland, Rust engine)
Tray right-click -> "Store…" opens `dynb-store`, a separate small window
(its own process, so the wallpaper's RAM is unchanged). It lists the presets in
`presets/index.json` on GitHub (falls back to the local copy when offline).

- Morning City is the default: it ships with the app and cannot be removed.
- Preset code ships with the repo source, so nothing is downloaded per preset.
  "Install" only adds the preset id to `PRESETS=` in `~/.config/dynb/settings`;
  "Remove" takes it out; "Use" sets `PRESET=` and restarts the wallpaper.
  The tray's Preset menu lists only installed presets.
- A preset that is on GitHub but not yet in your copy shows "needs an engine
  update first".
- Engine updates (`UPDATE=engine`, default; `off` disables the check) only
  update how the app works: `ctl.sh check` runs `git fetch` and reports whether
  origin is ahead; `ctl.sh update` fast-forwards, rebuilds and restarts. New
  presets from an update are never installed or switched on; they just show up
  in the store. The tray checks at most every 6 h (git fetch only) and shows
  "Update available" when there is one; toggle "Auto-check for updates" there.
- Usage: tray "Usage" submenu and the store show the per-part frame cost.
  `ctl.sh bench [secs]` (default 20, read-only) measures CPU, RAM and fps,
  writes `$XDG_RUNTIME_DIR/dynb/bench.txt` and appends a line to
  `~/.local/state/dynb/bench.log`.

Add a preset to the store: add its scene code, an entry in
`presets/index.json` (`id, name, description, author, version, thumb, default`)
and a 640x360 `presets/<id>/thumb.png`.

## Updates
See tools/README.md.

## License
MIT, see LICENSE.
