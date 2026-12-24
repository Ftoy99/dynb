<div align="center">

# DynB

**Your desktop, alive.** Animated wallpapers for Linux (Wayland) and Windows that barely touch your CPU.

Koi gliding under lily pads. A city waking up at sunrise. A night sky that really turns. A war fleet in moving brush strokes. Pick one, or build your own.

[![Latest release](https://img.shields.io/github/v/release/Ftoy99/dynb?sort=semver&label=release)](https://github.com/Ftoy99/dynb/releases/latest)
[![License: MIT](https://img.shields.io/github/license/Ftoy99/dynb)](LICENSE)
[![Platform: Linux (Wayland) and Windows](https://img.shields.io/badge/platform-Linux%20%28Wayland%29%20%7C%20Windows-7b5cff)](#where-it-runs)

![Koi Pond, the default background, animated](docs/media/koi_pond.webp)

[Backgrounds](#backgrounds) ·
[Where it runs](#where-it-runs) ·
[Install](#install) ·
[Download](https://github.com/Ftoy99/dynb/releases/latest) ·
[Changelog](CHANGELOG.md)

</div>

Every scene is drawn live, not played from a video, so something new is always happening. Every monitor gets its own version of it. Koi Pond on two 1440p monitors, at 120 and 60 fps, takes about 4% of one CPU core and 86 MB of memory.[^1]

[^1]: Ryzen 7 5800X and Radeon RX 6650 XT, measured with `ctl.sh bench`.

## Backgrounds

DynB comes with Koi Pond. On Linux the others are one click away in the [store](#store). The Windows zip has them all.

| | Background | CPU per frame |
|---|---|---|
| <img src="docs/media/koi_pond.webp" width="320" alt="Koi Pond"> | **Koi Pond** (default)<br>A pond at night, seen from above. Koi swim in a school, rise to feed and leap; frogs, lily pads and paper lanterns drift by. Stars mirror in the water, and winter freezes it over. | 0.08 ms |
| <img src="docs/media/morning_city.gif" width="320" alt="Morning City"> | **Morning City**<br>Sunrise over a waterfront city: commuters, cyclists, a train, drones, birds, cherry petals, satellites overhead and now and then a rocket launch. | 0.26 ms |
| <img src="docs/media/sky_isles.webp" width="320" alt="Sky Isles"> | **Sky Isles**<br>Cartoon islands floating over the clouds: waterfalls, a village, a steampunk mountain, a windmill and sparkling blue trees. Koi, balloons, biplanes and a whale pass by. Day and night. | 0.11 ms |
| <img src="docs/media/space.webp" width="320" alt="Space"> | **Space**<br>Night over mountains and a lake: a slowly turning sky, constellations, galaxies, a black hole, meteor showers, aurora and an observatory with a laser guide star. | 0.07 ms |
| <img src="docs/media/opal.webp" width="320" alt="Opal"> | **Opal**<br>Pastel liquid marble: teal, mint, peach, pink and violet folds that flow into each other under twinkling specks. | 0.01 ms |
| <img src="docs/media/red_eclipse.webp" width="320" alt="Red Eclipse"> | **Red Eclipse**<br>A sun in eclipse sets behind dark hills under a painted crimson sky: every brush stroke drifts, and a still lake mirrors it all. Now and then the strokes gather into something vast. | 0.04 ms |
| <img src="docs/media/black_hole.webp" width="320" alt="Black Hole"> | **Black Hole**<br>A black hole tears a broken planet apart: its glowing core, fire and rocks stream into a bent, flowing disk. Every few minutes a piece falls in and a jet shoots out. | 0.01 ms |
| <img src="docs/media/tide_of_battle.webp" width="320" alt="Tide of Battle"> | **Tide of Battle**<br>An oil painting that moves: ships full of soldiers row under great burnt banners toward a glowing temple by the sea. The cloth waves and wreckage floats by. | 0.03 ms |

CPU time per frame at 2560x1440 on a Ryzen 7 5800X. At 60 fps there are 16.7 ms for each frame.

## Where it runs

<div align="center">

[![Tests on every system](https://img.shields.io/github/actions/workflow/status/Ftoy99/dynb/ci.yml?branch=main&style=for-the-badge&label=tests%20on%20every%20system)](https://github.com/Ftoy99/dynb/actions/workflows/ci.yml?query=branch%3Amain)

<table>
<tr><th colspan="2" align="left">🟢 Works, tested automatically</th></tr>
<tr><td><img alt="Hyprland" src="https://img.shields.io/badge/Hyprland-1f1b2e?style=for-the-badge&amp;logo=hyprland&amp;logoColor=white"></td><td><img alt="Arch Linux" src="https://img.shields.io/badge/Arch_Linux-1793D1?style=for-the-badge&amp;logo=archlinux&amp;logoColor=white"> used every day</td></tr>
<tr><td><img alt="KDE Plasma" src="https://img.shields.io/badge/KDE_Plasma-1f1b2e?style=for-the-badge&amp;logo=kdeplasma&amp;logoColor=white"> on Wayland</td><td><img alt="Fedora" src="https://img.shields.io/badge/Fedora-51A2DA?style=for-the-badge&amp;logo=fedora&amp;logoColor=white"> <img alt="Ubuntu newest" src="https://img.shields.io/badge/Ubuntu_newest-E95420?style=for-the-badge&amp;logo=ubuntu&amp;logoColor=white"> <img alt="openSUSE" src="https://img.shields.io/badge/openSUSE-73BA25?style=for-the-badge&amp;logo=opensuse&amp;logoColor=white"></td></tr>
<tr><td><img alt="Sway" src="https://img.shields.io/badge/Sway-1f1b2e?style=for-the-badge&amp;logo=sway&amp;logoColor=white"></td><td><img alt="Ubuntu 24.04" src="https://img.shields.io/badge/Ubuntu_24.04-E95420?style=for-the-badge&amp;logo=ubuntu&amp;logoColor=white"> <img alt="Debian 13" src="https://img.shields.io/badge/Debian_13-A81D33?style=for-the-badge&amp;logo=debian&amp;logoColor=white"> <img alt="Arch Linux" src="https://img.shields.io/badge/Arch_Linux-1793D1?style=for-the-badge&amp;logo=archlinux&amp;logoColor=white"></td></tr>
<tr><td><img alt="labwc" src="https://img.shields.io/badge/labwc-1f1b2e?style=for-the-badge&amp;logo=wayland&amp;logoColor=white"> <img alt="Wayfire" src="https://img.shields.io/badge/Wayfire-1f1b2e?style=for-the-badge&amp;logo=wayland&amp;logoColor=white"> <img alt="river" src="https://img.shields.io/badge/river-1f1b2e?style=for-the-badge&amp;logo=wayland&amp;logoColor=white"></td><td><img alt="Arch Linux" src="https://img.shields.io/badge/Arch_Linux-1793D1?style=for-the-badge&amp;logo=archlinux&amp;logoColor=white"></td></tr>
<tr><td><img alt="niri" src="https://img.shields.io/badge/niri-1f1b2e?style=for-the-badge&amp;logo=niri&amp;logoColor=white"></td><td><img alt="Arch Linux" src="https://img.shields.io/badge/Arch_Linux-1793D1?style=for-the-badge&amp;logo=archlinux&amp;logoColor=white"></td></tr>
<tr><td><img alt="GNOME" src="https://img.shields.io/badge/GNOME-1f1b2e?style=for-the-badge&amp;logo=gnome&amp;logoColor=white"></td><td><img alt="Fedora" src="https://img.shields.io/badge/Fedora-51A2DA?style=for-the-badge&amp;logo=fedora&amp;logoColor=white"> the Overview shows GNOME's own background; pauses only behind X11 windows</td></tr>
<tr><td><img alt="XFCE" src="https://img.shields.io/badge/XFCE-1f1b2e?style=for-the-badge&amp;logo=xfce&amp;logoColor=white"></td><td><img alt="Ubuntu 24.04" src="https://img.shields.io/badge/Ubuntu_24.04-E95420?style=for-the-badge&amp;logo=ubuntu&amp;logoColor=white"> covers the desktop icons</td></tr>
<tr><td><img alt="Cinnamon" src="https://img.shields.io/badge/Cinnamon-1f1b2e?style=for-the-badge&amp;logo=cinnamon&amp;logoColor=white"></td><td><img alt="Debian 13" src="https://img.shields.io/badge/Debian_13-A81D33?style=for-the-badge&amp;logo=debian&amp;logoColor=white"> on X11, covers the desktop icons</td></tr>
<tr><th colspan="2" align="left">🟡 New or not tested yet</th></tr>
<tr><td><img alt="Windows" src="https://img.shields.io/badge/Windows-1f1b2e?style=for-the-badge"></td><td><img alt="Windows 11" src="https://img.shields.io/badge/Windows_11-0078D4?style=for-the-badge"> works, every change is tested on Windows Server 2025, which has the same core. Not yet tried with a real graphics card<br><img alt="Windows 10" src="https://img.shields.io/badge/Windows_10-0078D4?style=for-the-badge"> should work. Not tested itself, only on Windows Server 2022, which is close to it</td></tr>
<tr><td><img alt="COSMIC" src="https://img.shields.io/badge/COSMIC-1f1b2e?style=for-the-badge&amp;logo=popos&amp;logoColor=white"></td><td>Works on its own, but COSMIC's wallpaper program covers DynB if it starts after it; picking a background in DynB again brings it back</td></tr>
</table>

</div>

> [!NOTE]
> GNOME, XFCE and Cinnamon come with the next release, 1.3.0 does not run there yet.
>
> The 1.3.0 Linux download does not start on Ubuntu 24.04, Debian 13 and other systems with glibc older than 2.43. The next release fixes this; until then, [build it from source](#linux-build-from-source) there.

<details>
<summary>How it is tested</summary>

DynB is started on each system, and every background and the store have to show on the screen. On Sway, screens are also plugged in, turned, resized and unplugged while it runs. This runs on every change (Hyprland and niri: before a release, on a PC with a graphics card). The next releases are only published after their own Linux programs pass on every one of these systems.

Try it yourself with Docker and Python: `engine/tools/test_systems.py`. To add a system, add an entry to [`systems.json`](engine/tools/systems.json).

</details>

## Install

### Linux: download

You need a desktop listed under [Where it runs](#where-it-runs), a graphics card with OpenGL ES 3, and `curl`, `python3` and `ssh-keygen` (from openssh, checks updates). `wl-clipboard` and `libnotify` are used for copying benchmarks and for notifications. The tray icon needs a system tray, for example Waybar's tray module.

Get `dynb-vX.Y.Z-linux-x86_64.tar.gz` from the [latest release](https://github.com/Ftoy99/dynb/releases/latest), then:

```sh
tar -xzf dynb-vX.Y.Z-linux-x86_64.tar.gz -C ~
~/dynb/engine/hyprland/ctl.sh start
```

To start it when you log in, have your desktop run `~/dynb/engine/hyprland/run.sh`. In Hyprland's `hyprland.conf`:

```ini
exec-once = ~/dynb/engine/hyprland/run.sh
```

<details>
<summary>Hyprland with a Lua config</summary>

```lua
hl.on("hyprland.start", function()
    hl.exec_cmd(os.getenv("HOME") .. "/dynb/engine/hyprland/run.sh")
end)
```

</details>

On GNOME, Cinnamon or XFCE, save this as `~/.config/autostart/dynb.desktop`:

```ini
[Desktop Entry]
Type=Application
Name=DynB
Exec=sh -c "exec ~/dynb/engine/hyprland/run.sh"
```

### Linux: Arch package

`dynb-git` is not on the AUR yet. Until then, build the same [package](packaging/aur/dynb-git) yourself:

```sh
git clone https://github.com/Ftoy99/dynb && cd dynb/packaging/aur/dynb-git
makepkg -si            # builds and installs dynb-git
dynb &                 # start; `exec-once = dynb` in your Hyprland config starts it at login
```

`dynb-ctl` controls it (`dynb-ctl install space`, `dynb-ctl fps 60`). To update, run `makepkg -si` again.

### Linux: build from source

You also need `git`. At a release, DynB takes the release's signed programs instead of compiling them. It compiles when you changed something, when you follow `main`, or when the ready programs don't run on your system (or you set `COMPILE=always` in `~/.config/dynb/settings`). Only then you need a stable Rust toolchain (`cargo`, 1.95 or newer) and the build libraries listed in [AGENTS.md](AGENTS.md).

```sh
# 1. Clone the latest release (not main)
tag=$(curl -fsSL https://api.github.com/repos/Ftoy99/dynb/releases/latest | grep -m1 '"tag_name"' | cut -d'"' -f4)
git clone --filter=blob:none --no-checkout https://github.com/Ftoy99/dynb.git ~/dynb
cd ~/dynb
git sparse-checkout set engine backgrounds/koi_pond
git checkout "$tag"

# 2. Get the programs: downloaded, or compiled here (as your user, no sudo)
engine/hyprland/ctl.sh build

# 3. Start it
~/dynb/engine/hyprland/ctl.sh start
```

Then start it at login as shown under [Linux: download](#linux-download).

### Windows (new)

Windows 10 and 11, 64-bit. This is a first version and has had much less use than the Linux one. It was tested on Windows 11 only, not yet with a real graphics card or several screens.

1. Download `dynb-vX.Y.Z-windows-x86_64.zip` from the [latest release](https://github.com/Ftoy99/dynb/releases/latest).
2. Unzip it to a folder you will keep.
3. Run `dynb.exe`. The wallpaper appears behind your desktop icons, with an icon in the tray.

The program isn't signed, so Windows may warn you before it runs: choose **More info**, then **Run anyway**. To have it start when you sign in, tick **Start with Windows** in the DynB window.

What this version can't do yet: install single backgrounds, update itself, or run the benchmark. When the window shows an update, close it, quit DynB from the tray, and unzip the new version to the same place as before, so that it replaces the old `dynb` folder. Settings are kept in `%APPDATA%\dynb\settings`.

<details>
<summary>Or let an AI coding assistant install it (Linux, Hyprland)</summary>

Paste this into a coding agent running on your machine:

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

</details>

## Store

![The DynB window: options on top, backgrounds to install, use or remove below](docs/media/store.webp)

Right-click the tray icon and choose **Open DynB…**. Browse the backgrounds with their previews and install, use or remove them with a click (on Windows they are all there already). A background that needs a newer DynB updates it first. The window is its own small program, so it costs nothing while closed.

## Using it

Left-click the tray icon to pause or resume. Right-click for the menu: Open DynB…, Pause, Quit, and the update when there is one. Every option is in the DynB window:

| Option | What it does |
|---|---|
| 30 / 60 / 120 fps | Frame rate limit; changing it restarts the wallpaper |
| Different scene on each monitor | On: every monitor its own version. Off: the same scene everywhere; monitors of the same size share one drawing, which saves CPU and memory |
| Pause / Restart | Freeze the scene, or start it again |
| Check automatically | Looks for a new release at most every 6 h |
| Install automatically | Linux only, off by default. On: a new release installs itself and the wallpaper restarts; while paused it waits |
| Run benchmark / Copy result | Linux only. Measures the running wallpaper for 20 s; copies the result as a table |

The **Performance** tab shows what each part of the scene costs, live.

<details>
<summary>Command line (Linux)</summary>

`engine/hyprland/ctl.sh` (`dynb-ctl` with the Arch package) does the same from a terminal:

```sh
ctl.sh start | stop | restart | pause | resume
ctl.sh fps 30
ctl.sh monitors different | same
ctl.sh use <id> | install <id> | remove <id>
ctl.sh bench [secs] | bench-all | bench-copy
ctl.sh update
ctl.sh log          # the last 100 lines of the log
```

Settings live in `~/.config/dynb/settings`. More about measuring: [Benchmarking](backgrounds/README.md#benchmarking).

</details>

## Updates

DynB updates only from official releases. The Linux download and source installs can do it themselves (the button in the window, or `ctl.sh update`): the release must be signed with the DynB release key, or it is refused. A download gets the new files. A source install gets the release's programs the same way and needs Rust only when it has to compile. Your backgrounds and settings are kept. The Arch package updates with `makepkg -si`, and Windows by unzipping the new version. (v1.0.0 cannot update itself: download once by hand.)

## Make your own background

With DynB built from source, one command creates a new background to start from (`ctl.sh` is `engine/hyprland/ctl.sh`):

```sh
ctl.sh new <id> "<Name>"    # <id>: lowercase letters, digits, _
ctl.sh preview <id>         # render a picture of it
```

The guide, and how to get yours into the store with a pull request, is in [backgrounds/README.md](backgrounds/README.md). Original art only.

## Contributing

New backgrounds, speed-ups, bug reports or just a wish for a scene are all welcome: [open an issue](https://github.com/Ftoy99/dynb/issues/new/choose) or a pull request. When reporting a problem, attach the log (the Open log button in the DynB window). For releases see [RELEASING.md](RELEASING.md), for AI agents [AGENTS.md](AGENTS.md).

<div align="center">

## ⭐ Star DynB

DynB is free and made in spare time and "spare tokens". A star is the easiest way to say thanks:<br>
it helps other people find it, and it keeps new backgrounds coming.

[![Star DynB on GitHub](https://img.shields.io/badge/%E2%AD%90%20Star%20DynB-on%20GitHub-7b5cff?style=for-the-badge&logo=github&logoColor=white)](https://github.com/Ftoy99/dynb)

</div>

## License

MIT, see [LICENSE](LICENSE). Made by Ftoy99.
