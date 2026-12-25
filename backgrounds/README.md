# Backgrounds

One folder per background. The engine (`engine/build.rs`) compiles in every
folder that has `manifest.json` + `src/mod.rs`; unknown ids fall back to the
default (`koi_pond`).

```
backgrounds/<id>/
  manifest.json   {id, name, description, author, version, min_dynb, default}
  preview.png     640x360, under 150 KB (store card)
  src/mod.rs      pub fn world(cfg, w, h) -> World; one file per part
  assets/         images etc.: include_bytes!("../assets/x.png") from src/
```

`version` is the background's own version. `min_dynb` is the oldest DynB release that can run
it: an older one skips the background, and the store updates DynB first.

`index.json` is the store catalogue (`ctl.sh index` rebuilds it from the manifests).

## Quick start

You need DynB built from source on Linux (see the main [README](../README.md#linux-build-from-source));
`ctl.sh` is `engine/hyprland/ctl.sh`.

    engine/hyprland/ctl.sh new my_bg "My Background"   # copy engine/template, build
    engine/hyprland/ctl.sh preview my_bg [secs]       # render a PNG at 1920x1080
    engine/hyprland/ctl.sh use my_bg                  # run it as the wallpaper
    engine/hyprland/ctl.sh thumb my_bg                # write preview.png (640x360)
    engine/hyprland/ctl.sh bench my_bg                # offscreen: cost per part
    engine/hyprland/ctl.sh bench-copy                 # copy the result as a Markdown table

A folder you add yourself stays local (shown as "Local" in the store); nothing
goes to GitHub.

## Contributing

Pull requests with new backgrounds are welcome. `python3 engine/tools/test_repo.py`
checks the manifest, preview, version, index, determinism and crates, and says what to fix.
What it cannot check:

- Original work: no assets from other games, films, brands or people.
- Only `backgrounds/<id>/` and `backgrounds/index.json` changed.
- `ctl.sh bench <id>` under 1 ms/frame at 2560x1440 (aim 0.3), with the table in the PR.
- It looks right on a second monitor too, which gets its own variation: `dynb --screen 1 --shot ...`.

## API

`engine/template/src/mod.rs` is a small, complete background that follows the cheap pattern.
Everything it can use is in `engine/src/api`: `mod.rs` (`World`, `Part`, `Env`), `util.rs`
(random numbers, colours, shapes, `Cache`), `kit.rs` (`Atlas`, `BoxCache`, soft sprites) and
`gl.rs` (shaders; example: `backgrounds/opal`). Drawing is femtovg.

## Making it cheap

The cost is mostly the number of GL draws. Bake what stands still into a `Cache`, and what moves
into one `Atlas` drawn with one call per tint, as the template does. Less obvious, each measured:

- A full-screen gradient or glow: a `backdrop` shader, not a `Cache` (about 35 MB of video
  memory each at 1440p). Art that covers part of the screen: `BoxCache`.
- Things that rotate or flap: bake every pose into an `Atlas` cell (`morning_city/src/flocks.rs`).
- A path of several contours costs about 2 draws per contour: past a dozen shapes use an `Atlas`.
  Do not merge concave or overlapping paths into one fill, that is slower than separate fills.
- Thin or opaque strokes every frame: `Paint::with_stencil_strokes(false)`, 1 draw instead of 3.
- An `fbo` count above 0 per frame in `dynb --bench <id> --detail`: something is painted
  offscreen every frame. Bake it in `resize`.

## Benchmarking

    ctl.sh bench-baseline         # the latest results become the baseline
    ctl.sh bench-check my_bg      # after each change: exit code 1 if it is worse than the baseline
    ctl.sh bench-all              # every background, with history and an HTML report

Change one thing, `bench-check`, look at the shots, then keep it or revert. Each background is drawn
offscreen with a fixed seed, and a frame's cost is its best repeat, so other programs hardly matter.
GL draws and instructions are the steadiest numbers; `?` means a busy machine may explain the change.
A worst frame often is something baked on first use: bake it in `resize`.

Results stay on your PC (`~/.local/state/dynb/bench/`) and are only compared for the same CPU, GPU and size.
