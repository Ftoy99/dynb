//! The pond's life, in 1440-high units (y down): koi, lily pads with flowers, things
//! floating on the water and the rings they make. Fixed tick; drawing interpolates.

use crate::api::util::{clamp, ease, lerp, Rng};
use std::f32::consts::{PI, TAU};

pub const H: f32 = 1440.0;
pub const TICK: f32 = 1.0 / 20.0;
/// points along a koi's back
pub const SPINE: usize = 16;
pub const KOI: usize = 14;
pub const MAX_PADS: usize = 52;
pub const MAX_RINGS: usize = 96;
pub const MAX_BITS: usize = 48;
const MAX_FOAM: usize = 12;
pub const LANTERNS: usize = 5;
/// seconds the frog's tongue is out
pub const TONGUE: f32 = 0.4;
/// seconds the long wave takes to cross
const SWELL: f32 = 13.0;
/// seconds a gust lasts
const GUST: f32 = 6.0;
/// seconds a shower lasts
const SHOWER: f32 = 42.0;
const SCHOOLS: usize = 3;
/// how far the pond goes on past the screen (more than a pad and its shadow)
const EDGE: f32 = 200.0;
/// seconds a dead pad takes to sink out of sight
const SINK: f32 = 50.0;

type P2 = (f32, f32);

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}
fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = clamp((v - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// what the drawing needs of a koi, kept for the last two ticks
#[derive(Clone, Copy)]
pub struct Pose {
    pub spine: [P2; SPINE],
    /// 0 = at the surface, 1 = on the bottom, below 0 = in the air (-1 at the top of a leap)
    pub z: f32,
    /// tail beat: phase and strength
    pub phase: f32,
    pub amp: f32,
    /// pectoral fin angles (left, right)
    pub fins: P2,
}

pub struct Koi {
    pub kind: u8,
    pub seed: P2,
    pub len: f32,
    /// length when grown up, age in seconds, and how old it gets
    full: f32,
    age: f32,
    life: f32,
    pub now: Pose,
    pub old: Pose,
    head: f32,
    turn: f32,
    speed: f32,
    cruise: f32,
    push: bool,
    push_t: f32,
    wander: f32,
    school: usize,
    z_goal: f32,
    z_t: f32,
    /// seconds left going up for a breath or a bite
    rise: f32,
    wake: f32,
    scull: f32,
    /// its mood: how fast it likes to go just now
    pace: f32,
    /// seconds left of a sudden dart
    dart: f32,
    /// seconds left of running from a splash, and where that was
    flee: (f32, P2),
    leap: Leap,
}

#[derive(Clone, Copy, PartialEq)]
enum Leap {
    No,
    /// coming up for it, seconds left to find open water
    Run(f32),
    /// seconds in the air
    Air(f32),
}
/// seconds and speed of a leap
const AIR: f32 = 1.0;
const LEAP_V: f32 = 420.0;

/// foam thrown up for a moment
pub struct Splash {
    pub x: f32,
    pub y: f32,
    /// 0..1
    pub age: f32,
    pub size: f32,
    pub seed: f32,
}

#[derive(Clone)]
pub struct Flower {
    pub age: f32,
    pub life: f32,
    pub hue: f32,
    pub ang: f32,
    pub size: f32,
    pub seed: f32,
    shed: u32,
}

#[derive(Clone)]
pub struct Pad {
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub old: (f32, f32, f32),
    pub vx: f32,
    pub vy: f32,
    vr: f32,
    /// heading of its own slow wandering
    course: f32,
    rmax: f32,
    pub age: f32,
    pub life: f32,
    pub seed: f32,
    pub flower: Option<Flower>,
    /// pressed down by the frog (a spring), and how fast that changes
    pub dip: P2,
}
impl Pad {
    pub fn grown(&self) -> f32 {
        clamp(self.age / (self.life * 0.3), 0.0, 1.0)
    }
    pub fn r(&self) -> f32 {
        self.rmax * (0.07 + 0.93 * ease(self.grown()))
    }
    /// 0 afloat .. 1 gone
    pub fn sunk(&self) -> f32 {
        clamp((self.age - self.life) / SINK, 0.0, 1.0)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum BitKind {
    Seed,
    Petal,
    /// a red leaf from the trees
    Leaf,
}
/// a seed or a fallen petal on the water
pub struct Bit {
    pub kind: BitKind,
    pub x: f32,
    pub y: f32,
    pub old: P2,
    pub rot: f32,
    pub age: f32,
    pub life: f32,
    pub hue: f32,
    pub size: f32,
    v: P2,
}

#[derive(Clone, Copy)]
pub struct Ring {
    pub x: f32,
    pub y: f32,
    pub age: f32,
    life: f32,
    amp: f32,
}
impl Ring {
    pub fn height(&self) -> f32 {
        self.amp * (1.0 - self.age / self.life).max(0.0).powi(2)
    }
}

/// a dragonfly: darts from spot to spot, hovers, rides on pads, leaves
pub struct Fly {
    pub x: f32,
    pub y: f32,
    pub old: P2,
    pub head: f32,
    /// 1 = in the air, 0 = sitting
    pub up: f32,
    goal: P2,
    /// seed (identity) of the pad it sits on
    perch: Option<f32>,
    wait: f32,
    stops: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Doing {
    Sit,
    /// through the air: from, to, seconds so far, seconds in all
    Hop(P2, P2, f32, f32),
    /// going down, seconds so far
    Dive(f32),
    Away,
    /// coming up next to its leaf, seconds so far
    Rise(f32),
}

/// the frog: sits, hops from leaf to leaf, snaps at the dragonfly, hides from koi
pub struct Frog {
    /// x, y, heading, height 0..1, legs 0 folded .. 1 stretched, 0 here .. 1 gone under water
    pub now: [f32; 6],
    pub old: [f32; 6],
    doing: Doing,
    /// seed (identity) of the leaf it sits on or goes to; none: into the water
    leaf: Option<f32>,
    wait: f32,
    /// seconds until koi can frighten it again
    calm: f32,
    /// tongue: where to, seconds so far
    pub tongue: Option<(P2, f32)>,
}

#[derive(Clone, Copy, Default)]
pub struct Sky {
    pub night: f32,
    /// sunrise and sunset
    pub gold: f32,
    pub spring: f32,
    pub autumn: f32,
    pub snow: f32,
}
impl Sky {
    pub fn at(hour: f32, year: f32) -> Self {
        let day = smooth(4.5, 7.0, hour) * (1.0 - smooth(17.5, 20.0, hour));
        let span = |a: f32, b: f32| smooth(a, a + 0.045, year) * (1.0 - smooth(b - 0.045, b, year));
        Sky { night: 1.0 - day, gold: 4.0 * day * (1.0 - day), spring: 1.0 - smooth(0.2, 0.25, year), autumn: span(0.49, 0.80), snow: span(0.76, 1.0) }
    }
    /// how far behind the rim of the ice, < 0 is open water; the same as `frozen` in ice.frag
    fn ice(&self, w: f32, x: f32, y: f32) -> f32 {
        let snow = self.snow;
        if snow <= 0.0 {
            return -1e3;
        }
        let soft = |x: f32, y: f32| {
            let (a, b) = (x + 55.0 * (y / 170.0 + 1.3).sin(), y + 55.0 * (x / 170.0 + 4.0).sin());
            let s = (a / 97.0 + b / 210.0 + 0.7).sin() + (b / 83.0 - a / 260.0 + 2.1).sin();
            (s + 0.6 * ((a + b) / 61.0 + 4.0).sin() + 0.35 * ((a - b) / 43.0).sin()) / 2.95
        };
        let rim = -90.0 * [x, y, w - x, H - y].iter().map(|d| (-d / 90.0).exp()).sum::<f32>().ln();
        snow * (310.0 + 130.0 * soft(x, y)) + 16.0 * soft(x * 2.9 + 400.0, y * 2.9 + 400.0) - rim - 90.0 * (1.0 - (snow * 5.0).min(1.0))
    }
}

/// a paper lantern with a candle, out at night
pub struct Lantern {
    /// x, y, rotation
    pub now: (f32, f32, f32),
    pub old: (f32, f32, f32),
    v: P2,
    pub seed: f32,
}

struct School {
    x: f32,
    y: f32,
    t: f32,
}

pub struct Pond {
    rng: Rng,
    pub w: f32,
    pub koi: Vec<Koi>,
    pub pads: Vec<Pad>,
    pub bits: Vec<Bit>,
    pub rings: Vec<Ring>,
    pub foam: Vec<Splash>,
    schools: [School; SCHOOLS],
    /// seconds to the next: few seeds, handful of seeds, chase (< 0: on), dragonfly, shower (< 0: on)
    seed_t: f32,
    feast_t: f32,
    chase_t: f32,
    /// who is chased, and by whom
    chase: (usize, usize),
    /// seconds to the next leap, and to the groups breaking up or joining
    leap_t: f32,
    mix_t: f32,
    fly_t: f32,
    rain_t: f32,
    pub fly: Option<Fly>,
    /// what the sky does, 0..1
    pub sky: Sky,
    pub lanterns: [Lantern; LANTERNS],
    /// one long slow wave: seconds to the next (< 0: passing), and its heading
    swell_t: f32,
    swell_a: f32,
    pub frog: Frog,
    /// the leaf the frog is turning towards
    aim: Option<f32>,
    /// seconds to the next gust (< 0: blowing)
    gust_t: f32,
    spawn_t: f32,
    /// slow swing of how much of the pond the pads want (wraps)
    season: f32,
    wind_a: f32,
    acc: f32,
    /// seconds simulated; f64 so it stays exact for years
    pub t: f64,
}

/// varieties: 0 kohaku, 1 sanke, 2 showa, 3 gold, 4 platinum, 5 asagi, 6 tancho, 7 bronze, 8 orange
const KINDS: [u8; KOI] = [0, 1, 0, 2, 3, 0, 6, 8, 1, 4, 2, 5, 0, 7];

impl Pond {
    pub fn new(w: f32) -> Self {
        let mut r = Rng::new(1187);
        let schools = std::array::from_fn(|i| School { x: w * (0.25 + 0.25 * i as f32), y: H * r.range(0.25, 0.75), t: r.range(5.0, 30.0) });
        let koi = KINDS
            .iter()
            .enumerate()
            .map(|(i, &kind)| {
                let len = r.range(185.0, 300.0) * if kind == 7 { 1.12 } else { 1.0 };
                let (x, y, head) = (w * r.range(0.1, 0.9), H * r.range(0.1, 0.9), r.range(-PI, PI));
                let seg = len / (SPINE - 1) as f32;
                let spine = std::array::from_fn(|k| (x - head.cos() * seg * k as f32, y - head.sin() * seg * k as f32));
                let z = r.range(0.25, 0.8);
                let pose = Pose { spine, z, phase: r.range(0.0, TAU), amp: 0.5, fins: (0.8, 0.8) };
                Koi {
                    kind,
                    seed: (r.next(), r.next()),
                    len,
                    full: len,
                    age: r.range(200.0, 900.0),
                    life: r.range(1000.0, 1500.0),
                    now: pose,
                    old: pose,
                    head,
                    turn: 0.0,
                    speed: 40.0,
                    cruise: r.range(42.0, 68.0),
                    push: false,
                    push_t: r.range(0.0, 2.0),
                    wander: 0.0,
                    school: [0, 1, 0, 2, 1, 0, 1, 0, 2, 1, 0, 2, 1, 0][i],
                    z_goal: z,
                    z_t: r.range(3.0, 20.0),
                    rise: 0.0,
                    wake: 0.0,
                    scull: r.range(0.0, TAU),
                    pace: 1.0,
                    dart: 0.0,
                    flee: (0.0, (0.0, 0.0)),
                    leap: Leap::No,
                }
            })
            .collect();
        let lanterns = std::array::from_fn(|i| {
            let at = (w * (i as f32 + 0.5) / LANTERNS as f32, H * r.range(0.2, 0.8));
            Lantern { now: (at.0, at.1, r.range(-PI, PI)), old: (at.0, at.1, 0.0), v: (0.0, 0.0), seed: r.next() }
        });
        let mut p = Pond {
            rng: r,
            w,
            koi,
            pads: Vec::with_capacity(MAX_PADS),
            bits: Vec::with_capacity(MAX_BITS),
            rings: Vec::with_capacity(MAX_RINGS),
            foam: Vec::with_capacity(MAX_FOAM),
            schools,
            seed_t: 4.0,
            feast_t: 48.0,
            chase_t: 30.0,
            chase: (0, 1),
            leap_t: 52.0,
            mix_t: 20.0,
            fly_t: 54.0,
            rain_t: 130.0,
            fly: None,
            sky: Sky::default(),
            lanterns,
            swell_t: 60.0,
            swell_a: 0.5,
            frog: Frog { now: [0.0, 0.0, 0.0, 0.0, 0.0, 1.0], old: [0.0, 0.0, 0.0, 0.0, 0.0, 1.0], doing: Doing::Away, leaf: None, wait: 2.0, calm: 0.0, tongue: None },
            aim: None,
            gust_t: 56.0,
            spawn_t: 0.0,
            season: 0.6,
            wind_a: 0.6,
            acc: 0.0,
            t: 0.0,
        };
        // grow the lilies for a while, then let everything settle together
        for _ in 0..5000 {
            p.lilies(0.5, 0.22);
        }
        for _ in 0..900 {
            p.tick(0.22);
        }
        p
    }

    /// the screen changed shape: slide everything, keep the state
    pub fn set_width(&mut self, w: f32) {
        let k = w / self.w;
        if (k - 1.0).abs() < 1e-4 {
            return;
        }
        self.w = w;
        for f in self.koi.iter_mut() {
            let dx = f.now.spine[0].0 * (k - 1.0);
            f.now.spine.iter_mut().chain(f.old.spine.iter_mut()).for_each(|p| p.0 += dx);
        }
        for p in self.pads.iter_mut() {
            let dx = p.x * (k - 1.0);
            p.x += dx;
            p.old.0 += dx;
        }
        for b in self.bits.iter_mut() {
            let dx = b.x * (k - 1.0);
            b.x += dx;
            b.old.0 += dx;
        }
        self.rings.iter_mut().for_each(|r| r.x *= k);
        self.foam.iter_mut().for_each(|r| r.x *= k);
        let f = &mut self.frog;
        f.now[0] *= k;
        f.old[0] *= k;
        if let Doing::Hop(a, b, ..) = &mut f.doing {
            a.0 *= k;
            b.0 *= k;
        }
        for l in self.lanterns.iter_mut() {
            l.now.0 *= k;
            l.old.0 *= k;
        }
        self.schools.iter_mut().for_each(|s| s.x *= k);
    }

    pub fn step(&mut self, dt: f32, wind: f32) {
        self.acc = (self.acc + dt).min(4.0 * TICK);
        while self.acc >= TICK {
            self.acc -= TICK;
            self.tick(wind);
        }
    }
    /// how far the drawing is between the last two ticks
    pub fn mix(&self) -> f32 {
        clamp(self.acc / TICK, 0.0, 1.0)
    }

    fn tick(&mut self, wind: f32) {
        self.t += TICK as f64;
        for r in self.rings.iter_mut() {
            r.age += TICK;
        }
        self.rings.retain(|r| r.age < r.life);
        self.foam.iter_mut().for_each(|s| s.age += TICK / 0.9);
        self.foam.retain(|s| s.age < 1.0);
        self.rain(TICK);
        self.dragonfly(TICK);
        self.lilies(TICK, wind);
        self.hop(TICK);
        self.floating(TICK, wind);
        self.swim(TICK);
    }

    /// floating things keep off the rim of finished ice, or all would end up stuck there
    fn shy(&self, x: f32, y: f32, ice: f32, room: f32) -> P2 {
        let k = if self.sky.snow > 0.99 { 45.0 * smooth(-room - 60.0, -room, ice) } else { 0.0 };
        let (dx, dy) = (self.w * 0.5 - x, H * 0.5 - y);
        let d = dx.hypot(dy).max(1.0);
        (dx / d * k, dy / d * k)
    }

    fn ring(&mut self, x: f32, y: f32, amp: f32) {
        if self.sky.ice(self.w, x, y) > 0.0 {
            return;
        }
        if self.rings.len() >= MAX_RINGS {
            // replace the faintest; a new ring always shows
            let Some((i, _)) = self.rings.iter().enumerate().max_by(|a, b| a.1.age.total_cmp(&b.1.age)) else { return };
            self.rings.swap_remove(i);
        }
        self.rings.push(Ring { x, y, age: 0.0, life: 2.2 + 4.8 * amp.min(1.0), amp });
    }

    /// foam, rings, and the fish around take fright
    fn splash(&mut self, x: f32, y: f32, amp: f32, scare: f32) {
        self.ring(x, y, amp);
        if self.foam.len() < MAX_FOAM {
            self.foam.push(Splash { x, y, age: 0.0, size: 45.0 + 125.0 * amp, seed: self.rng.next() });
        }
        for k in self.koi.iter_mut().filter(|k| k.leap == Leap::No) {
            let (hx, hy) = k.now.spine[0];
            if (hx - x).hypot(hy - y) < scare {
                k.flee = (self.rng.range(1.4, 2.6), (x, y));
            }
        }
    }

    /// a soft shower every few minutes
    fn rain(&mut self, dt: f32) {
        self.rain_t -= dt;
        if self.rain_t < -SHOWER {
            self.rain_t = self.rng.range(110.0, 220.0);
        }
        // swells, then thins out again
        let rate = 24.0 * (-self.rain_t / SHOWER * PI).sin().max(0.0).powf(1.5);
        if self.rain_t < 0.0 && self.rng.chance(rate * dt) {
            let (x, y, a) = (self.w * self.rng.next(), H * self.rng.next(), self.rng.range(0.14, 0.32));
            self.ring(x, y, a);
        }
    }

    fn dragonfly(&mut self, dt: f32) {
        let Some(f) = self.fly.as_mut() else {
            self.fly_t -= dt;
            if self.fly_t <= 0.0 && self.sky.snow + self.sky.night < 0.2 {
                self.fly_t = self.rng.range(35.0, 80.0);
                let (x, y) = (if self.rng.chance(0.5) { -80.0 } else { self.w + 80.0 }, H * self.rng.range(0.2, 0.8));
                let goal = (self.w * self.rng.range(0.25, 0.75), H * self.rng.range(0.25, 0.75));
                self.fly = Some(Fly { x, y, old: (x, y), head: 0.0, up: 1.0, goal, perch: None, wait: 1.0, stops: 0 });
            }
            return;
        };
        f.old = (f.x, f.y);
        if let Some(seed) = f.perch {
            match self.pads.iter().find(|p| p.seed == seed && p.x > 20.0 && p.x < self.w - 20.0 && p.y > 20.0 && p.y < H - 20.0) {
                Some(p) => f.goal = (p.x, p.y),
                None => (f.perch, f.goal, f.wait) = (None, (f.x, f.y), 0.0),
            }
        }
        let (dx, dy) = (f.goal.0 - f.x, f.goal.1 - f.y);
        let d = dx.hypot(dy);
        if d > 8.0 {
            let go = ((d * 2.6).clamp(60.0, 620.0) * dt).min(d);
            f.x += dx / d * go;
            f.y += dy / d * go;
            f.head = wrap(f.head + wrap(dy.atan2(dx) - f.head) * dt * 9.0);
            f.up += (1.0 - f.up) * dt * 5.0;
            return;
        }
        f.x += dx * 0.3;
        f.y += dy * 0.3;
        f.up += (if f.perch.is_some() { 0.0 } else { 1.0 } - f.up) * dt * 4.0;
        f.wait -= dt;
        if f.wait > 0.0 {
            return;
        }
        if f.x < -50.0 || f.x > self.w + 50.0 {
            self.fly = None;
            return;
        }
        // where next: away, onto a leaf, or somewhere near
        let dip = f.perch.is_none() && self.rng.chance(0.4);
        let at = (f.x, f.y);
        f.stops += 1;
        f.perch = None;
        let leaf = self.pads.iter().find(|p| {
            p.r() > 50.0 && p.flower.is_none() && Some(p.seed) != self.frog.leaf && p.life - p.age > 30.0 && (p.x - at.0).hypot(p.y - at.1) > 150.0 && p.x > 150.0 && p.x < self.w - 150.0 && p.y > 150.0 && p.y < H - 150.0
        });
        f.wait = self.rng.range(0.5, 2.2);
        if f.stops > 7 {
            f.goal = (if f.x < self.w / 2.0 { -90.0 } else { self.w + 90.0 }, f.y + self.rng.range(-200.0, 200.0));
        } else if let (Some(p), true) = (leaf, self.rng.chance(0.4)) {
            f.perch = Some(p.seed);
            f.wait = self.rng.range(5.0, 11.0);
        } else if self.frog.doing == Doing::Sit && self.rng.chance(0.4) {
            // teasing the frog
            let (a, d) = (self.frog.now[2] + self.rng.range(-0.9, 0.9), self.rng.range(120.0, 170.0));
            f.goal = (self.frog.now[0] + a.cos() * d, self.frog.now[1] + a.sin() * d);
            f.wait = 1.6;
        } else {
            f.goal = (
                clamp(f.x + self.rng.range(-520.0, 520.0), 80.0, self.w - 80.0),
                clamp(f.y + self.rng.range(-420.0, 420.0), 80.0, H - 80.0),
            );
        }
        if dip {
            self.ring(at.0, at.1, 0.3); // a dip of the tail in passing
        }
    }

    /// a leaf for the frog, not too far and not too near
    fn next_leaf(&mut self, x: f32, y: f32, far: f32) -> Option<f32> {
        let w = self.w;
        let ok: Vec<f32> = self
            .pads
            .iter()
            .filter(|p| {
                let d = (p.x - x).hypot(p.y - y);
                let sat = self.fly.as_ref().is_some_and(|f| f.perch == Some(p.seed));
                d > 60.0 && d < far && p.r() > 56.0 && p.flower.is_none() && !sat && p.life - p.age > 25.0 && p.x > 130.0 && p.x < w - 130.0 && p.y > 130.0 && p.y < H - 130.0
            })
            .map(|p| p.seed)
            .collect();
        if ok.is_empty() { None } else { Some(*self.rng.pick(&ok)) }
    }

    /// open water near a point
    fn open_water(&mut self, x: f32, y: f32, near: f32, far: f32) -> Option<P2> {
        for _ in 0..16 {
            let (a, d) = (self.rng.range(-PI, PI), self.rng.range(near, far));
            let (px, py) = (x + a.cos() * d, y + a.sin() * d);
            if px > 60.0 && px < self.w - 60.0 && py > 60.0 && py < H - 60.0 && self.pads.iter().all(|p| (p.x - px).hypot(p.y - py) > p.r() + 42.0) {
                return Some((px, py));
            }
        }
        None
    }

    fn lantern(&mut self, dt: f32) {
        let gust = self.gust() * 60.0;
        let (wx, wy) = (self.wind_a.cos() * gust, self.wind_a.sin() * gust);
        for i in 0..LANTERNS {
            let (x, y, rot) = self.lanterns[i].now;
            let ice = self.sky.ice(self.w, x, y);
            if ice > -30.0 {
                // caught until it melts
                let l = &mut self.lanterns[i];
                (l.old, l.v) = (l.now, (0.0, 0.0));
                continue;
            }
            let (sx, sy) = self.shy(x, y, ice, 60.0);
            let (cx, cy) = self.current(x, y);
            let (mut fx, mut fy) = (cx * 0.8 + wx + sx, cy * 0.8 + wy + sy);
            let mut push = |ox: f32, oy: f32, room: f32, k: f32| {
                let (dx, dy) = (x - ox, y - oy);
                let d = dx.hypot(dy).max(1.0);
                let f = k * (1.0 - d / room).max(0.0);
                fx += dx / d * f;
                fy += dy / d * f;
            };
            self.pads.iter().filter(|p| p.age < p.life).for_each(|p| push(p.x, p.y, p.r() + 50.0, 260.0));
            self.koi.iter().filter(|k| k.now.z < 0.5).for_each(|k| push(k.now.spine[1].0, k.now.spine[1].1, 110.0, 190.0));
            (0..LANTERNS).filter(|&j| j != i).for_each(|j| push(self.lanterns[j].now.0, self.lanterns[j].now.1, 260.0, 45.0));
            push(0.0, y, 160.0, 70.0);
            push(self.w, y, 160.0, 70.0);
            push(x, 0.0, 160.0, 70.0);
            push(x, H, 160.0, 70.0);
            let l = &mut self.lanterns[i];
            let k = dt * 1.1;
            l.v = (l.v.0 + (fx - l.v.0) * k, l.v.1 + (fy - l.v.1) * k);
            l.old = l.now;
            l.now = (clamp(x + l.v.0 * dt, 0.0, self.w), clamp(y + l.v.1 * dt, 0.0, H), rot + 0.004 * l.v.0 * dt);
        }
    }

    fn hop(&mut self, dt: f32) {
        self.lantern(dt);
        self.frog.old = self.frog.now;
        self.frog.calm -= dt;
        self.frog.wait -= dt;
        let [x, y, head, ..] = self.frog.now;
        let seat = self.frog.leaf.and_then(|s| self.pads.iter().position(|p| p.seed == s));
        match self.frog.doing {
            Doing::Sit => {
                let Some(i) = seat else {
                    // its leaf is gone
                    (self.frog.doing, self.frog.leaf) = (Doing::Dive(0.0), None);
                    return;
                };
                let p = &self.pads[i];
                let edge = p.x < 90.0 || p.x > self.w - 90.0 || p.y < 90.0 || p.y > H - 90.0 || p.age > p.life;
                let f = &mut self.frog;
                (f.now[0], f.now[1], f.now[2]) = (p.x, p.y, head + p.vr * dt);
                f.now[3] = 0.0;
                f.now[4] += (0.0 - f.now[4]) * dt * 9.0;
                // the dragonfly comes too close: out goes the tongue, never fast enough
                if let Some((to, t)) = f.tongue {
                    f.tongue = if t + dt < TONGUE { Some((to, t + dt)) } else { None };
                } else if let Some(fly) = self.fly.as_mut() {
                    let (dx, dy) = (fly.x - x, fly.y - y);
                    let (d, a) = (dx.hypot(dy), dy.atan2(dx));
                    if d < 330.0 {
                        f.now[2] += wrap(a - head) * dt * 5.0;
                        f.wait = f.wait.max(0.6);
                    }
                    if d < 185.0 && d > 60.0 && wrap(a - head).abs() < 0.35 && f.calm < 40.0 {
                        f.tongue = Some(((fly.x, fly.y), 0.0));
                        f.calm = f.calm.max(0.0) + 4.0;
                        f.wait = f.wait.max(1.5);
                        let away = a + self.rng.range(-0.8, 0.8);
                        fly.goal = (clamp(fly.x + away.cos() * 420.0, 60.0, self.w - 60.0), clamp(fly.y + away.sin() * 420.0, 60.0, H - 60.0));
                        (fly.perch, fly.wait) = (None, 0.6);
                    }
                }
                // a big shadow right below
                let near = self.sky.snow > 0.3 || self.koi.iter().any(|k| k.now.z < 0.4 && (k.now.spine[0].0 - x).hypot(k.now.spine[0].1 - y) < 95.0);
                if near && self.frog.calm <= 0.0 {
                    if let Some(to) = self.open_water(x, y, 190.0, 300.0) {
                        self.jump(to, None);
                        return;
                    }
                }
                if self.frog.wait <= 0.0 || edge {
                    match self.aim.take().or_else(|| self.next_leaf(x, y, 520.0)) {
                        Some(s) => {
                            let p = self.pads.iter().find(|p| p.seed == s).map_or((x, y), |p| (p.x, p.y));
                            // look first, then leap
                            let turn = wrap((p.1 - y).atan2(p.0 - x) - head);
                            if turn.abs() > 0.25 {
                                self.frog.now[2] += clamp(turn * 6.0, -5.0, 5.0) * dt;
                                (self.frog.wait, self.aim) = (0.0, Some(s));
                            }
                            if turn.abs() <= 0.25 || edge {
                                self.jump(p, Some(s));
                            }
                        }
                        None if edge => {
                            if let Some(to) = self.open_water(x, y, 130.0, 300.0) {
                                self.jump(to, None);
                            }
                        }
                        None => self.frog.wait = 2.0,
                    }
                }
            }
            Doing::Hop(from, to, t, all) => {
                // the leaf drifts on meanwhile
                let to = seat.map_or(to, |i| (self.pads[i].x, self.pads[i].y));
                let (t, f) = (t + dt, &mut self.frog);
                let u = (t / all).min(1.0);
                (f.now[0], f.now[1]) = (lerp(from.0, to.0, u), lerp(from.1, to.1, u));
                f.now[2] = head + wrap((to.1 - from.1).atan2(to.0 - from.0) - head) * (dt * 14.0).min(1.0);
                f.now[3] = 4.0 * u * (1.0 - u);
                f.now[4] = smooth(0.0, 0.16, u) * (1.0 - 0.75 * smooth(0.55, 1.0, u));
                f.doing = Doing::Hop(from, to, t, all);
                if u < 1.0 {
                    return;
                }
                f.now[3] = 0.0;
                if let Some(i) = seat {
                    (f.doing, f.wait) = (Doing::Sit, self.rng.range(3.5, 9.0));
                    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                    let d = dx.hypot(dy).max(1.0);
                    let p = &mut self.pads[i];
                    p.dip.1 += 7.0;
                    p.vx += dx / d * 42.0;
                    p.vy += dy / d * 42.0;
                    p.vr += if p.seed < 0.5 { 0.35 } else { -0.35 };
                    self.ring(to.0, to.1, 0.75);
                } else {
                    f.doing = Doing::Dive(0.0);
                    self.splash(to.0, to.1, 0.8, 430.0);
                }
            }
            Doing::Dive(t) => {
                // two strong kicks and gone
                let (t, f) = (t + dt, &mut self.frog);
                let v = 130.0 * (-t * 1.2).exp();
                (f.now[0], f.now[1], f.now[3]) = (x + head.cos() * v * dt, y + head.sin() * v * dt, 0.0);
                f.now[4] = 0.5 + 0.5 * (t * 7.0).cos();
                f.now[5] = smooth(0.0, 1.1, t);
                f.doing = Doing::Dive(t);
                if t > 1.1 {
                    (f.doing, f.wait) = (Doing::Away, self.rng.range(3.0, 7.0));
                }
            }
            Doing::Away => {
                if self.frog.wait > 0.0 || self.sky.snow > 0.1 {
                    return; // it sleeps in the mud all winter
                }
                self.frog.wait = 1.5;
                let Some(s) = self.next_leaf(self.w / 2.0, H / 2.0, self.w) else { return };
                let (px, py, r) = self.pads.iter().find(|p| p.seed == s).map_or((0.0, 0.0, 0.0), |p| (p.x, p.y, p.r()));
                if let Some((sx, sy)) = self.open_water(px, py, r + 60.0, r + 130.0) {
                    let a = (py - sy).atan2(px - sx);
                    let f = &mut self.frog;
                    f.now = [sx, sy, a, 0.0, 0.5, 1.0];
                    f.old = f.now;
                    (f.leaf, f.doing) = (Some(s), Doing::Rise(0.0));
                    self.ring(sx, sy, 0.3);
                }
            }
            Doing::Rise(t) => {
                let (t, f) = (t + dt, &mut self.frog);
                f.now[4] = 0.5 - 0.5 * smooth(0.6, 1.3, t);
                f.now[5] = 1.0 - smooth(0.0, 0.9, t);
                f.doing = Doing::Rise(t);
                if t > 1.5 {
                    f.calm = 25.0;
                    let leaf = f.leaf;
                    match seat {
                        Some(i) => self.jump((self.pads[i].x, self.pads[i].y), leaf),
                        None => f.doing = Doing::Dive(0.0),
                    }
                }
            }
        }
        let f = &mut self.frog;
        if f.now[2].abs() > PI {
            let a = wrap(f.now[2]) - f.now[2];
            f.now[2] += a;
            f.old[2] += a;
        }
    }

    /// off it goes; the leaf it leaves is kicked back
    fn jump(&mut self, to: P2, leaf: Option<f32>) {
        let [x, y, ..] = self.frog.now;
        let (dx, dy) = (to.0 - x, to.1 - y);
        let d = dx.hypot(dy).max(1.0);
        if let (Doing::Sit, Some(p)) = (self.frog.doing, self.pads.iter_mut().find(|p| Some(p.seed) == self.frog.leaf)) {
            p.vx -= dx / d * 38.0;
            p.vy -= dy / d * 38.0;
            p.dip.1 += 4.0;
            self.ring(x, y, 0.55);
        }
        let f = &mut self.frog;
        (f.doing, f.leaf, f.tongue) = (Doing::Hop((x, y), to, 0.0, 0.42 + d / 1000.0), leaf, None);
    }

    // ---- lily pads -------------------------------------------------------

    /// heading x, y, where its crest is along that, strength
    pub fn swell(&self) -> [f32; 4] {
        let u = clamp((self.acc - TICK - self.swell_t) / SWELL, 0.0, 1.0);
        let (c, s) = (self.swell_a.cos(), self.swell_a.sin());
        let (mid, half) = (self.w * 0.5 * c + H * 0.5 * s, (self.w * c.abs() + H * s.abs()) * 0.5 + 900.0);
        [c, s, mid + half * (u * 2.0 - 1.0), if self.swell_t < 0.0 { 1.0 } else { 0.0 }]
    }

    /// 0..1, all leaves feel it together
    pub fn gust(&self) -> f32 {
        (clamp(-self.gust_t / GUST, 0.0, 1.0) * PI).sin().powi(2)
    }

    /// slow crossing currents, always turning over; nothing collects anywhere
    fn current(&self, x: f32, y: f32) -> P2 {
        let p = |n: f32| self.season * n;
        let (a, b) = (x * 0.0026 + p(9.0), y * 0.0033 - p(7.0));
        (
            18.0 * (y * 0.0029 + p(16.0)).sin() + 15.6 * a.sin() * b.cos(),
            13.2 * (x * 0.0023 - p(11.0)).sin() - 12.2 * a.cos() * b.sin(),
        )
    }

    fn lilies(&mut self, dt: f32, wind: f32) {
        self.season = (self.season + dt * TAU / 4100.0) % TAU;
        self.wind_a = wrap(self.wind_a + (self.rng.next() - 0.5) * dt.sqrt() * 0.16);
        self.swell_t -= dt;
        if self.swell_t < -SWELL {
            (self.swell_t, self.swell_a) = (self.rng.range(35.0, 70.0), self.rng.range(-PI, PI));
        }
        let swell = self.swell();
        self.gust_t -= dt;
        if self.gust_t < -GUST {
            self.gust_t = self.rng.range(16.0, 36.0);
        }
        let sat = if self.frog.doing == Doing::Sit { self.frog.leaf } else { None };
        let push = (wind - 0.18).max(0.0) * 110.0 + self.gust() * 75.0;
        let (wx, wy) = (self.wind_a.cos() * push, self.wind_a.sin() * push);
        for i in 0..self.pads.len() {
            let (xi, yi, ri) = (self.pads[i].x, self.pads[i].y, self.pads[i].r());
            let ice = self.sky.ice(self.w, xi, yi);
            let p = &mut self.pads[i];
            if ice > -0.5 * ri && p.age < p.life {
                // caught until it melts; it does not age meanwhile
                (p.old, p.vx, p.vy, p.vr) = ((p.x, p.y, p.rot), 0.0, 0.0, 0.0);
                continue;
            }
            let ((mut fx, mut fy), mut spin) = (self.shy(xi, yi, ice, ri), 0.0);
            // bump softly, slide past, roll a little against each other
            for (j, o) in self.pads.iter().enumerate() {
                let (dx, dy, want) = (xi - o.x, yi - o.y, (ri + o.r()) * 1.04);
                let d2 = dx * dx + dy * dy;
                if j != i && d2 < want * want && o.age < o.life {
                    let d = d2.sqrt().max(1.0);
                    let (nx, ny) = (dx / d, dy / d);
                    let f = (want - d).min(60.0) * 1.5;
                    fx += nx * f;
                    fy += ny * f;
                    let p = &self.pads[i];
                    spin += ((p.vx - o.vx) * ny - (p.vy - o.vy) * nx) / ri * 0.5;
                }
            }
            // koi near the surface shove it, rings carry it outward
            for k in self.koi.iter().filter(|k| (0.0..0.5).contains(&k.now.z)) {
                let (kx, ky) = k.now.spine[2];
                let (dx, dy) = (xi - kx, yi - ky);
                let d = dx.hypot(dy).max(1.0);
                let f = smooth(ri + 45.0, ri * 0.4, d) * (1.0 - k.now.z * 1.8) * k.speed * 0.55;
                if f > 0.0 {
                    let (c, s) = (k.head.cos(), k.head.sin());
                    fx += (dx / d * 0.6 + c * 0.7) * f;
                    fy += (dy / d * 0.6 + s * 0.7) * f;
                    spin += (c * dy - s * dx) / d * f * -0.009;
                }
            }
            for r in self.rings.iter().filter(|r| r.amp > 0.5) {
                let (dx, dy) = (xi - r.x, yi - r.y);
                let d = dx.hypot(dy).max(1.0);
                let f = 95.0 * r.height() * smooth(70.0, 0.0, (d - r.age * 78.0).abs());
                fx += dx / d * f;
                fy += dy / d * f;
            }
            let lift = 110.0 * swell[3] * smooth(420.0, 0.0, (xi * swell[0] + yi * swell[1] - swell[2]).abs());
            fx += swell[0] * lift;
            fy += swell[1] * lift;
            let (cx, cy) = self.current(xi, yi);
            let turn = (self.rng.next() - 0.5) * dt.sqrt();
            let p = &mut self.pads[i];
            p.old = (p.x, p.y, p.rot);
            p.age += dt;
            let load = if sat == Some(p.seed) { 0.45 } else { 0.0 };
            p.dip.1 += ((load - p.dip.0) * 60.0 - p.dip.1 * 4.5) * dt;
            p.dip.0 += p.dip.1 * dt;
            // its own wandering course on top of current and breeze; big leaves are lazier
            p.course = wrap(p.course + turn * 0.8);
            let lazy = 1.25 - ri / 250.0;
            let (tx, ty) = ((cx + wx + p.course.cos() * 13.0) * lazy, (cy + wy + p.course.sin() * 13.0) * lazy);
            let k = 1.0 - (-dt * 0.7).exp();
            p.vx += (tx - p.vx) * k + fx * dt;
            p.vy += (ty - p.vy) * k + fy * dt;
            let v = p.vx.hypot(p.vy).max(1.0);
            let cap = (95.0 / v).min(1.0);
            p.vx *= cap;
            p.vy *= cap;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vr += ((p.course * 1.7).sin() * 0.14 - p.vr) * k + spin * dt;
            p.vr = clamp(p.vr, -0.7, 0.7);
            p.rot += p.vr * dt;
            // the pond is wider than the screen: out on one side, in on the other, unseen
            let (x, y) = ((p.x + EDGE).rem_euclid(self.w + 2.0 * EDGE) - EDGE, (p.y + EDGE).rem_euclid(H + 2.0 * EDGE) - EDGE);
            if (x - p.x).abs() + (y - p.y).abs() > 1.0 || p.rot.abs() > PI {
                p.rot = wrap(p.rot);
                (p.x, p.y) = (x, y);
                p.old = (x, y, p.rot);
            }
        }
        let mut shed: Option<(P2, f32, f32)> = None;
        for p in self.pads.iter_mut() {
            let (x, y, rot, r) = (p.x, p.y, p.rot, p.r());
            if let Some(f) = p.flower.as_mut() {
                let at = flower_at(x, y, rot, r, f);
                f.age += dt * (1.0 + 9.0 * self.sky.snow);
                let k = ((f.age / f.life - 0.82) / 0.17 * 6.0) as i32;
                if k > f.shed as i32 && f.shed < 6 {
                    f.shed += 1;
                    shed = Some((at, f.hue, f.size));
                }
                if f.age >= f.life {
                    p.flower = None;
                }
            }
        }
        if let Some(((x, y), hue, size)) = shed {
            let (a, d) = (self.rng.range(0.0, TAU), self.rng.range(0.5, 1.3) * size);
            self.drop_bit(BitKind::Petal, x + a.cos() * d, y + a.sin() * d, hue, size * 0.36);
        }
        self.pads.retain(|p| p.age < p.life + SINK);
        self.spawn_t -= dt;
        if self.spawn_t <= 0.0 {
            self.spawn_t = self.rng.range(4.0, 9.0);
            self.spread();
            self.bloom();
        }
    }

    /// share of the pond the living pads will cover once grown
    fn promised(&self) -> f32 {
        let a: f32 = self.pads.iter().filter(|p| p.age < p.life).map(|p| PI * p.rmax * p.rmax).sum();
        a / ((self.w + 2.0 * EDGE) * (H + 2.0 * EDGE))
    }

    /// one runner puts up a new leaf, if the pond has room for it
    fn spread(&mut self) {
        let want = 0.150 + 0.035 * self.season.sin();
        if self.promised() > want || self.pads.len() >= MAX_PADS {
            return;
        }
        let rmax = if self.rng.chance(0.3) { self.rng.range(38.0, 62.0) } else { self.rng.range(68.0, 112.0) };
        let mut spot = None;
        for _ in 0..14 {
            let n = self.pads.len();
            let (x, y) = if n > 0 && self.rng.chance(0.6) {
                let p = &self.pads[(self.rng.next() * n as f32) as usize % n];
                let (d, a) = ((p.rmax + rmax) * self.rng.range(1.0, 1.3), self.rng.range(0.0, TAU));
                (p.x + a.cos() * d, p.y + a.sin() * d)
            } else {
                (self.rng.range(-EDGE, self.w + EDGE), self.rng.range(-EDGE, H + EDGE))
            };
            if self.pads.iter().all(|p| (p.x - x).hypot(p.y - y) > p.rmax + rmax) && self.sky.ice(self.w, x, y) < -rmax {
                spot = Some((x, y));
                break;
            }
        }
        let Some((x, y)) = spot else { return };
        let r = &mut self.rng;
        let rot = r.range(-PI, PI);
        self.pads.push(Pad {
            x,
            y,
            rot,
            old: (x, y, rot),
            vx: 0.0,
            vy: 0.0,
            vr: 0.0,
            course: r.range(-PI, PI),
            rmax,
            age: 0.0,
            life: r.range(620.0, 1500.0),
            seed: r.next(),
            flower: None,
            dip: (0.0, 0.0),
        });
    }

    fn bloom(&mut self) {
        let n = self.pads.iter().filter(|p| p.flower.is_some()).count();
        if n >= 6 || self.sky.snow + self.sky.autumn > 0.1 || !self.rng.chance(0.30 / (1.0 + n as f32 * n as f32 * 0.6)) {
            return;
        }
        let life = self.rng.range(260.0, 430.0);
        let ok: Vec<usize> = (0..self.pads.len())
            .filter(|&i| {
                let p = &self.pads[i];
                let far = self.pads.iter().all(|o| o.flower.is_none() || (o.x - p.x).hypot(o.y - p.y) > 230.0);
                p.flower.is_none() && Some(p.seed) != self.frog.leaf && p.rmax > 72.0 && p.age > p.life * 0.25 && p.life - p.age > life + 10.0 && far
            })
            .collect();
        if ok.is_empty() {
            return;
        }
        let i = *self.rng.pick(&ok);
        let r = &mut self.rng;
        let f = Flower { age: 0.0, life, hue: r.next(), ang: r.range(0.9, 5.4), size: r.range(46.0, 62.0), seed: r.next(), shed: 0 };
        self.pads[i].flower = Some(f);
    }

    // ---- seeds and petals ------------------------------------------------

    fn drop_bit(&mut self, kind: BitKind, x: f32, y: f32, hue: f32, size: f32) {
        if self.bits.len() >= MAX_BITS || (kind == BitKind::Seed && self.sky.ice(self.w, x, y) > -20.0) {
            return;
        }
        let r = &mut self.rng;
        let v = (r.range(-3.0, 3.0), r.range(-3.0, 3.0));
        let (rot, life) = (r.range(-PI, PI), if kind == BitKind::Seed { 45.0 } else { r.range(90.0, 200.0) });
        self.bits.push(Bit { kind, x, y, old: (x, y), rot, age: 0.0, life, hue, size, v });
        self.ring(x, y, if kind == BitKind::Seed { 0.35 } else { 0.16 });
    }

    fn floating(&mut self, dt: f32, wind: f32) {
        self.seed_t -= dt;
        if self.seed_t <= 0.0 {
            // a few seeds fall close together from the trees above
            if self.rng.chance(0.45) {
                self.seed_t = self.rng.range(0.4, 1.6);
            } else {
                self.seed_t = self.rng.range(9.0, 24.0);
            }
            let n = self.bits.iter().filter(|b| b.kind == BitKind::Seed).count();
            let (x, y) = match self.bits.iter().rev().find(|b| b.kind == BitKind::Seed && b.age < 3.0) {
                Some(b) => (b.x + self.rng.range(-170.0, 170.0), b.y + self.rng.range(-170.0, 170.0)),
                None => (self.w * self.rng.range(0.08, 0.92), H * self.rng.range(0.1, 0.9)),
            };
            let dry = self.pads.iter().any(|p| (p.x - x).hypot(p.y - y) < p.r() + 14.0);
            if n < 6 && !dry && x > 60.0 && x < self.w - 60.0 && y > 60.0 && y < H - 60.0 {
                let (hue, size) = (self.rng.next(), self.rng.range(7.0, 10.0));
                self.drop_bit(BitKind::Seed, x, y, hue, size);
            }
        }
        // blossom in spring, red leaves in autumn
        let fall = self.sky.spring * 0.55 + self.sky.autumn * (1.0 - self.sky.snow) * 0.8;
        if self.rng.chance(fall * dt) {
            let (x, y) = (self.w * self.rng.next(), H * self.rng.next());
            let red = self.sky.autumn > 0.0;
            let (hue, size) = if red { (self.rng.next(), self.rng.range(17.0, 25.0)) } else { (0.6, self.rng.range(9.0, 13.0)) };
            self.drop_bit(if red { BitKind::Leaf } else { BitKind::Petal }, x, y, hue, size);
        }
        // now and then a whole handful: everyone comes
        self.feast_t -= dt;
        if self.feast_t <= 0.0 {
            self.feast_t = self.rng.range(50.0, 95.0);
            let (x, y) = (self.w * self.rng.range(0.25, 0.75), H * self.rng.range(0.28, 0.72));
            for _ in 0..9 {
                let (a, d) = (self.rng.range(0.0, TAU), 250.0 * self.rng.next().sqrt());
                let size = self.rng.range(7.0, 10.0);
                self.drop_bit(BitKind::Seed, x + a.cos() * d, y + a.sin() * d, 0.0, size);
            }
        }
        let push = (wind - 0.16) * 80.0 + self.gust() * 75.0;
        let (wx, wy) = (self.wind_a.cos() * push, self.wind_a.sin() * push);
        let mut bits = std::mem::take(&mut self.bits);
        for b in bits.iter_mut() {
            b.old = (b.x, b.y);
            b.age += dt;
            if self.sky.ice(self.w, b.x, b.y) > -b.size {
                continue;
            }
            let (vx, vy) = self.current(b.x, b.y);
            let (vx, vy) = (vx * 0.9 + wx, vy * 0.9 + wy);
            let (mut dx, mut dy) = (vx + b.v.0, vy + b.v.1);
            // slide around the pads
            for p in &self.pads {
                let (ex, ey, r) = (b.x - p.x, b.y - p.y, p.r() + b.size);
                let d2 = ex * ex + ey * ey;
                if d2 < r * r && b.age > 1.0 && p.age < p.life {
                    let d = d2.sqrt().max(1.0);
                    dx += ex / d * 45.0;
                    dy += ey / d * 45.0;
                }
            }
            b.x += dx * dt;
            b.y += dy * dt;
            b.rot = wrap(b.rot + 0.05 * dt);
        }
        bits.retain(|b| b.age < b.life);
        self.bits = bits;
    }

    // ---- koi -------------------------------------------------------------

    fn swim(&mut self, dt: f32) {
        let sky = self.sky;
        for s in self.schools.iter_mut() {
            s.t -= dt;
            if s.t <= 0.0 {
                let r = &mut self.rng;
                *s = School { x: self.w * r.range(0.08, 0.92), y: H * r.range(0.1, 0.9), t: r.range(10.0, 28.0) };
            }
        }
        // seeds: the two nearest koi go for each
        let mut goal: [Option<(f32, usize)>; KOI] = [None; KOI];
        for (bi, b) in self.bits.iter().enumerate().filter(|(_, b)| b.kind == BitKind::Seed && b.age > 1.2) {
            let mut near = [(1e9f32, usize::MAX); 2];
            for (i, f) in self.koi.iter().enumerate() {
                let (hx, hy) = f.now.spine[0];
                let d = (hx - b.x).hypot(hy - b.y);
                let off = wrap((b.y - hy).atan2(b.x - hx) - f.head).abs();
                let cost = d + off * 110.0;
                if d < 1000.0 && cost < near[0].0 {
                    near = [(cost, i), near[0]];
                } else if d < 1000.0 && cost < near[1].0 {
                    near[1] = (cost, i);
                }
            }
            for (cost, i) in near {
                if i < KOI && goal[i].is_none_or(|g| cost < g.0) {
                    goal[i] = Some((cost, bi));
                }
            }
        }
        // one old koi gone in the deep, one young hatched there, marked like its parents
        if let Some(i) = self.koi.iter().position(|k| k.now.z > 1.55) {
            let r = &mut self.rng;
            let (a, b) = ((r.next() * KOI as f32) as usize, (r.next() * KOI as f32) as usize);
            let (a, b) = ((self.koi[a].kind, self.koi[a].seed), (self.koi[b].kind, self.koi[b].seed));
            let seed = ((a.1.0 + b.1.0) * 0.5 + r.range(-0.1, 0.1), (a.1.1 + b.1.1) * 0.5 + r.range(-0.1, 0.1));
            // white with red meets one with black: a child with all three
            let kind = match (a.0.min(b.0), a.0.max(b.0)) {
                (0, 2) => 1,
                (3, 8) => 7,
                (4, 8) => 0,
                _ if r.chance(0.12) => KINDS[(r.next() * KOI as f32) as usize],
                _ => if r.chance(0.5) { a.0 } else { b.0 },
            };
            let k = &mut self.koi[i];
            (k.kind, k.seed, k.age, k.full) = (kind, seed, 0.0, r.range(185.0, 320.0));
            (k.life, k.z_goal, k.z_t) = (r.range(1000.0, 1500.0), 0.35, 25.0);
        }
        // two koi chase each other for a few seconds
        self.chase_t -= dt;
        if self.chase_t < -6.5 {
            self.chase_t = self.rng.range(10.0, 26.0);
            self.chase.0 = (self.rng.next() * KOI as f32) as usize;
        } else if self.chase_t >= 0.0 {
            // the nearest one will be the hunter
            let p = self.koi[self.chase.0].now.spine[SPINE - 1];
            let gap = |i: usize| (self.koi[i].now.spine[0].0 - p.0).hypot(self.koi[i].now.spine[0].1 - p.1);
            self.chase.1 = (0..KOI).filter(|&i| i != self.chase.0).min_by(|&a, &b| gap(a).total_cmp(&gap(b))).unwrap_or(0);
        }
        let chase = self.chase_t < 0.0;
        let (hunted, hunter) = self.chase;
        let prey = self.koi[hunted].now.spine[SPINE - 1];
        // groups join into one, or break up
        self.mix_t -= dt;
        if self.mix_t <= 0.0 {
            self.mix_t = self.rng.range(18.0, 40.0);
            let one = self.rng.chance(0.4).then(|| (self.rng.next() * SCHOOLS as f32) as usize);
            for k in self.koi.iter_mut() {
                k.school = one.unwrap_or((self.rng.next() * SCHOOLS as f32) as usize);
            }
        }
        // now and then one leaps out of the water
        self.leap_t -= dt;
        if self.leap_t <= 0.0 {
            let w = self.w;
            let ok = |k: &Koi| {
                let (x, y) = k.now.spine[0];
                let (ex, ey) = (x + k.head.cos() * 500.0, y + k.head.sin() * 500.0);
                k.now.z < 0.6 && x > 200.0 && x < w - 200.0 && y > 200.0 && y < H - 200.0 && ex > 100.0 && ex < w - 100.0 && ey > 100.0 && ey < H - 100.0
            };
            if let Some(i) = (0..KOI).map(|i| (i + self.t as usize) % KOI).find(|&i| ok(&self.koi[i])) {
                self.koi[i].leap = Leap::Run(5.0);
                self.leap_t = 6.0; // if this one finds no room, another tries
            }
        }
        // middle of each body and its heading, as the others see it
        let seen: [(f32, f32, f32, f32); KOI] = std::array::from_fn(|i| {
            let f = &self.koi[i];
            (f.now.spine[5].0, f.now.spine[5].1, f.head, f.now.z)
        });
        let team: [usize; KOI] = std::array::from_fn(|i| self.koi[i].school);
        let mut splash: [Option<(f32, f32, f32)>; KOI] = [None; KOI];
        let mut eaten: [Option<usize>; KOI] = [None; KOI];
        let mut big: Vec<(P2, f32)> = Vec::new();
        let w = self.w;
        for (i, f) in self.koi.iter_mut().enumerate() {
            let rng = &mut self.rng;
            f.old = f.now;
            f.age += dt;
            f.len = f.full * (0.34 + 0.66 * smooth(0.0, 240.0, f.age));
            let (hx, hy) = f.now.spine[0];
            let (mx, my, _, z) = seen[i];
            f.wander = clamp(f.wander + (rng.next() - 0.5) * 2.2 * dt.sqrt() - f.wander * dt * 0.35, -1.3, 1.3);
            let (mut dx, mut dy) = ((f.head + f.wander * 0.8).cos(), (f.head + f.wander * 0.8).sin());
            let s = &self.schools[f.school];
            let (sx, sy) = (s.x - hx, s.y - hy);
            let sd = sx.hypot(sy).max(1.0);
            let pull = 0.95 * smooth(150.0, 700.0, sd);
            dx += sx / sd * pull;
            dy += sy / sd * pull;
            for (j, o) in seen.iter().enumerate() {
                if j == i {
                    continue;
                }
                let (ex, ey) = (mx - o.0, my - o.1);
                let d = ex.hypot(ey).max(1.0);
                let room = 0.62 * f.len + 60.0;
                if d < room {
                    let k = 1.9 * (1.0 - d / room) * (1.0 - 0.6 * smooth(0.1, 0.5, (z - o.3).abs()));
                    dx += ex / d * k;
                    dy += ey / d * k;
                } else if d < 430.0 && team[i] == team[j] {
                    dx += o.2.cos() * 0.2;
                    dy += o.2.sin() * 0.2;
                }
            }
            // the pond goes on a little past the screen, then turns them back
            let edge = |v: f32, hi: f32| smooth(40.0, -140.0, v) - smooth(hi - 40.0, hi + 140.0, v);
            dx += edge(hx, w) * 2.6;
            dy += edge(hy, H) * 2.6;

            let mut fast = f.pace;
            let mut turn_max = 0.6;
            f.flee.0 = (f.flee.0 - dt).max(0.0);
            f.dart = (f.dart - dt).max(0.0);
            if f.dart == 0.0 && rng.chance(dt / 13.0) {
                // a sudden dart off to one side
                f.dart = rng.range(0.8, 1.8);
                f.wander = if rng.chance(0.5) { 1.3 } else { -1.3 };
            }
            f.rise = (f.rise - dt).max(0.0);
            f.z_t -= dt;
            if f.z_t <= 0.0 {
                f.z_t = rng.range(8.0, 30.0);
                f.pace = rng.range(0.55, 1.75);
                f.z_goal = if rng.chance(0.25) { rng.range(0.12, 0.25) } else { rng.range(0.3, 0.85) };
                if rng.chance(0.07) {
                    f.rise = 4.0; // up for a breath
                }
            }
            let mut z_goal = if f.rise > 0.0 { 0.0 } else { f.z_goal };
            if let Leap::Air(_) = f.leap {
                (dx, dy) = (f.head.cos(), f.head.sin());
            } else if let Leap::Run(left) = f.leap {
                (dx, dy, fast, z_goal) = (dx * 0.4 + f.head.cos(), dy * 0.4 + f.head.sin(), 3.0, -0.5);
                f.leap = if left > dt { Leap::Run(left - dt) } else { Leap::No };
                // only from open water into open water
                let (c, s) = (f.head.cos(), f.head.sin());
                let open = |d: f32| self.pads.iter().all(|p| (p.x - hx - c * d).hypot(p.y - hy - s * d) > p.r() + 60.0);
                // it flies in a bow, which ends about half a radian to the side
                let (c, s) = { let a = f.head + if f.seed.0 < 0.5 { 0.5 } else { -0.5 }; (a.cos(), a.sin()) };
                let (ex, ey) = (hx + c * LEAP_V * AIR, hy + s * LEAP_V * AIR);
                let thaw = sky.ice(w, hx, hy).max(sky.ice(w, ex, ey)) < -70.0;
                if thaw && z < 0.04 && f.speed > 120.0 && ex > 60.0 && ex < w - 60.0 && ey > 60.0 && ey < H - 60.0 && open(-f.len * 0.4) && open(LEAP_V * AIR) {
                    f.leap = Leap::Air(0.0);
                    self.leap_t = rng.range(40.0, 80.0);
                    big.push(((hx, hy), 0.8));
                }
            } else if f.flee.0 > 0.0 {
                let (ex, ey) = (hx - f.flee.1.0, hy - f.flee.1.1);
                let d = ex.hypot(ey).max(1.0);
                (dx, dy) = (dx * 0.5 + ex / d * 3.0, dy * 0.5 + ey / d * 3.0);
                (fast, turn_max, z_goal) = (3.6, 2.4, 0.6);
            } else if let Some((_, bi)) = goal[i] {
                let b = &self.bits[bi];
                let (ex, ey) = (b.x - hx, b.y - hy);
                let d = ex.hypot(ey).max(1.0);
                dx = dx * 0.25 + ex / d * 3.0;
                dy = dy * 0.25 + ey / d * 3.0;
                let off = wrap(ey.atan2(ex) - f.head).abs();
                fast = lerp(0.55, 1.9, smooth(1.6, 0.3, off)) * lerp(0.6, 1.0, smooth(30.0, 200.0, d));
                turn_max = 1.0;
                z_goal = 0.6 * smooth(60.0, 420.0, d) * f.z_goal;
                if d < 17.0 && z < 0.16 {
                    eaten[i] = Some(bi);
                    splash[i] = Some((hx, hy, 1.0));
                    f.z_goal = rng.range(0.4, 0.8);
                    f.z_t = rng.range(8.0, 20.0);
                    f.push = true;
                    f.push_t = 0.8;
                }
            } else if chase && (i == hunted || i == hunter) {
                (fast, turn_max, z_goal) = (if i == hunted { 3.1 } else { 3.3 }, 1.5, 0.15);
                if i == hunted {
                    // jinks to shake it off
                    let a = f.head + 1.2 * (self.chase_t * 2.1).sin();
                    dx += a.cos() * 1.5;
                    dy += a.sin() * 1.5;
                }
                if i == hunter {
                    let (ex, ey) = (prey.0 - hx, prey.1 - hy);
                    let d = ex.hypot(ey).max(1.0);
                    dx += ex / d * 2.5;
                    dy += ey / d * 2.5;
                }
            } else if f.dart > 0.0 {
                (fast, turn_max) = (3.0, 1.9);
            } else if f.rise > 0.0 && z < 0.06 {
                splash[i] = Some((hx, hy, 0.7));
                f.rise = 0.0;
                f.z_goal = rng.range(0.35, 0.8);
            }

            // stroke and glide
            f.push_t -= dt;
            if f.push_t <= 0.0 {
                f.push = !f.push;
                f.push_t = if f.push { rng.range(1.2, 3.2) } else { rng.range(1.5, 4.5) };
            }
            let want = f.cruise * fast * (1.0 - 0.35 * self.sky.snow) * if f.push || fast > 1.2 { 1.35 } else { 0.55 };
            f.speed += (want - f.speed) * dt * if want > f.speed { if fast > 2.0 { 2.4 } else { 1.1 } } else { 0.5 };
            let diff = wrap(dy.atan2(dx) - f.head);
            let tw = clamp(diff * 1.2, -turn_max, turn_max);
            f.turn += (tw - f.turn) * dt * if turn_max > 1.0 { 3.4 } else { 1.7 };
            f.head = wrap(f.head + f.turn * dt);

            let n = &mut f.now;
            if f.age > f.life {
                z_goal = 1.8; // old and tired: down into the dark
            }
            n.z = (n.z + clamp((z_goal - n.z) * 0.55, -0.28, 0.16) * dt).max(0.0);
            if let Leap::Air(t) = f.leap {
                let t = t + dt;
                f.leap = Leap::Air(t);
                // bent like a bow, dripping on the way
                (f.speed, f.turn) = (f.speed + (LEAP_V - f.speed) * dt * 12.0, if f.seed.0 < 0.5 { 1.1 } else { -1.1 });
                if (t * 4.0).fract() < 4.0 * dt {
                    splash[i] = Some((n.spine[12].0, n.spine[12].1, 0.3));
                }
                n.z = -(4.0 * t / AIR * (1.0 - t / AIR)).max(0.0);
                if t >= AIR {
                    (f.leap, f.speed) = (Leap::No, 150.0);
                    (f.z_goal, f.z_t) = (0.75, 12.0);
                    big.push(((hx, hy), 1.1));
                }
            }
            let effort = if f.push || fast > 1.2 { 1.0 } else { 0.28 };
            let amp = clamp(effort * (0.45 + 0.4 * fast) + f.turn.abs() * 0.5, 0.2, 1.25);
            n.amp += (amp - n.amp) * dt * 1.6;
            let dp = TAU * (0.22 + 1.45 * f.speed / f.len) * dt;
            n.phase += dp;
            if n.phase > TAU {
                n.phase -= TAU;
                f.old.phase -= TAU;
            }
            // fins: out when gliding or turning, sculling a little
            f.scull = (f.scull + dt * (1.6 + 1.8 * (1.0 - effort))) % TAU;
            let open = 0.62 + 0.42 * (1.0 - effort) + 0.10 * f.scull.sin();
            let goal_f = (open - f.turn * 0.5, open + f.turn * 0.5);
            n.fins.0 += (goal_f.0 - n.fins.0) * dt * 2.5;
            n.fins.1 += (goal_f.1 - n.fins.1) * dt * 2.5;

            // the head leads, the back follows and slowly straightens
            let seg = f.len / (SPINE - 1) as f32;
            n.spine[0] = (hx + f.head.cos() * f.speed * dt, hy + f.head.sin() * f.speed * dt);
            let mut dir = f.head + PI;
            for k in 1..SPINE {
                let (a, b) = (n.spine[k - 1], n.spine[k]);
                let raw = (b.1 - a.1).atan2(b.0 - a.0);
                let bend = clamp(wrap(raw - dir) * (1.0 - 0.25 * dt), -0.16, 0.16);
                dir += if k < 4 { bend * 0.6 } else { bend };
                n.spine[k] = (a.0 + dir.cos() * seg, a.1 + dir.sin() * seg);
            }
            // a back breaking the surface leaves small rings
            f.wake -= dt;
            if (0.0..0.10).contains(&n.z) && f.wake <= 0.0 && splash[i].is_none() {
                f.wake = 0.9;
                splash[i] = Some((hx, hy, 0.16));
            }
        }
        for (x, y, a) in splash.into_iter().flatten() {
            if a > 0.6 {
                self.splash(x, y, a * 0.6, 0.0);
            } else {
                self.ring(x, y, a);
            }
        }
        for ((x, y), a) in big {
            self.splash(x, y, a, if a > 1.0 { 330.0 } else { 0.0 });
        }
        let mut gone: Vec<usize> = eaten.into_iter().flatten().collect();
        gone.sort_unstable();
        gone.dedup();
        for i in gone.into_iter().rev() {
            self.bits.swap_remove(i);
        }
    }
}

/// where a pad's flower sits
pub fn flower_at(x: f32, y: f32, rot: f32, r: f32, f: &Flower) -> P2 {
    let a = rot + f.ang;
    (x + a.cos() * r * 0.62, y + a.sin() * r * 0.62)
}
