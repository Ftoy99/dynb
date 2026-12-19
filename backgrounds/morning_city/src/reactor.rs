//! Port of common/Reactor.qml: far-off nuclear plant (two cooling towers, dome,
//! striped stack), slow lavender steam plume leaning with the wind, red
//! aviation lights. Static body is cached; steam is a small particle Vec.

use femtovg::{Paint, Path};

use super::city::{level, paint_puff, Atlas, BoxCache, Spr};
use super::util::{clamp, fill_rect, hexa, lerp, rgba, Cv, Rng};
use super::{Env, Part};

const BASE_Y: f32 = 0.87;
// (x, h, bw) as fractions, same as the QML `towers`
const TOWERS: [(f32, f32, f32); 2] = [(0.8, 0.36, 0.07), (0.858, 0.315, 0.06)];
const LIFE: f32 = 18.0;

struct Steam {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
    size: f32,
    end: f32,
}

const STEAM_LV: usize = 16;
const LIGHT_LV: usize = 32;

pub struct Reactor {
    cache: BoxCache,
    steam: Vec<Steam>,
    acc: [f32; 2],
    rng: Rng,
    t: f32,
    /// steam puff levels + per light (level row, screen top-left)
    atlas: Atlas,
    sp: Option<(Spr, Vec<(Spr, f32, f32)>)>,
}

impl Reactor {
    pub fn new() -> Self {
        Reactor {
            cache: BoxCache::default(),
            steam: Vec::with_capacity(128),
            acc: [0.0; 2],
            rng: Rng::new(0x5EA4),
            t: 0.0,
            atlas: Atlas::default(),
            sp: None,
        }
    }
}

fn paint_body(c: &mut Cv, w: f32, h: f32, s: f32) {
    let by = BASE_Y * h;
    // containment dome + turbine hall
    let (dx, dr) = (0.91 * w, 0.032 * h);
    let body = hexa("#a6a9e8", 1.0);
    fill_rect(c, dx - dr, by - 0.19 * h, 2.0 * dr, 0.19 * h, body);
    let mut p = Path::new();
    p.move_to(dx - dr, by - 0.19 * h);
    p.arc(dx, by - 0.19 * h, dr, std::f32::consts::PI, 0.0, femtovg::Solidity::Hole);
    p.close();
    c.fill_path(&p, &Paint::color(body));
    fill_rect(c, dx + dr - 3.0 * s, by - 0.19 * h, 3.0 * s, 0.19 * h, rgba(255, 190, 230, 0.5));
    fill_rect(c, dx + dr, by - 0.1 * h, 0.05 * w, 0.1 * h, hexa("#9da2e2", 1.0));
    // stack
    let (sx, sh) = (0.945 * w - 1.5 * s, 0.4 * h);
    for k in 0..8 {
        let col = if k % 2 == 0 { "#b8b6ee" } else { "#e69bc8" };
        fill_rect(c, sx, by - sh + k as f32 * 0.0125 * h, 9.0 * s, 0.0125 * h, hexa(col, 1.0));
    }
    fill_rect(c, sx, by - sh + 0.1 * h, 9.0 * s, sh - 0.1 * h, hexa("#b8b6ee", 1.0));
    // cooling towers
    for &(x, th, tbw) in TOWERS.iter() {
        let (cx, hh, bw) = (x * w, th * h, tbw * h);
        let tw = bw * 0.64;
        let ty = by - hh;
        let mut p = Path::new();
        p.move_to(cx - bw, by);
        p.quad_to(cx - bw * 0.42, by - hh * 0.62, cx - tw, ty);
        p.line_to(cx + tw, ty);
        p.quad_to(cx + bw * 0.42, by - hh * 0.62, cx + bw, by);
        p.close();
        let g = Paint::linear_gradient_stops(
            cx - bw,
            0.0,
            cx + bw,
            0.0,
            [
                (0.0, hexa("#959de2", 1.0)),
                (0.6, hexa("#b9b7f0", 1.0)),
                (0.9, hexa("#f4bde6", 1.0)),
                (1.0, hexa("#ffd0ee", 1.0)),
            ],
        );
        c.fill_path(&p, &g);
        fill_rect(c, cx - tw, ty, 2.0 * tw, 3.0 * s, hexa("#8a90d6", 1.0));
        fill_rect(c, cx + tw - 2.0 * s, ty, 2.0 * s, 3.0 * s, rgba(255, 205, 235, 0.9));
        fill_rect(c, cx - tw * 0.95, ty + 0.03 * h, 2.0 * tw * 0.95, 1.5 * s, rgba(120, 125, 200, 0.35));
    }
    // sunrise haze: fades the base into the skyline colour
    let mut p = Path::new();
    p.rect(0.7 * w, by - 0.4 * h, 0.3 * w, 0.4 * h);
    let hz = Paint::linear_gradient_stops(
        0.0,
        by - 0.4 * h,
        0.0,
        by,
        [(0.0, rgba(220, 190, 240, 0.0)), (1.0, rgba(214, 172, 226, 0.7))],
    );
    c.fill_path(&p, &hz);
}

impl Part for Reactor {
    fn resize(&mut self, _env: &Env) {
        self.cache.invalidate();
        self.sp = None;
    }

