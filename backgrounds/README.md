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

`version` is the background's own version: raise it with every change (the store then
fetches the new preview). `min_dynb` is the oldest DynB release that can run it: `ctl.sh new`
fills in the current one. An older DynB skips the background instead of failing to build, and
the store updates DynB first.

`index.json` is the store catalogue (`ctl.sh index` rebuilds it from the manifests).

## Quick start

    engine/hyprland/ctl.sh new my_bg "My Background"   # copy engine/template, build
    engine/hyprland/ctl.sh preview my_bg [secs]       # render a PNG at 1920x1080
    engine/hyprland/ctl.sh use my_bg                  # run it as the wallpaper
    engine/hyprland/ctl.sh thumb my_bg                # write preview.png (640x360)
    engine/hyprland/ctl.sh bench my_bg                # offscreen: cost per part
    engine/hyprland/ctl.sh bench-copy                 # copy the result as a Markdown table

A folder you add yourself stays local (shown as "Local" in the store); nothing
goes to GitHub.

## Contributing

Pull requests with new backgrounds are welcome. Checklist:

- [ ] Only `backgrounds/<id>/` and `backgrounds/index.json` changed.
- [ ] `manifest.json` filled in (`name`, `description`, `author`, `version` `0.1.0` or higher, `min_dynb`, `default: false`).
- [ ] `preview.png` from `ctl.sh thumb <id>`, 640x360, under 150 KB.
- [ ] `ctl.sh bench <id>` under ~1.5 ms/frame at 2560x1440; table in the PR description.
- [ ] Builds with no warnings (`cargo build --release` in `engine/`).
- [ ] Original work: no assets from other games, films, brands or people; no network calls.
- [ ] Deterministic: use `Rng` with a fixed seed, so screenshots and benchmarks repeat (each
      further monitor gets its own variation; look at it with `dynb --screen 1 --shot ...`).

## API (`crate::api`)

- `Part`: `resize(&mut self, env)` (also once at start), `step(&mut self, env, dt)`,
  `draw(&mut self, c: &mut Cv, env)`. Draw order = list order in `world()`.
- `Part::backdrop(&mut self, gl, env) -> bool` (optional, first part only): cover the
  screen with your own GLES 3 shader instead of the frame clear. Cheapest way for
  full-screen effects: the CPU sends a few uniforms, nothing else. Helpers in
  `api::gl` (`program`, `Target`); example: `backgrounds/opal`.
- `World::new(cfg, w, h, parts)`, parts = `Vec<(&'static str, Box<dyn Part>)>` (`Parts`).
  Names show in the benchmark and work with `--off name`.
- `Env`: `w`, `h` (pixels), `s` = h / 1440 (design at 1440p, multiply sizes by `s`),
  `t` (scene seconds), `wind` (0.16..0.45), `gust` (gust started this tick),
  `hour` (scene time of day, 0..24: starts at 9, a day lasts 240 s; `--hour 23` holds it),
  `year` (0..1 from the start of spring, 960 s; both optional, they only tick),
  `roofs` (free anchor list a part can publish for later parts).
- `util`: `Rng` (seeded, deterministic), `clamp`, `lerp`, `ease`, colours `hexa`,
  `rgba`, `hsla`; shapes `fill_rect`, `fill_circle`, `line`;
  `Cache` (paint once, blit each frame), `bake_radial` + `blit_baked` (soft sprite),
  `Xf` (affine transform for building paths by hand).
- `kit` (speed kit, docs in `engine/src/api/kit.rs`): `BoxCache` (Cache for a
  bounding box only), `Atlas` + `Spr` (sprite sheet: bake shapes once, draw any
  number of them as quads in ONE call with `Atlas::draw`), `alloc_levels` +
  `Spr::level` + `level()` (same shape at N alpha levels = per-item fade without
  extra draws), `paint_puff` (soft round sprite for glows, smoke, steam).
- Drawing is femtovg (`Path`, `Paint`, `c.fill_path`).

## Making it cheap

Target: the whole background under 0.3 ms/frame of CPU at 2560x1440 (a wallpaper
should cost next to nothing). `engine/template` already follows the pattern:
a static `Cache` layer + one batched sprite layer.

- Bake everything static: `Cache` (full screen) or `kit::BoxCache` (its box).
  Painted once after a resize, then one blit per frame.
- Batch moving things: bake each shape once into a `kit::Atlas`, then push one
  quad per item and call `Atlas::draw` once per tint. 100 sprites = 1 draw.
- Fades and blinks: bake alpha levels (`alloc_levels`, pick with `level()`),
  do not build a new paint per item.
