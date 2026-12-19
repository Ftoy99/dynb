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

## Updates
See tools/README.md.

## License
MIT, see LICENSE.
