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
- Drawing is femtovg (`Path`, `Paint`, `c.fill_path`).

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
