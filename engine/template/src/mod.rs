//! Template background: a baked sky gradient + one moving glow.
//! `ctl.sh new <id>` copies this folder to backgrounds/<id>. Add parts as
//! sibling files (`mod clouds;` -> src/clouds.rs). API: backgrounds/README.md.
//! Assets: `include_bytes!("../assets/x.png")` from a file in src/.

use crate::api::util::{bake_radial, blit_baked, hexa, Cache, Cv};
use crate::api::{Config, Env, Part, Parts, World};
use femtovg::{ImageId, Paint, Path};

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
        self.cache.draw(c, |c| {
            let mut p = Path::new();
            p.rect(0.0, 0.0, w, h);
            c.fill_path(&p, &Paint::linear_gradient(0.0, 0.0, 0.0, h, hexa("#1d2b64", 1.0), hexa("#f8b4c8", 1.0)));
        });
    }
}

/// Moving element: a soft glow baked once into a sprite, blitted at a new spot each frame.
struct Glow {
    img: Option<ImageId>,
    x: f32,
}
impl Part for Glow {
    fn step(&mut self, _env: &mut Env, dt: f32) {
        self.x = (self.x + dt * 0.02) % 1.2; // fraction of width per second
    }
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let img = *self.img.get_or_insert_with(|| {
            bake_radial(c, 128, &[(0.0, hexa("#fff6d8", 1.0)), (0.3, hexa("#ffd27a", 0.7)), (1.0, hexa("#ffd27a", 0.0))])
        });
        let x = (self.x - 0.1) * env.w;
        let y = env.h * (0.4 + 0.03 * (env.t * 0.4).sin());
        let r = 160.0 * env.s;
        blit_baked(c, img, x, y, r, r, 1.0);
    }
}

/// Entry point the engine calls. Parts draw in list order (first = back);
/// the names show in the benchmark table and work with `--off name`.
pub fn world(cfg: &Config, w: f32, h: f32) -> World {
    let parts: Parts = vec![
        ("sky", Box::new(Sky { cache: Cache::default() })),
        ("glow", Box::new(Glow { img: None, x: 0.3 })),
    ];
    World::new(cfg, w, h, parts)
}
