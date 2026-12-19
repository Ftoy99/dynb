//! Port of common/Sky.qml: dawn gradient + breathing sun glow.
//! Gradient and glow are each painted once into a Cache; the glow is blitted with alpha.

use super::{
    util::{hexa, rgba, Cache, Cv},
    Env, Part,
};
use femtovg::{Paint, Path};

pub struct Sky {
    bg: Cache,
    glow: Cache,
    t: f32,
    fresh: bool,
}

impl Sky {
    pub fn new() -> Self {
        Sky { bg: Cache::default(), glow: Cache::default(), t: 0.0, fresh: true }
    }
}

impl Part for Sky {
    fn resize(&mut self, _env: &Env) {
        self.bg.invalidate();
        self.glow.invalidate();
        self.fresh = true;
    }
    fn step(&mut self, env: &mut Env, _dt: f32) {
        self.t = env.t;
    }
    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let (w, h) = (env.w, env.h);
        self.bg.draw(c, |c| {
            let stops = [
                (0.00, "#2643a8"),
                (0.28, "#4673de"),
                (0.52, "#8794ea"),
                (0.68, "#c49fe6"),
                (0.80, "#f2aed6"),
                (0.90, "#ffd2cc"),
                (1.00, "#ffd2cc"),
            ];
            let paint = Paint::linear_gradient_stops(0.0, 0.0, 0.0, h, stops.iter().map(|(p, col)| (*p, hexa(col, 1.0))));
            let mut p = Path::new();
            p.rect(0.0, 0.0, w, h);
            c.fill_path(&p, &paint);
        });
        // opacity 1.0 -> 0.8 -> 1.0, InOutSine, 11 s each (22 s cycle)
        let a = 0.9 + 0.1 * (std::f32::consts::TAU * self.t / 22.0).cos();
        // alpha must not apply while the cache is being painted, so the repaint frame blits at 1.0
        c.set_global_alpha(if self.fresh { 1.0 } else { a });
        self.fresh = false;
        self.glow.draw(c, |c| {
            c.set_global_alpha(1.0);
            let (x, y, r) = (w * 0.72, h * 0.88, h * 0.75);
            let paint = Paint::radial_gradient_stops(
                x,
                y,
                0.0,
                r,
                [
                    (0.0, rgba(255, 226, 196, 0.85)),
                    (0.25, rgba(255, 170, 205, 0.45)),
                    (1.0, rgba(255, 150, 210, 0.0)),
                ],
            );
            let mut p = Path::new();
            p.rect(0.0, 0.0, w, h);
            c.fill_path(&p, &paint);
        });
    }
}
