//! Plain concrete flyover with two lanes of ordinary cars:
//! common/Skyway.qml + sim.js createTraffic/stepTraffic.

use super::{
    city::{Atlas, BoxCache, Spr},
    util::{fill_rect, hexa, Cv, Rng},
    Env, Part,
};
use femtovg::{Color, Paint, Path};

const DECK_Y: f32 = 0.768;
const COLORS: [&str; 4] = ["#d9dcec", "#7f8fc4", "#a87f9c", "#56608f"];

struct Car {
    lane: u8,
    x: f32,
    v: f32,
    len: f32,
    col: usize,
}

pub struct Skyway {
    rng: Rng,
    cars: Vec<Car>,
    deck: BoxCache,
    /// one baked sprite per car slot, repainted when the car respawns
    atlas: Atlas,
    slots: Vec<Spr>,
    /// (len, col) each slot was baked with
    baked: Vec<(f32, usize)>,
    slot_y: f32,
}

impl Skyway {
    pub fn new() -> Self {
        let mut r = Rng::new(21);
        let cars = (0..14)
            .map(|i| Car {
                lane: (i % 2) as u8,
                x: r.next() * 1.2 - 0.1,
                v: 0.05 + r.next() * 0.05,
                len: 0.012 + r.next() * 0.01,
                col: (r.next() * 4.0) as usize,
            })
            .collect();
        Skyway { rng: r, cars, deck: BoxCache::default(), atlas: Atlas::default(), slots: vec![], baked: vec![], slot_y: 0.0 }
    }
}

fn rrect(c: &mut Cv, x: f32, y: f32, w: f32, h: f32, r: f32, col: femtovg::Color) {
    let mut p = Path::new();
    p.rounded_rect(x, y, w, h, r.min(w / 2.0).min(h / 2.0));
    c.fill_path(&p, &Paint::color(col));
}

impl Part for Skyway {
    fn resize(&mut self, _env: &Env) {
        self.deck.invalidate();
        self.slots.clear();
    }

    fn step(&mut self, _env: &mut Env, dt: f32) {
        let r = &mut self.rng;
        for i in 0..self.cars.len() {
            let (lane, cx, cv) = (self.cars[i].lane, self.cars[i].x, self.cars[i].v);
            let d = if lane == 0 { 1.0 } else { -1.0 };
            let mut gap = 9.0f32;
            for (j, o) in self.cars.iter().enumerate() {
                if j == i || o.lane != lane {
                    continue;
                }
                let g = (o.x - cx) * d;
                if g > 0.0 && g < gap {
                    gap = g;
                }
            }
            let v = if gap < 0.035 { cv.min(gap * 1.2) } else { cv };
            let c = &mut self.cars[i];
            c.x += d * v * dt;
            if c.x > 1.12 || c.x < -0.12 {
                c.x = if d > 0.0 { -0.1 - r.next() * 0.05 } else { 1.1 + r.next() * 0.05 };
                c.v = 0.05 + r.next() * 0.05;
                c.len = 0.012 + r.next() * 0.01;
                c.col = (r.next() * 4.0) as usize;
            }
        }
    }

    fn draw(&mut self, c: &mut Cv, env: &Env) {
        let (w, h, s) = (env.w, env.h, env.s);
        let y = DECK_Y * h;
        // cars first: they drive behind the parapet (z: -1 in the QML).
        // Each car is a baked sprite; all cars in one draw, same order.
        let ch = 11.0 * s;
        let cy = y - 5.0 * s - ch + s;
        let y0 = (cy - 1.0).floor();
        if self.slots.is_empty() {
            self.atlas.begin(512);
            let (cw, chh) = (0.022 * w + 2.0, (cy + ch + 1.0).ceil() - y0);
            self.slots = self.cars.iter().map(|_| self.atlas.alloc(cw, chh)).collect();
            self.atlas.create(c);
            self.baked = vec![(-1.0, 99); self.cars.len()];
            self.slot_y = y0;
        }
        let mut q = Vec::with_capacity(self.cars.len());
        for (i, car) in self.cars.iter().enumerate() {
            let dir = if car.lane == 0 { 1.0 } else { -1.0 };
            let cw = car.len * w;
            let cell = Spr { w: (cw + 2.0).ceil().min(self.slots[i].w), ..self.slots[i] };
            if self.baked[i] != (car.len, car.col) {
                self.baked[i] = (car.len, car.col);
                let ly = cy - self.slot_y;
                self.atlas.paint(c, self.slots[i], true, |c| paint_car(c, 1.0, ly, cw, ch, s, dir, car.col));
            }
            let x = car.x * w;
            if x + cw < -2.0 || x > w + 2.0 {
                continue;
            }
            q.push(self.atlas.at(cell, x - 1.0, self.slot_y));
        }
        self.atlas.draw(c, q, true, Color::white());
        let deck_box = (0.0, y - 5.0 * s - 1.0, w, 0.87 * h + 14.0 * s + 1.0);
        self.deck.draw(c, deck_box, |c| {
            // plain pillars
            let col = hexa("#59639a", 1.0);
            let mut px = 0.06f32;
            while px < 1.0 {
                fill_rect(c, px * w - 7.0 * s, y + 14.0 * s, 14.0 * s, (0.87 - DECK_Y) * h, col);
                px += 0.16;
            }
            let col = hexa("#6a74a8", 1.0);
            let mut q = 0.06f32;
            while q < 1.0 {
                fill_rect(c, q * w - 10.0 * s, y + 12.0 * s, 20.0 * s, 5.0 * s, col);
                q += 0.16;
            }
            // solid parapet
            fill_rect(c, 0.0, y - 5.0 * s, w, 5.0 * s, hexa("#8a93bd", 1.0));
            fill_rect(c, 0.0, y - 5.0 * s, w, 1.5 * s, hexa("#a3abd0", 1.0));
            // deck slab
            fill_rect(c, 0.0, y, w, 12.0 * s, hexa("#6f79ac", 1.0));
            fill_rect(c, 0.0, y + 9.0 * s, w, 3.0 * s, hexa("#555f94", 1.0));
        });
    }
}

/// one car at (x, cy) in the QML layout
#[allow(clippy::too_many_arguments)]
fn paint_car(c: &mut Cv, x: f32, cy: f32, cw: f32, ch: f32, s: f32, dir: f32, col: usize) {
    let body = hexa(COLORS[col], 1.0);
    rrect(c, x, cy + ch * 0.4, cw, ch * 0.6, 2.0 * s, body);
    let (cabx, cabw, cabh) = (if dir > 0.0 { cw * 0.2 } else { cw * 0.3 }, cw * 0.5, ch * 0.55);
    rrect(c, x + cabx, cy, cabw, cabh, 2.5 * s, body);
    let m = 1.5 * s;
    rrect(c, x + cabx + m, cy + m, cabw - 2.0 * m, cabh - 2.0 * m, 2.0 * s, hexa("#2b3470", 0.75));
    let ly = cy + ch * 0.55;
    rrect(c, x + if dir > 0.0 { cw - 3.0 * s } else { 0.0 }, ly, 3.0 * s, 2.5 * s, s, hexa("#ffffff", 1.0));
    rrect(c, x + if dir > 0.0 { 0.0 } else { cw - 2.5 * s }, ly, 2.5 * s, 2.5 * s, s, hexa("#d63a45", 1.0));
}
