# Backgrounds

One folder per background. The engine (`engine/build.rs`) compiles in every
folder that has `manifest.json` + `src/mod.rs`; unknown ids fall back to the
default (`morning_city`).

```
backgrounds/<id>/
  manifest.json   {id, name, description, author, version, default}
  preview.png     640x360, under 150 KB (store card)
  src/mod.rs      pub fn world(cfg, w, h) -> World; one file per part
  assets/         images etc.: include_bytes!("../assets/x.png") from src/
```

`index.json` is the store catalogue (`ctl.sh index` rebuilds it from the manifests).

## Quick start

    engine/hyprland/ctl.sh new my_bg "My Background"   # copy engine/template, build
    engine/hyprland/ctl.sh preview my_bg [secs]       # render a PNG at 1920x1080
    engine/hyprland/ctl.sh use my_bg                  # run it as the wallpaper
    engine/hyprland/ctl.sh thumb my_bg                # write preview.png (640x360)
    engine/hyprland/ctl.sh bench my_bg                # offline per-part cost
    engine/hyprland/ctl.sh bench-copy                 # result as markdown for Claude

A folder you add yourself stays local (shown as "Local" in the store); nothing
goes to GitHub.

## Contributing

Pull requests with new backgrounds are welcome. Checklist:

- [ ] Only `backgrounds/<id>/` and `backgrounds/index.json` changed.
- [ ] `manifest.json` filled in (`name`, `description`, `author`, `version` `0.1.0` or higher, `default: false`).
- [ ] `preview.png` from `ctl.sh thumb <id>`, 640x360, under 150 KB.
- [ ] `ctl.sh bench <id>` under ~1.5 ms/frame at 2560x1440; table in the PR description.
- [ ] Builds with no warnings (`cargo build --release` in `engine/`).
- [ ] Original work: no assets from other games, films, brands or people; no network calls.
- [ ] Deterministic: use `Rng` with a fixed seed, so screenshots and benchmarks repeat.

## API (`crate::api`)

- `Part`: `resize(&mut self, env)` (also once at start), `step(&mut self, env, dt)`,
  `draw(&mut self, c: &mut Cv, env)`. Draw order = list order in `world()`.
- `Part::backdrop(&mut self, gl, env) -> bool` (optional, first part only): cover the
  screen with your own GLES 3 shader instead of the frame clear. Cheapest way for
  full-screen effects: the CPU sends a few uniforms, nothing else. Helpers in
  `api::gl` (`program`, `Target`); example: `backgrounds/opal`.
- `World::new(cfg, w, h, parts)`, parts = `Vec<(&'static str, Box<dyn Part>)>` (`Parts`).
  Names show in the benchmark and work with `--off name`. `.clear_color(c)` sets the
  frame clear colour.
- `Env`: `w`, `h` (pixels), `s` = h / 1440 (design at 1440p, multiply sizes by `s`),
  `t` (scene seconds), `wind` (0.16..0.45), `gust` (gust started this tick),
  `roofs` (free anchor list a part can publish for later parts).
- `util`: `Rng` (seeded, deterministic), `clamp`, `lerp`, `ease`, colours `hexa`,
  `rgba`, `hsla`; shapes `fill_rect`, `fill_circle`, `line`, `puff`;
  `Cache` (paint once, blit each frame), `bake_radial` + `blit_baked` (soft sprite),
  `Xf` + `append_xf` (many same-paint shapes in one path).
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
- No per-frame paths with many points, no per-frame gradients (`puff`,
  `radial_gradient`): bake them (`paint_puff`, `bake_radial`).
- Trust the numbers, not the guess. Profile one frame per part:

      DYNB_PROF=1 engine/target/release/dynb --preset <id> --shot /tmp/x.png 40 2560x1440

  prints PROF per part (ms/frame), flush, cpu and mem; `DYNB_PROF=2` adds GL call
  counts. A part over ~0.05 ms is worth a look; compare before/after shots.

## Perf rules

- Every fill/stroke costs; per-shape fills add up fast. Count fills per frame.
- Static things: paint into a `Cache` (one blit per frame). Invalidate on resize only.
- Moving soft things (glows, smoke, lights): bake once (`bake_radial` or your own
  offscreen image), then `blit_baked` each frame. Gradients per frame are slow.
- Many small shapes with the same paint: one `Path` via `append_xf`, one fill.
- Do not merge concave or overlapping paths into one fill: the stencil pass gets
  slower than separate fills.
- Keep `step` cheap (no allocation per frame); `draw` should not change state.
- Check with `ctl.sh bench <id>` before and after a change.
