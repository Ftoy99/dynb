<div align="center">

# DynB

**Your desktop, alive.** Animated backgrounds for Hyprland and Wayland, and now Windows, that barely touch your CPU.

Koi gliding under lily pads. A city waking up at sunrise. A night sky that really turns. A war fleet in moving brush strokes. Pick one, or build your own.

[![Latest release](https://img.shields.io/github/v/release/Ftoy99/dynb?sort=semver&label=release)](https://github.com/Ftoy99/dynb/releases/latest)
[![License: MIT](https://img.shields.io/github/license/Ftoy99/dynb)](LICENSE)
[![Platform: Hyprland / Wayland / Windows](https://img.shields.io/badge/platform-Hyprland%20%7C%20Wayland%20%7C%20Windows-7b5cff)](#requirements)
[![CI](https://github.com/Ftoy99/dynb/actions/workflows/ci.yml/badge.svg)](https://github.com/Ftoy99/dynb/actions/workflows/ci.yml)

![Koi Pond, the default background, animated](docs/media/koi_pond.webp)

[Install](#install) ·
[Backgrounds](#backgrounds) ·
[Store](#store) ·
[Download](https://github.com/Ftoy99/dynb/releases/latest) ·
[Changelog](CHANGELOG.md)

<sub>⭐ <b>Enjoying DynB?</b> <a href="https://github.com/Ftoy99/dynb">Star it on GitHub</a>: it is free, takes a second, and helps other people find it.</sub>

</div>

## Features

- **Never the same twice.** Not a looping video. Every scene is simulated and drawn live, so something new is always happening.
- **Light on CPU and memory.** Written in Rust. Koi Pond on two 1440p monitors, at 120 and 60 fps, takes about 4% of one CPU core and 86 MB of RAM.[^1]
- **Made for many monitors.** Every monitor is found automatically and gets its own version of the scene. Prefer the same picture everywhere? One click.
- **A store built in.** Browse backgrounds with previews, then install, switch or remove them with a click.
- **Everything in one window.** Frame rate (30, 60 or 120 fps), monitors, updates and performance. The tray icon stays out of the way: open, pause, quit.
- **Signed updates.** DynB finds new releases and can install them on its own, if you allow it. Each one must carry the DynB signature.
- **See what it costs.** Live cost of every part of the scene, and a 20 second benchmark you can copy and share.
- **Make your own.** One command creates a new background to start from. Share it with a pull request and it can join the store.

[^1]: Ryzen 7 5800X and Radeon RX 6650 XT, measured with `ctl.sh bench`. Numbers for every background are [below](#backgrounds).

## Where it runs

<div align="center">

[![Tests on every system](https://img.shields.io/github/actions/workflow/status/Ftoy99/dynb/ci.yml?branch=main&style=for-the-badge&label=tests%20on%20every%20system)](https://github.com/Ftoy99/dynb/actions/workflows/ci.yml?query=branch%3Amain)

<table>
<tr><th colspan="2" align="left">🟢 Works, tested automatically</th></tr>
<tr><td><img alt="Hyprland" src="https://img.shields.io/badge/Hyprland-1f1b2e?style=for-the-badge&amp;logo=hyprland&amp;logoColor=white"></td><td><img alt="Arch Linux" src="https://img.shields.io/badge/Arch_Linux-1793D1?style=for-the-badge&amp;logo=archlinux&amp;logoColor=white"> used every day</td></tr>
<tr><td><img alt="KDE Plasma" src="https://img.shields.io/badge/KDE_Plasma-1f1b2e?style=for-the-badge&amp;logo=kdeplasma&amp;logoColor=white"> on Wayland</td><td><img alt="Fedora" src="https://img.shields.io/badge/Fedora-51A2DA?style=for-the-badge&amp;logo=fedora&amp;logoColor=white"> <img alt="Ubuntu newest" src="https://img.shields.io/badge/Ubuntu_newest-E95420?style=for-the-badge&amp;logo=ubuntu&amp;logoColor=white"> <img alt="openSUSE" src="https://img.shields.io/badge/openSUSE-73BA25?style=for-the-badge&amp;logo=opensuse&amp;logoColor=white"></td></tr>
<tr><td><img alt="Sway" src="https://img.shields.io/badge/Sway-1f1b2e?style=for-the-badge&amp;logo=sway&amp;logoColor=white"></td><td><img alt="Ubuntu 24.04" src="https://img.shields.io/badge/Ubuntu_24.04-E95420?style=for-the-badge&amp;logo=ubuntu&amp;logoColor=white"> <img alt="Debian 13" src="https://img.shields.io/badge/Debian_13-A81D33?style=for-the-badge&amp;logo=debian&amp;logoColor=white"> <img alt="Arch Linux" src="https://img.shields.io/badge/Arch_Linux-1793D1?style=for-the-badge&amp;logo=archlinux&amp;logoColor=white"></td></tr>
<tr><td><img alt="labwc" src="https://img.shields.io/badge/labwc-1f1b2e?style=for-the-badge&amp;logo=wayland&amp;logoColor=white"> <img alt="Wayfire" src="https://img.shields.io/badge/Wayfire-1f1b2e?style=for-the-badge&amp;logo=wayland&amp;logoColor=white"> <img alt="river" src="https://img.shields.io/badge/river-1f1b2e?style=for-the-badge&amp;logo=wayland&amp;logoColor=white"></td><td><img alt="Arch Linux" src="https://img.shields.io/badge/Arch_Linux-1793D1?style=for-the-badge&amp;logo=archlinux&amp;logoColor=white"></td></tr>
<tr><th colspan="2" align="left">🟡 New or not tested yet</th></tr>
<tr><td><img alt="Windows" src="https://img.shields.io/badge/Windows-1f1b2e?style=for-the-badge"></td><td><img alt="Windows 11" src="https://img.shields.io/badge/Windows_11-0078D4?style=for-the-badge"> works, not yet tried with a real graphics card<br><img alt="Windows 10" src="https://img.shields.io/badge/Windows_10-0078D4?style=for-the-badge"> should work, not tested</td></tr>
<tr><td><img alt="niri" src="https://img.shields.io/badge/niri-1f1b2e?style=for-the-badge&amp;logo=niri&amp;logoColor=white"> <img alt="COSMIC" src="https://img.shields.io/badge/COSMIC-1f1b2e?style=for-the-badge&amp;logo=popos&amp;logoColor=white"></td><td>Should work, like other Wayland desktops with <code>wlr-layer-shell</code></td></tr>
<tr><th colspan="2" align="left">⚪ Not supported yet</th></tr>
<tr><td><img alt="GNOME" src="https://img.shields.io/badge/GNOME-1f1b2e?style=for-the-badge&amp;logo=gnome&amp;logoColor=white"> <img alt="Cinnamon" src="https://img.shields.io/badge/Cinnamon-1f1b2e?style=for-the-badge&amp;logo=cinnamon&amp;logoColor=white"> <img alt="XFCE" src="https://img.shields.io/badge/XFCE-1f1b2e?style=for-the-badge&amp;logo=xfce&amp;logoColor=white"></td><td>GNOME and desktops on X11</td></tr>
</table>

</div>

> [!NOTE]
> The 1.3.0 Linux download does not start on Ubuntu 24.04, Debian 13 and other systems with glibc older than 2.43. The next release fixes this; until then, [build it from source](#install) there.

**How it is tested:** DynB is started on each system, and every background and the store have to show on the screen. On Sway, screens are also plugged in, turned, resized and unplugged while it runs. This runs on every change (Hyprland: before a release, on a PC with a graphics card). The next releases are only published after their own Linux programs pass on every one of these systems.

Try it yourself with Docker and Python: `engine/tools/test_systems.py`. To add a system, add an entry to [`systems.json`](engine/tools/systems.json).

## Backgrounds

DynB comes with Koi Pond. The others are one click away in the [store](#store).

| | Background | What you see | CPU per frame |
|---|---|---|---|
| <img src="docs/media/koi_pond.webp" width="320"> | **Koi Pond** (default) | A pond at night, seen from above. Koi swim in a school, rise to feed and leap; frogs, lily pads and paper lanterns drift by. Stars mirror in the water, and winter freezes it over. | 0.08 ms |
| <img src="docs/media/morning_city.gif" width="320"> | **Morning City** | Sunrise over a waterfront city: commuters, cyclists, a train, drones, birds, cherry petals, satellites overhead and now and then a rocket launch. | 0.26 ms |
| <img src="docs/media/sky_isles.webp" width="320"> | **Sky Isles** | Cartoon islands floating over the clouds: waterfalls, a village, a steampunk mountain, a windmill and sparkling blue trees. Koi, balloons, biplanes and a whale pass by. Day and night. | 0.11 ms |
| <img src="docs/media/space.webp" width="320"> | **Space** | Night over mountains and a lake: a slowly turning sky, constellations, galaxies, a black hole, meteor showers, aurora and an observatory with a laser guide star. | 0.07 ms |
| <img src="docs/media/opal.webp" width="320"> | **Opal** | Pastel liquid marble: teal, mint, peach, pink and violet folds that flow into each other under twinkling specks. The lightest one. | 0.01 ms |
| <img src="docs/media/red_eclipse.webp" width="320"> | **Red Eclipse** | A sun in eclipse sets behind dark hills under a painted crimson sky: every brush stroke drifts, and a still lake mirrors it all. Now and then the strokes gather into something vast. | 0.04 ms |
| <img src="docs/media/black_hole.webp" width="320"> | **Black Hole** | A black hole tears a broken planet apart: its glowing core, fire and rocks stream into a bent, flowing disk. Every few minutes a piece falls in and a jet shoots out. | 0.01 ms |
| <img src="docs/media/tide_of_battle.webp" width="320"> | **Tide of Battle** | An oil painting that moves: ships full of soldiers row under great burnt banners toward a glowing temple by the sea. The cloth waves and wreckage floats by. | 0.03 ms |

At 2560x1440 on a Ryzen 7 5800X (`ctl.sh bench-all`). At 60 fps there are 16.7 ms for each frame.

## Store

![The DynB window: options on top, backgrounds to install, use or remove below](docs/media/store.webp)

Click **Open DynB…** in the tray. Install, Use and Remove are one click each, and every option sits at the top. A background that needs a newer DynB updates it first. The window is its own small program, so it costs nothing while closed.

## Install

### Arch Linux (package)

`dynb-git` is coming to the AUR. Until then, build the same package locally:

```sh
git clone https://github.com/Ftoy99/dynb && cd dynb/packaging/aur/dynb-git
makepkg -si            # builds and installs dynb-git
dynb &                 # start; add `exec-once = dynb` to your Hyprland config to autostart
```

It starts with Koi Pond; install more from the store. `dynb-ctl` controls it (`dynb-ctl install space`, `dynb-ctl fps 60`, `dynb-ctl bench`). Update by rebuilding (`makepkg -si` again), later with your AUR helper. Package files: [packaging/aur/dynb-git](packaging/aur/dynb-git).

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
hl.on("hyprland.start", function()
    hl.exec_cmd(os.getenv("HOME") .. "/dynb/engine/hyprland/run.sh")
end)
```

Prebuilt binaries are attached to each [release](https://github.com/Ftoy99/dynb/releases/latest) as `dynb-vX.Y.Z-linux-x86_64.tar.gz`. `tar -xzf dynb-vX.Y.Z-linux-x86_64.tar.gz -C ~` gives `~/dynb` with the same layout as the repo, ready to run (no Rust needed). It starts with Koi Pond; installing another from the store is instant. It updates itself like the source install, by downloading the next signed release instead of building it. (v1.0.0 cannot: download once by hand.)

### Windows (new)

DynB now runs on Windows 10 and 11 (64-bit). This is a first version and has had much less use than the Linux one. It was tested on Windows 11 only, not yet with a real graphics card or several screens.

1. Download `dynb-vX.Y.Z-windows-x86_64.zip` from the [latest release](https://github.com/Ftoy99/dynb/releases/latest). Releases up to v1.2.1 don't have it.
2. Unzip it to a folder you will keep.
3. Run `dynb.exe`. The wallpaper appears behind your desktop icons, with an icon in the tray.

The program isn't signed, so Windows may warn you before it runs: choose **More info**, then **Run anyway**. To have it start when you sign in, tick **Start with Windows** in the DynB window.

All backgrounds come in the zip. What this version can't do yet: install single backgrounds, update itself, or run the benchmark. When the window shows an update, close it, quit DynB from the tray, and unzip the new version to the same place as before, so that it replaces the old `dynb` folder. Settings are kept in `%APPDATA%\dynb\settings`.

### Installation prompt with AI assistant

Paste this into a coding agent running on the machine:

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

## Usage

Left-click the tray icon to pause or resume. Right-click for the menu: Open DynB…, Pause, Quit, and the update when there is one. Everything else is in the [DynB window](#store):

| Option | What it does |
|---|---|
| 30 / 60 / 120 fps | Frame rate limit; changing it restarts the wallpaper |
| Different scene on each monitor | On: every monitor its own version. Off: the same scene everywhere; monitors of the same size share one drawing, which saves CPU and memory |
| Pause / Restart | Freeze the scene, or start it again |
| Check automatically | Looks for a new release at most every 6 h |
| Install automatically | Off by default. On: a new release installs itself and the wallpaper restarts; while paused it waits |
| Run benchmark / Copy result | Measures the running wallpaper for 20 s; copies the result as a Markdown table |

The **Performance** tab shows the live cost of each part of the scene and the last benchmark. Koi Pond is the default background and cannot be removed.

Everything is scriptable through `engine/hyprland/ctl.sh`:

```sh
ctl.sh start | stop | restart | pause | resume
ctl.sh fps 30
ctl.sh monitors different | same
ctl.sh use <id> | install <id> | remove <id>
ctl.sh bench [secs] | bench-all | bench-copy
ctl.sh update
```

Settings live in `~/.config/dynb/settings`.

## Updates

DynB updates only from official releases, never from `main`. DynB (or `ctl.sh update`) asks the GitHub releases API for the latest non-prerelease version; if it is newer than yours, it verifies that the tag is signed with the DynB release key, checks it out, rebuilds and restarts. A prebuilt install downloads the new tarball instead, checks its signature and that it runs on your system, then replaces its files: no Rust needed. Anything with a bad signature is refused. Your installed backgrounds and settings are kept, and new backgrounds are never switched on for you.

Versions are `X.Y.Z`: fixes bump the last number, new features the middle one ([RELEASING.md](RELEASING.md)).

## Make your own background

- `ctl.sh new <id>` creates `backgrounds/<id>/` from a template (`manifest.json`, `preview.png`, `src/`, `assets/`). Look at it with `ctl.sh preview <id>`, render the store image with `ctl.sh thumb <id>`.
- Full guide: [backgrounds/README.md](backgrounds/README.md).

### Share it

Each background is a self-contained folder that the engine picks up at build time. Fork the repo, create yours with `ctl.sh new <id> "<Name>"` (`<id>`: lowercase letters, digits, `_`), then follow the checklist in [backgrounds/README.md](backgrounds/README.md#contributing) and open a pull request with the benchmark table (`ctl.sh bench-copy`) and a screenshot in the description. Original art only, no network access, no new crate dependencies without asking in an issue first.

## Performance and benchmark

```sh
ctl.sh bench 20      # the running wallpaper for 20 s (read-only)
ctl.sh bench-copy    # copy the result as a Markdown table
ctl.sh bench-all     # every background offscreen, about 2 s each; writes a report page (path printed last)
```

`bench-all` does not touch the running wallpaper; how to read it: [backgrounds/README.md](backgrounds/README.md#benchmarking). The DynB window has the same benchmark (Run benchmark, Copy result): CPU (% of one core), RAM, drawn fps and the cost of each scene part per frame. A history line goes to `~/.local/state/dynb/bench.log`.

To optimise, paste the copied table into an AI assistant together with the background's `src/`. Lowering the FPS cap is the quickest win.

## Requirements

- Linux: a Wayland desktop with `wlr-layer-shell`, see [Where it runs](#where-it-runs). Windows: see [Windows](#windows-new)
- A GPU with OpenGL ES 2/3 (EGL)
- Rust toolchain (stable `cargo`), to build from source (not needed for a prebuilt release)
- `git`, `curl`, `ssh-keygen` (openssh, verifies updates)
- `wl-clipboard` (benchmark copy), `libnotify` (`notify-send`)
- A system tray host (for example Waybar's tray module) for the tray icon

## Contributing and releasing

Contributions, issues and ideas are welcome: new backgrounds, engine speed-ups, bug reports, or just a wish for a scene. [Open an issue](https://github.com/Ftoy99/dynb/issues/new) or a pull request. CI builds every push and pull request to `main`. New backgrounds: [backgrounds/README.md](backgrounds/README.md). Cutting a version: [RELEASING.md](RELEASING.md). Notes for AI agents: [AGENTS.md](AGENTS.md).

<div align="center">

## ⭐ Star DynB

DynB is free and made in spare time and "spare tokens". A star is the easiest way to say thanks:<br>
it helps other Hyprland users find it, and it keeps new backgrounds coming.

[![Star DynB on GitHub](https://img.shields.io/badge/%E2%AD%90%20Star%20DynB-on%20GitHub-7b5cff?style=for-the-badge&logo=github&logoColor=white)](https://github.com/Ftoy99/dynb)

</div>

## License

MIT, see [LICENSE](LICENSE). Made by Ftoy99.

<sub>Keywords: live wallpaper, animated wallpaper, dynamic wallpaper, dynamic background, Hyprland wallpaper, Wayland wallpaper, wlr-layer-shell, Linux desktop, Rust, OpenGL, pixel city, night sky, aurora, Starlink, low CPU.</sub>