- No per-frame paths with many points, no per-frame gradients (`radial_gradient`): bake
  them (`paint_puff`, `bake_radial`).
- Trust the numbers, not the guess: see Benchmarking. A part over ~0.05 ms is worth
  a look; compare before/after shots. `DYNB_PROF=2 dynb --preset <id> --shot x.png 40
  2560x1440` prints every GL counter per part.

## Benchmarking

    ctl.sh bench-all [--quick|--thorough] [ID...]   # measure, compare with last time, write report.html
    ctl.sh bench-baseline                           # the latest results become the baseline
    ctl.sh bench-check [--threshold PCT] [ID...]    # measure; exit code 1 if worse than the baseline
    ctl.sh bench-report                             # latest results again
    ctl.sh bench-copy all                           # the same as Markdown, to the clipboard

The loop: `bench-baseline`, change one thing, `bench-check <id>`, look at the shots, then
keep it or revert. Run `bench-check` before a commit.

Each background is drawn offscreen with a fixed seed: 300 frames after 30 s of scene time,
several times over. A frame's cost is its best repeat, so other programs drop out and spikes
of the scene stay. `@engine` is an empty scene: the cost of the engine alone.

- CPU ms: step + draw + flush, mean per frame. Aim for 0.3, the limit is 1. Worst frames
  name the part behind a spike (often something baked on first use: bake it in `resize`).
- GPU ms: time on the graphics card at full clock ("-" if the driver has no timer). The worst
  GPU frame is the least certain number, as other windows draw at the same time.
- Instructions, GL draws, upload and VRAM hardly move between runs, whatever the load.
- `~` change within noise; `?` (`load?`) up to 15 % slower at the same instruction count: a
  busy machine, or worse cache and memory use. A change must beat both 5 % and the measured
  noise. `bench-check` measures slower ones again; a `?` that stays is listed but does not fail.
- Parts are timed in a separate run that flushes after each one, then scaled to the whole frame.

Numbers depend on the machine, so history and baseline stay on yours, in
`~/.local/state/dynb/bench/` (no names or paths in them), and are only compared for the same
CPU, GPU and size. None are in the repo.

## Perf rules

- Every fill/stroke costs; per-shape fills add up fast. Count fills per frame.
- Static things: paint into a `Cache` (one blit per frame). Invalidate on resize only.
- Moving soft things (glows, smoke, lights): bake once (`bake_radial` or your own
  offscreen image, made with `bake_image` so it takes no extra memory), then `blit_baked` each frame. Gradients per frame are slow.
- Many small shapes with the same paint: one `Path`, one fill. A path of
  several contours is still stencil-filled at about 2 GL draws per contour: past a dozen
  shapes, use an `Atlas` instead.
- Do not merge concave or overlapping paths into one fill: the stencil pass gets
  slower than separate fills.
- Keep `step` cheap (no allocation per frame); `draw` should not change state.
- Check with `ctl.sh bench-check <id>` after a change (baseline first, see Benchmarking).

## Speeding up a background

1. Measure: `ctl.sh bench-baseline`, then read "What takes the CPU time" and the GL draws per
   part. Draws drive both the part's own time and the flush: cut draws first.
2. Pick the part with the most draws or CPU ms. Many more draws than items (e.g. 73 draws for
   12 birds) means per-shape fills or stencil fills: batch them.
3. Things that rotate, flap or animate through a small range: quantize the pose and bake
   every pose into an `Atlas` cell (e.g. 13 wing positions x 11 angles), then one quad per
   item and one `Atlas::draw`. Bake at the largest size and only scale down. `morning_city`
   `flocks.rs` and `petals.rs` show it.
4. An `fbo` count above 0 per frame in the detail run (`dynb --bench <id> --detail`) means
   something is painted offscreen every frame: bake it on resize instead.
5. Other cheap wins, each measured on `morning_city`:
   - Thin or opaque strokes redrawn every frame: `Paint::with_stencil_strokes(false)`
     (1 GL draw per subpath, not 3). Mesh lines: 110 draws to 40.
   - A full-screen gradient or glow: a `backdrop` shader in the first part, not a `Cache`.
     Each full-screen `Cache` costs about 35 MB of video memory at 1440p.
   - Cached art that covers only part of the screen: `BoxCache` over its box, not `Cache`.
   - Many small baked images: one `Atlas` (or `draw_glyph_commands` with one `Quad` each),
     never one `fill_rect` with an image paint per item.
   - Offscreen targets needed only some of the time (e.g. ice in winter): create them when
     needed and delete them after.
6. `ctl.sh bench-check <id>`, compare shots side by side (zoomed) for the look, then keep or
   revert. Bump the background's `version` in `manifest.json`.
