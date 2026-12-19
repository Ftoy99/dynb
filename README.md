<div align="center">

# DynB

DynB = **Dyn**amic **B**ackgrounds: animated live wallpapers for Hyprland and Wayland, drawn natively in Rust. Pick a living alien-world city at early morning, a turning night sky over the mountains, or add your own.

[![Latest release](https://img.shields.io/github/v/release/Ftoy99/dynb?sort=semver&label=release)](https://github.com/Ftoy99/dynb/releases/latest)
[![License: MIT](https://img.shields.io/github/license/Ftoy99/dynb)](LICENSE)
[![Platform: Hyprland / Wayland](https://img.shields.io/badge/platform-Hyprland%20%7C%20Wayland-7b5cff)](#requirements)
[![CI](https://github.com/Ftoy99/dynb/actions/workflows/ci.yml/badge.svg)](https://github.com/Ftoy99/dynb/actions/workflows/ci.yml)

![Koi Pond, the default background, animated](docs/media/koi_pond.webp)

[Download](https://github.com/Ftoy99/dynb/releases/latest) ·
[Install](#install) ·
[Backgrounds](#available-backgrounds) ·
[Screenshots](#screenshots) ·
[Changelog](CHANGELOG.md)

</div>

## Features

- **Living koi pond.** Koi Pond, the default background: koi that school, rise to feed and leap, drifting lily pads, a reef, paper lanterns, the night sky mirrored in the water, and four seasons.
- **Live city simulation.** Morning City: a violet, blue and pink sunrise over an alien city, with commuters, a train, skyways, drones, bird flocks, steam, lamps and petals, all moving on their own.
- **Satellite mesh.** A network of satellites crosses the sky and links up overhead.
- **Rocket launches.** Every so often a rocket lifts off from the edge of the city.
- **Every monitor its own.** All monitors are found automatically, and each shows its own variation of the scene, at the same time of day. Prefer one picture everywhere? Turn it off in the tray or store; monitors of the same size then share one drawing, which saves CPU and memory.
- **Low CPU.** One Wayland layer-shell process for all monitors, an FPS cap (30 to 120), and a pause that keeps the tray alive.
- **Tray icon.** Pause, FPS, background, usage, benchmark and updates from the system tray.
- **Store.** A small separate window to browse, install, switch and remove backgrounds.
- **Per-part usage.** See what each part of the scene costs per frame, live.
- **Benchmark.** Measure CPU, RAM and frame rate, then copy the result as a table.

## Install

### Arch Linux (package)

`dynb-git` is coming to the AUR. Until then, build the same package locally:

```sh
git clone https://github.com/Ftoy99/dynb && cd dynb/packaging/aur/dynb-git
makepkg -si            # builds and installs dynb-git
dynb &                 # start; add `exec-once = dynb` to your Hyprland config to autostart
```

All backgrounds are built in; `dynb-ctl` controls it (`dynb-ctl use space`, `dynb-ctl fps 60`, `dynb-ctl bench`). Update by rebuilding (`makepkg -si` again), later with your AUR helper. Package files: [packaging/aur/dynb-git](packaging/aur/dynb-git).

### Manual

```sh
# 1. Clone the latest release (not main)
tag=$(curl -fsSL https://api.github.com/repos/Ftoy99/dynb/releases/latest | grep -m1 '"tag_name"' | cut -d'"' -f4)
git clone --filter=blob:none --no-checkout https://github.com/Ftoy99/dynb.git ~/dynb
cd ~/dynb
git sparse-checkout set engine backgrounds/koi_pond
git checkout "$tag"

# 2. Build (as your user, no sudo)
cd engine && cargo build --release

# 3. Start it
~/dynb/engine/hyprland/ctl.sh start
```

Then make it start with Hyprland. In `hyprland.conf`:

```ini
exec-once = ~/dynb/engine/hyprland/run.sh
```

or, with a Lua config:

```lua
hl.exec_once(os.getenv("HOME") .. "/dynb/engine/hyprland/run.sh")
```

Prebuilt binaries are attached to each [release](https://github.com/Ftoy99/dynb/releases/latest) as `dynb-vX.Y.Z-linux-x86_64.tar.gz`. `tar -xzf dynb-vX.Y.Z-linux-x86_64.tar.gz -C ~` gives `~/dynb` with the same layout as the repo, ready to run (no Rust needed). All backgrounds are built in. It updates itself like the source install, by downloading the next signed release instead of building it. (v1.0.0 cannot: download once by hand.)

### Installation prompt with AI assistant

Paste this into Claude Code or another coding agent running on the machine:

```text
Install dynb, an animated Hyprland wallpaper, from https://github.com/Ftoy99/dynb.
Follow AGENTS.md in that repository exactly (read it from
https://raw.githubusercontent.com/Ftoy99/dynb/main/AGENTS.md before doing anything).

Rules:
- Install only the latest official release tag (vX.Y.Z), never the main branch.
- Clone into ~/dynb with a sparse checkout, as AGENTS.md describes.
- Check every dependency first and tell me which ones are missing and the
  command to install them; ask me before installing system packages.
- Build as my user, no sudo.
- Do not edit my Hyprland config yourself: show me the exact exec-once line
  and where it goes, and wait for my OK.
- Start DynB, then verify it with the checks in AGENTS.md
  (layer present, tray icon present, `ctl.sh bench 10`) and show me the output.
```

## Screenshots

The store: browse, install and switch backgrounds, check for engine updates, run a benchmark.

![DynB store](docs/media/store.png)

Space with the aurora up:

![Space background, animated](docs/media/space.webp)

## Usage

Right-click the tray icon:

| Menu item | What it does |
|---|---|
| Pause / Resume | Freezes the scene; the tray stays alive |
| FPS | Frame cap: 120, 60 or 30 |
| Background | Switch between installed backgrounds |
| Different scene on each monitor | On: every monitor its own variation. Off: the same scene on all of them, with less CPU and memory |
| Usage | Live frame cost of each part, plus Run benchmark and Copy last result |
| Store… | Opens the store window |
| Restart / Quit | Restart or stop the wallpaper |
| Auto-check for updates | Checks for a new release at most every 6 h |
| Install updates automatically | Off by default. On: a new release found by the check is installed and the wallpaper restarts; while paused it waits |

The store (`dynb-store`) is its own small process, so it adds nothing to the wallpaper's memory. It lists the backgrounds on GitHub with previews and lets you Install, Use or Remove them. Each one says which DynB version it needs; if yours is older, Install updates DynB first. Koi Pond is the default and cannot be removed. It also shows live usage and the last benchmark.

Everything is scriptable through `engine/hyprland/ctl.sh`:

```sh
ctl.sh start | stop | restart | pause
ctl.sh fps 30
ctl.sh monitors different | same
ctl.sh install <id> | remove <id>
ctl.sh bench [secs] | bench-all | bench-copy
ctl.sh update
```

Settings live in `~/.config/dynb/settings`.

## Updates

DynB updates only from official releases, never from `main`. The tray (or `ctl.sh update`) asks the GitHub releases API for the latest non-prerelease version; if it is newer than yours, it verifies that the tag is signed with the DynB release key, checks it out, rebuilds and restarts. A prebuilt install downloads the new tarball instead, checks its signature and that it runs on your system, then replaces its files: no Rust needed. Anything with a bad signature is refused. Your installed backgrounds and settings are kept, and new backgrounds are never switched on for you.

Versions are `X.Y.Z`:

- `v1.0.0` is the first release.
- Fixes bump the last number: `v1.0.1`.
- New features or larger changes bump the middle: `v1.1.0`.

## Backgrounds

### Available backgrounds

| | Background | What you see | Cost |
|---|---|---|---|
| <img src="docs/media/koi_pond.webp" width="320"> | **Koi Pond** (default) | A pond at night from above: a koi school, lily pads, frogs and a reef. The starry sky is mirrored in the water, with paper lanterns, shooting stars and a Milky Way that slowly turns; seasons pass and winter freezes it over. GPU shaders. | ~0.1 ms/frame |
| <img src="docs/media/morning_city.gif" width="320"> | **Morning City** | Violet sunrise over an alien city: commuters, cyclists, a train, skyways, drones, bird flocks, rocket launches, a satellite mesh, lamps, petals and wind. | ~0.4 ms/frame |
| <img src="docs/media/space.webp" width="320"> | **Space** | Night sky over mountains and a lake: slowly turning stars, zodiac constellations, galaxies, a black hole, a Starlink mesh, a space station, planes, meteor showers, aurora, an observatory with a laser guide star. | ~0.3 ms/frame |
| <img src="docs/media/opal.webp" width="320"> | **Opal** | Pastel liquid marble: teal, mint, peach, pink and violet folds slowly flowing into each other under drifting, twinkling specks. GPU shader. | ~0.01 ms/frame, the lightest |

Cost is CPU time per frame at 2560x1440 on a Ryzen 7 5800X, measured offscreen (`ctl.sh bench-all`); all run well under 10 % of one core at 60 fps.

### Get more

- **From the store:** tray, Store…, then Install and Use. Or `ctl.sh install <id>`.
- **Make your own:** `ctl.sh new <id>` scaffolds `backgrounds/<id>/` from a template (`manifest.json`, `preview.png`, `src/`, `assets/`). Look at it with `ctl.sh preview`, render the store image with `ctl.sh thumb <id>`.
- Full guide: [backgrounds/README.md](backgrounds/README.md).

### Contribute a background

Anyone can add a background; each one is a self-contained folder, and the engine picks it up at build time.

1. Fork the repo and clone your fork.
2. `engine/hyprland/ctl.sh new <id> "<Name>"`: `<id>` is lowercase letters, digits and `_`.
3. Write your parts in `backgrounds/<id>/src/` (API and perf rules: [backgrounds/README.md](backgrounds/README.md)). Check it with `ctl.sh preview <id>` and `ctl.sh use <id>`.
4. `ctl.sh bench <id>`: keep it under ~1 ms/frame at 2560x1440 (Morning City's level).
5. `ctl.sh thumb <id>` (store preview, under 150 KB) and `ctl.sh index` (store catalogue).
6. Open a pull request that touches only `backgrounds/<id>/` and `backgrounds/index.json`. Put the benchmark table (`ctl.sh bench-copy`) and a screenshot in the description.

Rules: original art only (no copied games, logos or brands), no network access, no new crate dependencies without asking in an issue first.

## Performance and benchmark

```sh
ctl.sh bench 20      # measure for 20 s (read-only)
ctl.sh bench-copy    # copy the result to the clipboard as a Markdown table
ctl.sh bench-all     # every background, offscreen: CPU, GPU, memory, cost per part, history
```

`bench-all` takes about 2 s per background, does not touch the running wallpaper, and writes a report page (its path is printed last). How to read it and use it while optimising: [backgrounds/README.md](backgrounds/README.md#benchmarking).

The tray's Usage menu (Run benchmark, Copy last result) and the store do the same. The result has CPU (% of one core), RAM, drawn fps and the cost of each scene part per frame. A history line goes to `~/.local/state/dynb/bench.log`.

To optimise, paste the copied table into Claude (or another assistant) together with the background's `src/`, for example: "Here is my DynB benchmark. Which parts cost the most, and how can I make them cheaper without changing the look?" Lowering the FPS cap is the quickest win.

## Requirements

- Hyprland, or another wlroots-based Wayland compositor with `wlr-layer-shell`
- A GPU with OpenGL ES 2/3 (EGL)
- Rust toolchain (stable `cargo`), to build
- `git`, `curl`, `ssh-keygen` (openssh, verifies updates)
- `wl-clipboard` (benchmark copy), `libnotify` (`notify-send`)
- A system tray host (for example Waybar's tray module) for the tray icon

## Contributing and releasing

Contributions, issues and ideas are welcome: new backgrounds, engine speed-ups, bug reports, or just a wish for a scene. [Open an issue](https://github.com/Ftoy99/dynb/issues/new) or a pull request. CI builds every push and pull request to `main`. New backgrounds: [backgrounds/README.md](backgrounds/README.md). Cutting a version: [RELEASING.md](RELEASING.md). Notes for AI agents: [AGENTS.md](AGENTS.md).

## License

MIT, see [LICENSE](LICENSE). Made by Ftoy99.

<sub>Keywords: live wallpaper, animated wallpaper, dynamic wallpaper, dynamic background, Hyprland wallpaper, Wayland wallpaper, wlr-layer-shell, Linux desktop, Rust, OpenGL, pixel city, night sky, aurora, Starlink, low CPU.</sub>
