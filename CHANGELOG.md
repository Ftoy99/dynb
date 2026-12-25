# Changelog

All notable changes to dynb are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/) (`X.Y.Z`).

## [Unreleased]

### Added
- `engine/hyprland/install.sh` checks what is missing, installs the latest release from source and verifies that it runs. AI agents use it through `AGENTS.md`; it never uses sudo or changes your Hyprland config.

### Fixed
- Adding or removing a background, on a source install, deleted your own files that git ignores (such as pictures you keep in a background's folder) in every folder that is not checked out. They stay now.
- After an update the DynB window stayed the old one and still showed the old version. It now opens again as the new one.

## [1.4.0] - 2026-12-25

### Added
- A log of what DynB does (`dynb.log`, kept across restarts) for bug reports: the Open log button in the DynB window, or `ctl.sh log` on Linux.
- GNOME, Cinnamon and XFCE, as a first version: without `wlr-layer-shell` the wallpaper is an X11 desktop window (on GNOME through XWayland). It covers XFCE's and Cinnamon's desktop icons; on GNOME the Overview keeps its own background, and only maximized X11 apps pause it.

### Changed
- A source install at a release now downloads the release's signed programs instead of compiling them, so updates take seconds, and adding or removing a background needs no build. The update to 1.4.0 itself still compiles once, because the older version does it. It still compiles for your own changes, on `main`, and where the download does not run; compiling is now several times faster, for a slightly bigger program.
- Changing the frame rate no longer restarts the wallpaper: the scene goes on where it is, and stays paused if it was.
- For background authors: `step` and `draw` of a `Part` are optional now.
- Koi Pond, the default background, starts about a quarter sooner (0.4 to 0.3 s on a busy test PC): its textures are now made while the pond fills with lilies. Same picture.
- Sky Isles starts about a quarter sooner (0.22 to 0.16 s on the same PC): its day and night pictures are unpacked side by side. Same picture.
- Koi Pond uses about 8% less graphics card time (0.49 to 0.45 ms per frame at 2560x1440 on an RX 6650 XT): leaves and flowers no longer work out colours for the empty part of their squares.
- Red Eclipse uses about 12% less graphics card time (0.49 to 0.43 ms per frame at 2560x1440): the hill lines are only worked out near the hills, and the sky is not painted below the shore, where nothing reads it.
- Tide of Battle uses about 11% less graphics card time (0.44 to 0.39 ms per frame at 2560x1440): the sea and sky are no longer drawn behind the hills and the temple.
- Morning City uses about 20 MB less video memory at 60 fps (233 to 216 MB at 2560x1440 on an RX 6650 XT): the sprite sheets of walking people now fit their drawings.

### Fixed
- The ready-made Linux build did not start on Ubuntu 24.04, Debian 13 and other systems with glibc older than 2.43. It now needs 2.39. Building from source was not affected.
- Morning City could show broken lines on people, bicycles and other drawings (gaps in a bicycle frame or wheel, a missing coat edge), depending on what was in the graphics memory: the paint buffers are now cleared before use.
- A check for updates while offline no longer hides a known update or waits 6 hours; it tries again after about 15 minutes.
- A source install whose build failed during an update now still offers that update and builds it, instead of saying it is up to date. Automatic updates leave a failed build alone for a week; the update button and `ctl.sh` try again at once.
- A release is only skipped by automatic updates when the release itself is wrong, not when this computer could not check or run it.
- `ctl.sh stop` no longer closes an editor that has `run.sh` open, and works in folders with characters like `+` or `(` in their name.
- Automatic updates no longer download and announce a refused release again every 6 hours.
- The tray and the DynB window no longer leave finished processes behind.

## [1.3.0] - 2026-12-24

### Added
- Windows 10 and 11, as a first version: a zip with every background, a tray icon, the DynB window and "Start with Windows". It can't install single backgrounds, update itself or run the benchmark yet, and it isn't signed, so Windows may warn before running it. Tested on Windows 11 only, not yet with a real graphics card or several screens.
- Red Eclipse background: a sun in eclipse behind dark hills, under a painted crimson sky whose brush strokes drift and mirror in a lake.
- Black Hole background: it pulls a broken planet with a glowing core into its bent, flowing disk; now and then a piece falls in and a jet shoots out.
- Tide of Battle background: a painted war fleet with burnt, waving banners rows toward a glowing temple; upright screens get their own layout.

### Changed
- Space: 28% less video memory once running (2560x1440: 187 to 136 MB), with the same look.

### Fixed
- The store catalogue listed old versions of Koi Pond, Morning City, Sky Isles and Space.

## [1.2.1] - 2026-12-21

### Fixed
- Using dynb as the lock screen background (swaylock-plugin) killed the desktop wallpaper when the screen locked, so it was gone after unlocking.

## [1.2.0] - 2026-12-21

### Changed
- Switching background, installing one and updating DynB no longer blank the screen: the new wallpaper takes over once it is drawn, and if it fails to start the old one keeps running.
- Morning City: 14% less CPU, 20% less GPU and 12% less video memory per frame, with the same look (2560x1440).
- Space: about half the CPU per frame and 69% fewer GL draws.
- Koi Pond: 12 MB less video memory outside winter.

## [1.1.1] - 2026-12-19

### Added
- Sky Isles background: cartoon islands floating over the clouds, with waterfalls, a village, a steampunk mountain, sparkling blue trees, koi, balloons, biplanes and a whale, by day and night. Get it from the store.

### Changed
- Morning City needs about 10% fewer CPU instructions per frame, with the same look.

### Fixed
- Morning City held video memory it no longer needed: about 40% less now (2560x1440: 474 to 268 MB).
- Install guide: the Lua autostart line used a call Hyprland does not have, which stopped the whole config from loading.

## [1.1.0] - 2026-12-19

### Added
- Koi Pond, the new default background: a koi school, lily pads, frogs and a reef at night, with the starry sky mirrored in the water, paper lanterns, and a pond that freezes over in winter.
- Engine: scene clock for day and night and seasons (`Env::hour`, `Env::year`); `--hour H` holds the time of day.
- Opal background: pastel liquid marble with drifting specks, drawn by a GPU shader. The lightest one.
- Engine: backgrounds can draw with their own GLES 3 shaders (`Part::backdrop`, `api::gl`).
- Benchmark suite: `ctl.sh bench-all` measures every background offscreen (CPU and GPU time per part, worst frames, memory, start time), keeps a local history and writes an HTML report. `bench-baseline` and `bench-check` find regressions; `bench-report` and `bench-copy all` show the last results.
- Every monitor shows its own variation of the background instead of the same picture. "Different scene on each monitor" (`ctl.sh monitors different|same`) turns this off, which also saves CPU and memory.
- Backgrounds say which DynB version they need (`min_dynb` in `manifest.json`). The store shows it, and an older DynB skips such a background instead of failing to build.
- Prebuilt installs (release tarball) update themselves: signed download, no Rust needed. From v1.0.0, download once by hand.
- Updates can install themselves ("Install automatically"), off by default.
- One window for everything: backgrounds, all options (fps, monitors, pause, restart, updates) and the benchmark, with a Performance tab.

### Fixed
- Animations no longer speed up, stutter or freeze after running for days.
- Turning off or unplugging the last monitor no longer ends DynB; the wallpaper comes back with the monitor.
- Store: a failed install or update shows the reason.
- Store: the page fits small and tiled windows; backgrounds no longer run off the right edge.
- Rare crash after hours of running: the random generator could return exactly 1.0 and pick an item one past the end of a list.

### Changed
- DynB comes with Koi Pond only, prebuilt downloads too; the other backgrounds are installed from the store. Source installs keep the ones they have. A prebuilt install keeps the one in use; installing the others again is instant.
- The tray menu is only Open DynB, Pause, Quit, and an update when there is one. Everything else moved to the window.
- The copied benchmark is a plain Markdown table.
- Installing a background that is newer than your DynB updates DynB first.
- Space: the satellite train is drawn in 3 draws instead of 175.
- The store downloads with `curl`, so it has fewer dependencies and builds faster.
- Koi Pond replaces Morning City as the default. Existing setups keep the background they use; Morning City stays available and can now be removed.
- `ctl.sh bench ID` uses the new suite: GPU time and worst frame added, and one-time painting at the start no longer counts, so its numbers are lower than before.

### Removed
- `ctl.sh status`, `toggle` and `menu` (old Waybar module; use the tray icon, `pause` and `resume`) and `migrate`.

### Security
- Updates are installed only if the release tag is signed with the DynB release key. Needs `ssh-keygen` (openssh). `ctl.sh verify TAG` checks a tag by hand.
- Store: the version text of a background can no longer put the cached preview outside the cache folder.
- CI and release workflows pin third-party actions to commit hashes.

## [1.0.0] - 2026-12-19

First release.

### Added
- Native Rust wallpaper engine for Hyprland and other wlroots compositors: one Wayland layer-shell surface per monitor, GLES rendering, a single process.
- Morning City, the default background: an early-morning violet, blue and pink alien-world city with commuters, a train, skyways, drones, bird flocks, steam, lamps and petals.
- Satellite mesh crossing the sky, and periodic rocket launches.
- Space background in the store: a slowly turning night sky over mountains and a lake, with zodiac constellations, galaxies, a black hole, a Starlink mesh, a space station, meteor showers, aurora with lake reflections and an observatory. The lightest background (~0.7 ms/frame).
- Engine batching kit for backgrounds (baked sprites, batched fills); zero CPU while paused or covered by a fullscreen window.
- Low CPU: FPS cap (30 to 120), and a pause that keeps the tray alive.
- Tray icon: pause/resume, FPS, background, live usage, benchmark, store, restart, update check.
- Store window (`dynb-store`, separate process): browse, install, use and remove backgrounds from the catalogue.
- Per-part usage: live frame cost of each scene part, in the tray and the store.
- Benchmark: `ctl.sh bench [secs]` measures CPU, RAM and fps; `ctl.sh bench-copy` copies the result as a Markdown table.
- Background tooling: `ctl.sh new <id>` scaffolds a background, `ctl.sh preview` and `ctl.sh thumb <id>` render it.
- Release-only updates: the app updates from the latest official GitHub release, never from `main`. `ctl.sh migrate` moves an older checkout to the new layout.
- Release workflow building a `linux-x86_64` tarball for every `vX.Y.Z` tag.

[Unreleased]: https://github.com/Ftoy99/dynb/compare/v1.4.0...HEAD
[1.4.0]: https://github.com/Ftoy99/dynb/compare/v1.3.0...v1.4.0
[1.3.0]: https://github.com/Ftoy99/dynb/compare/v1.2.1...v1.3.0
[1.2.1]: https://github.com/Ftoy99/dynb/compare/v1.2.0...v1.2.1
[1.2.0]: https://github.com/Ftoy99/dynb/compare/v1.1.1...v1.2.0
[1.1.1]: https://github.com/Ftoy99/dynb/compare/v1.1.0...v1.1.1
[1.1.0]: https://github.com/Ftoy99/dynb/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/Ftoy99/dynb/releases/tag/v1.0.0