    fn step(&mut self, env: &mut Env, dt: f32) {
        self.t += dt;
        let s = env.s;
        // age + move: Gravity (angle 0 = +x) with wind, Wander on x
        let gx = (0.8 + 3.0 * env.wind) * s;
        let wander = 20.0 * s * 4.0 * s.max(0.25); // pace-ish jitter accel
        let mut i = 0;
        while i < self.steam.len() {
            let p = &mut self.steam[i];
            p.age += dt;
            if p.age >= p.life {
                self.steam.swap_remove(i);
                continue;
            }
            p.vx += (gx + (self.rng.next() - 0.5) * wander) * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            i += 1;
        }
        // emit: 2.2/s per tower
        for (k, &(x, th, tbw)) in TOWERS.iter().enumerate() {
            self.acc[k] += 2.2 * dt;
            while self.acc[k] >= 1.0 {
                self.acc[k] -= 1.0;
                let ew = tbw * env.h * 1.1;
                let ex = x * env.w - ew / 2.0 + self.rng.next() * ew;
                let ey = (BASE_Y - th) * env.h - 4.0 * s + self.rng.next() * 4.0 * s;
                // angle 270 +-10 deg (up), magnitude 7+-2 s
                let ang = (270.0 + (self.rng.next() * 2.0 - 1.0) * 10.0f32).to_radians();
                let mag = (7.0 + (self.rng.next() * 2.0 - 1.0) * 2.0) * s;
                let life = LIFE + (self.rng.next() * 2.0 - 1.0) * 3.0;
                let size = (46.0 + (self.rng.next() * 2.0 - 1.0) * 10.0) * s;
                self.steam.push(Steam {
                    x: ex,
                    y: ey,
                    vx: ang.cos() * mag,
                    vy: ang.sin() * mag,
                    age: 0.0,
                    life,
                    size,
                    end: 110.0 * s,
                });
            }
        }
    }

    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let (w, h, s) = (c.width() as f32, c.height() as f32, env.s);
        let x0 = (0.7 * w).min(TOWERS[0].0 * w - TOWERS[0].2 * h) - 2.0;
        self.cache.draw(c, (x0, (BASE_Y - 0.4) * h - 2.0, w, BASE_Y * h + 2.0), |c| paint_body(c, w, h, s));
        let lights: Vec<(f32, f32)> = (0..=TOWERS.len())
            .map(|i| {
                let stack = i == TOWERS.len();
                let x = if stack { 0.945 * w + 3.0 * s } else { TOWERS[i].0 * w };
                let y = (if stack { BASE_Y - 0.4 } else { BASE_Y - TOWERS[i].1 }) * h - 5.0 * s;
                (x, y + 2.5 * s)
            })
            .collect();
        if self.sp.is_none() {
            let r = 2.5 * s;
            let at = &mut self.atlas;
            at.begin(1100);
            let steam = at.alloc_levels(64.0, 64.0, STEAM_LV);
            let boxes: Vec<(f32, f32, f32, f32)> = lights
                .iter()
                .map(|&(x, y)| {
                    let (a, b) = ((x - r - 1.0).floor(), (y - r - 1.0).floor());
                    (a, b, (x + r + 1.0).ceil() - a, (y + r + 1.0).ceil() - b)
                })
                .collect();
            let cells: Vec<Spr> = boxes.iter().map(|b| at.alloc_levels(b.2, b.3, LIGHT_LV)).collect();
            at.create(c);
            for k in 0..STEAM_LV {
                let lv = (k + 1) as f32 / STEAM_LV as f32;
                at.paint(c, steam.level(k), false, |c| paint_puff(c, 64.0, &[(0.0, 1.0), (1.0, 0.0)], lv));
            }
            let mut ls = vec![];
            for ((&(x, y), b), &cell) in lights.iter().zip(boxes.iter()).zip(cells.iter()) {
                for k in 0..LIGHT_LV {
                    let lv = (k + 1) as f32 / LIGHT_LV as f32;
                    at.paint(c, cell.level(k), false, |c| {
                        let mut p = Path::new();
                        p.circle(x - b.0, y - b.1, r);
                        c.fill_path(&p, &Paint::color(femtovg::Color::rgbaf(1.0, 1.0, 1.0, lv)));
                    });
                }
                ls.push((cell, b.0, b.1));
            }
            self.sp = Some((steam, ls));
        }
        let Some((steam, ls)) = self.sp.as_ref() else { return };
        let at = &self.atlas;
        // steam (behind the lights): all puffs in one draw, fade from the level cells
        let mut q = Vec::with_capacity(self.steam.len());
        for p in &self.steam {
            let u = p.age / p.life;
            let fade = clamp(u / 0.15, 0.0, 1.0) * clamp((1.0 - u) / 0.3, 0.0, 1.0);
            let a = 0.08 * fade;
            if a <= 0.002 {
                continue;
            }
            let r = lerp(p.size, p.end, u) * 0.5;
            if let Some(k) = level(fade, 1.0, STEAM_LV) {
                q.push(at.quad(steam.level(k), p.x - r, p.y - r, p.x + r, p.y + r));
            }
        }
        at.draw(c, q, false, hexa("#cfc8e6", 0.08));
        // aviation lights: 150 up, 700 hold, 500 down to 0.15, 900 hold, per-light delay 300*i
        let mut q = vec![];
        for (i, &(cell, x0, y0)) in ls.iter().enumerate() {
            let cyc = 0.3 * i as f32 + 0.15 + 0.7 + 0.5 + 0.9;
            let ph = env.t.rem_euclid(cyc);
            // QML: pause(300i) at start of each loop, then ramp to 1 (from previous value)
            let ph = ph - 0.3 * i as f32;
            let op = if ph < 0.0 {
                0.15
            } else if ph < 0.15 {
                lerp(0.15, 1.0, ph / 0.15)
            } else if ph < 0.85 {
                1.0
            } else if ph < 1.35 {
                lerp(1.0, 0.15, (ph - 0.85) / 0.5)
            } else {
                0.15
            };
            if let Some(k) = level(op, 1.0, LIGHT_LV) {
                q.push(at.at(cell.level(k), x0, y0));
            }
        }
        at.draw(c, q, false, hexa("#ff3d6a", 1.0));
    }
}
