//! Template background: the cheap pattern every background should follow.
//! - `sky`: everything static (gradient, hills) painted ONCE into a `Cache`,
//!   then one image blit per frame.
//! - `lights`: 80 drifting, blinking glows from ONE baked sprite sheet (`Atlas`),
//!   all drawn in ONE call per frame; the fade comes from pre-baked alpha levels.
//! Measure: `DYNB_PROF=1 dynb --preset <id> --shot x.png 40 2560x1440`.
//!
//! `ctl.sh new <id>` copies this folder to backgrounds/<id>. Add parts as
//! sibling files (`mod clouds;` -> src/clouds.rs). API + perf rules:
//! backgrounds/README.md. Assets: `include_bytes!("../assets/x.png")` from src/.

use crate::api::kit::{level, paint_puff, Atlas, Spr};
use crate::api::util::{hexa, Cache, Cv, Rng};
use crate::api::{Config, Env, Part, Parts, World};
use femtovg::{Paint, Path};

/// Static layer: painted once into a Cache, then one image blit per frame.
struct Sky {
    cache: Cache,
}
impl Part for Sky {
    fn resize(&mut self, _env: &Env) {
        self.cache.invalidate();
    }
    fn step(&mut self, _env: &mut Env, _dt: f32) {}
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let (w, h) = (env.w, env.h);
        // this closure runs only after a resize: gradients and big paths are fine here
        self.cache.draw(c, |c| {
            let mut p = Path::new();
            p.rect(0.0, 0.0, w, h);
            c.fill_path(&p, &Paint::linear_gradient(0.0, 0.0, 0.0, h, hexa("#1d2b64", 1.0), hexa("#f8b4c8", 1.0)));
            let mut hills = Path::new();
            hills.move_to(0.0, h);
            for i in 0..=48 {
                let u = i as f32 / 48.0;
                hills.line_to(u * w, h * (0.78 + 0.05 * (u * 7.0).sin() + 0.03 * (u * 17.0 + 1.0).sin()));
            }
            hills.line_to(w, h);
            hills.close();
            c.fill_path(&hills, &Paint::color(hexa("#2a1f4a", 1.0)));
        });
    }
}

/// alpha levels baked per glow (more = smoother fades, bigger atlas)
const LV: usize = 16;

struct Light {
    x: f32,
    y: f32,
    vx: f32,
    phase: f32,
}

/// Moving layer: every light is a quad into one baked sprite sheet, one draw total.
struct Lights {
    items: Vec<Light>,
    atlas: Atlas,
    glow: Spr,
    /// the bake depends on the screen scale: redo it after a resize
    dirty: bool,
}
impl Lights {
    fn new(seed: u32, n: usize) -> Self {
        let mut r = Rng::new(seed);
        let items = (0..n)
            .map(|_| Light { x: r.next(), y: r.range(0.35, 0.85), vx: r.range(0.004, 0.012), phase: r.range(0.0, 6.3) })
            .collect();
        Lights { items, atlas: Atlas::default(), glow: Spr::default(), dirty: true }
    }
}
impl Part for Lights {
    fn resize(&mut self, _env: &Env) {
        self.dirty = true;
    }
    fn step(&mut self, _env: &mut Env, dt: f32) {
        for l in self.items.iter_mut() {
            l.x = (l.x + l.vx * dt) % 1.05; // fraction of width per second
        }
    }
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let d = (24.0 * env.s).ceil(); // sprite diameter in pixels
        if self.dirty {
            // bake once: a white puff at LV alpha levels
            self.atlas.begin(1024);
            self.glow = self.atlas.alloc_levels(d, d, LV);
            self.atlas.create(c);
            for k in 0..LV {
                let a = (k + 1) as f32 / LV as f32;
                self.atlas.paint(c, self.glow.level(k), false, |c| paint_puff(c, d, &[(0.0, 1.0), (0.25, 0.6), (1.0, 0.0)], a));
            }
            self.dirty = false;
        }
        // per frame: only quads, no paths, no gradients
        let mut q = Vec::with_capacity(self.items.len());
        for l in self.items.iter() {
            let a = 0.5 + 0.5 * (env.t * 1.3 + l.phase).sin();
            let Some(k) = level(a, 1.0, LV) else { continue };
            let (x, y) = ((l.x - 0.025) * env.w, l.y * env.h + 6.0 * env.s * (env.t * 0.7 + l.phase).sin());
            q.push(self.atlas.at(self.glow.level(k), x - d / 2.0, y - d / 2.0));
        }
        // cells are alpha masks tinted with one colour; another colour = another call
        self.atlas.draw(c, q, false, hexa("#ffd27a", 1.0));
    }
}

/// Entry point the engine calls. Parts draw in list order (first = back);
/// the names show in the benchmark table and work with `--off name`.
pub fn world(cfg: &Config, w: f32, h: f32) -> World {
    let parts: Parts = vec![("sky", Box::new(Sky { cache: Cache::default() })), ("lights", Box::new(Lights::new(7, 80)))];
    World::new(cfg, w, h, parts)
}
