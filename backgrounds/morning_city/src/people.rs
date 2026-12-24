//! The people on the promenade.
//! Owned and drawn by promenade.rs (it calls step + draw at the right depth).
//!
//! Walkers (suits, trench coats, dresses, hoodies/tees, puffers, students), late
//! runners, dog walkers (pDog), cyclists; vending machine visits, leaning on the
//! railing, chats, waves, sips, watch checks, photos. Off-screen agents respawn
//! after a delay with a fresh random look (style seed).

use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use femtovg::{Color, ImageFlags, ImageId, LineCap, LineJoin, Paint, Path, PixelFormat, RenderTarget};

use super::util::{paint_into, Cv, Rng};
use super::Env;

#[derive(Clone, Copy, PartialEq, Eq)]
enum St {
    Walk,
    ToVend,
    Buy,
    Lean,
    Chat,
    Off,
    Watch,
    Photo,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Act {
    None,
    Sip,
    Wave,
}

/// Look derived from the style seed (Person.qml "cast" block), rebuilt on respawn.
#[derive(Clone)]
struct Look {
    outfit: u32,
    hoodie: bool,
    scarf: bool,
    cap: bool,
    accent: Color,
    top: Color,
    leg: Color,
    skirt: Color,
    has_skirt: bool,
    skirt_len: f32,
    skin: Color,
    hair: Color,
    hair_style: u32,
    shoe: Color,
    torso_w: f32,
    torso_bot: f32,
    arm_k: f32,
    bike_pack: bool,
    helmet: Color,
}

fn hh(style: u32, k: u32) -> u32 {
    let mut x = style ^ (k + 1).wrapping_mul(0x9e37_79b1);
    x = (x ^ (x >> 16)).wrapping_mul(0x045d_9f3b);
    x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    x ^ (x >> 16)
}

impl Look {
    fn new(style: u32) -> Self {
        let h = |k: u32| hh(style, k);
        let pick = |arr: &[&str], k: u32| Color::hex(arr[(h(k + 10) % arr.len() as u32) as usize]);
        let accent = Color::hex(["#ff6fb5", "#6fe0ff", "#c38bff", "#ffd36f", "#ff8f8f", "#8fffc8"][(h(22) % 6) as usize]);
        let outfit = h(0) % 6;
        let fem = outfit == 2 || (outfit == 5 && h(20) % 2 == 0);
        let hoodie = outfit == 3 && h(26) % 2 == 0;
        let scarf = outfit == 1 || outfit == 4 || (outfit != 2 && h(23) % 4 == 0);
        let cap = outfit == 3 && h(24) % 3 == 0;
        let top = match outfit {
            0 => pick(&["#2a3366", "#33305f", "#243b66", "#3b2e5e", "#2d3a5c"], 0),
            1 => pick(&["#a496c4", "#b4a2b0", "#97a5cc", "#bfa9b8", "#9aa8b8"], 1),
            2 => pick(&["#8f7fd0", "#c49ad8", "#7f9ad0", "#c9a8b8", "#9a8fd8"], 2),
            3 => pick(&["#2f8da6", "#d0679f", "#7a6ad0", "#3a9a9a", "#5470c8"], 3),
            4 => pick(&["#6a4fb0", "#2f9aa8", "#c7609c", "#4f64c4", "#7e58b8"], 4),
            _ => pick(&["#2b3a7a", "#3e2f6e", "#25507a", "#35306a"], 5),
        };
        let leg = if outfit == 3 {
            pick(&["#3a5fa8", "#324f90", "#44649e", "#2c4682"], 6)
        } else if fem && outfit != 5 {
            pick(&["#2b2450", "#251f4a", "#2f2a58"], 6)
        } else {
            pick(&["#1b2150", "#232a5c", "#2b2455", "#1f2a52"], 6)
        };
        let skirt = match outfit {
            1 => top,
            2 => pick(&["#6b3f8f", "#2f7a8c", "#5a3d8f", "#8a3f7a", "#33508f"], 7),
            _ => pick(&["#5b2f70", "#2a3f7a", "#6a3560", "#3a3a80"], 7),
        };
        let has_skirt = outfit == 1 || outfit == 2 || (outfit == 5 && h(20) % 2 == 0);
        let skirt_len = (match outfit {
            1 => 0.31,
            2 => 0.44,
            _ => 0.38,
        }) - 0.02 * (h(25) % 3) as f32;
        let skin = pick(&["#d4a3b8", "#b9849f", "#9c7396", "#c49aa8"], 8);
        // last three: blonde
        let hair = pick(&["#141838", "#2a1f45", "#3a2236", "#1d3a50", "#2c2238", "#e8c97a", "#f2dc9a", "#d9b26a"], 9);
        // 0 short, 1 long, 2 bun, 3 ponytail
        const HS: [[u32; 4]; 6] = [[0, 0, 0, 3], [0, 1, 1, 2], [1, 2, 1, 2], [0, 3, 0, 2], [1, 0, 3, 0], [3, 1, 3, 2]];
        let hair_style = HS[outfit as usize][(h(21) % 4) as usize];
        let shoe = if outfit == 3 { accent } else { Color::hex(INK) };
        let torso_w = match outfit {
            4 => 0.29,
            3 if hoodie => 0.26,
            1 => 0.25,
            _ => 0.24,
        };
        let torso_bot = match outfit {
            4 => 0.1,
            3 => 0.08,
            _ => 0.05,
        };
        let arm_k = if outfit == 4 {
            1.3
        } else if hoodie {
            1.12
        } else {
            1.0
        };
        Look {
            outfit,
            hoodie,
            scarf,
            cap,
            accent,
            top,
            leg,
            skirt,
            has_skirt,
            skirt_len,
            skin,
            hair,
            hair_style,
            shoe,
            torso_w,
            torso_bot,
            arm_k,
            bike_pack: h(27) % 2 == 0,
            helmet: Color::hex(if h(28) % 2 != 0 { "#6fe0ff" } else { "#ff6fb5" }),
        }
    }
}

const INK: &str = "#161b46";
const RIM: &str = "#ff92cc";

#[derive(Clone)]
struct Agent {
    id: usize,
    /// style seed of the look (sprite atlas key)
    style: u32,
    /// drawing into the sprite atlas: skip the live parts (cyclist rear blink)
    bake: bool,
    cyclist: bool,
    dir: f32,
    lane: f32,
    speed: f32,
    x: f32,
    state: St,
    timer: f32,
    drink: bool,
    decided: bool,
    chat_cd: f32,
    lean_cd: f32,
    phase: f32,
    face: f32,
    tint: u32,
    run: bool,
    dog: bool,
    act: Act,
    act_t: f32,
    st: f32,
    ps: St,
    flash: f32,
    shot: f32,
    look: Look,
}

fn new_agent(r: &mut Rng, p_dog: f32, id: usize, cyclist: bool, inside: bool) -> Agent {
    let dir = if r.next_f64() < 0.5 { -1.0 } else { 1.0 };
    let lane = if cyclist { 0.85 + r.next() * 0.15 } else { r.next() };
    let speed = if cyclist { 0.06 + r.next() * 0.02 } else { 0.011 + r.next() * 0.007 };
    let lean_cd = 3.0 + r.next() * 8.0;
    let phase = r.next() * std::f32::consts::TAU;
    let tint = (r.next_f64() * 5.0).floor() as u32;
    let style = (r.next_f64() * 1e9).floor() as u32;
    let mut a = Agent {
        id,
        style,
        bake: false,
        cyclist,
        dir,
        lane,
        speed,
        x: 0.0,
        state: St::Walk,
        timer: 0.0,
        drink: false,
        decided: false,
        chat_cd: 0.0,
        lean_cd,
        phase,
        face: dir,
        tint,
        run: false,
        dog: false,
        act: Act::None,
        act_t: 0.0,
        st: 0.0,
        ps: St::Walk,
        flash: 0.0,
        shot: 0.0,
        look: Look::new(style),
    };
    if !cyclist {
        a.dog = r.next() < p_dog;
        if !a.dog && r.next() < 0.1 {
            a.run = true; // late commuter
            a.speed *= 2.4;
        }
    }
    a.x = if inside { 0.05 + r.next() * 0.9 } else if a.dir > 0.0 { -0.04 } else { 1.04 };
    a
}

pub struct People {
    rng: Rng,
    vend_x: f32,
    vend_busy: i64,
    p_dog: f32,
    agents: Vec<Agent>,
    order: Vec<usize>,
    /// a "vend" event happened in the last step (promenade flashes the machine)
    vended: bool,
    /// per agent: walk-cycle sprite atlas (None while off screen)
    atlas: Vec<Option<Atlas>>,
    /// per agent: last standing pose (lean, chat, buy, watch, photo), re-baked only
    /// when its pose key changes (see `pose_key`)
    pose: Vec<Option<PoseImg>>,
    /// atlas images of agents that left, kept for the next new atlas (creating a
    /// large image costs about a millisecond)
    pool: Vec<(ImageId, u32, u32)>,
}

/// at most this many spare atlas images
const POOL_MAX: usize = 2;

/// One standing pose of one agent, baked into its own image.
struct PoseImg {
    img: ImageId,
    key: (u8, u8, u32, u32),
    cw: f32,
    ch: f32,
    ox: f32,
    oy: f32,
}

/// cell box of a standing pose (arms up, phone glow): a bit larger than a walk cell
const POSE_BOX: (f32, f32, f32, f32) = (-0.62, -1.32, 0.62, 0.08);

/// Standing agents move only through the state time `st` (idle bob, head, talking
/// arms, waves), so they are baked at `st` rounded down to a step and re-baked when
/// the step changes: 6 Hz for the slow idle motion (under 1 px per step), 30 Hz for
/// talking and waving. None = draw live (dogs, cyclists, camera flash, walking).
fn pose_key(a: &Agent, h: f32) -> Option<((u8, u8, u32, u32), f32)> {
    let still = matches!(a.state, St::Lean | St::Chat | St::Buy | St::Watch | St::Photo);
    if !still || a.dog || a.cyclist || a.flash > 0.01 {
        return None;
    }
    let fast = a.act == Act::Wave || (a.state == St::Chat && (((a.st / 1.8).floor() as i64 + a.id as i64) % 2 == 0));
    let rate = if fast { 30.0 } else { 6.0 };
    let step = (a.st * rate).floor();
    Some(((a.state as u8, a.act as u8, step as u32, h.to_bits()), step / rate))
}

/// Walk-cycle frames per atlas. Walkers advance about 0.2 rad of phase per 30 fps
/// tick and runners/cyclists 0.3-0.45, so 16 frames (0.39 rad) is one frame change
/// every 1-2 ticks.
const FRAMES: u32 = 24;
const COLS: u32 = 6;

/// One agent's look baked at FRAMES walk-cycle phases (cells of a grid), filled
/// lazily the first time a frame is needed; rebuilt when the key changes.
struct Atlas {
    img: ImageId,
    key: (u32, u32, bool, bool, bool),
    /// image size (a pooled image can be a bit larger than the grid)
    iw: f32,
    ih: f32,
    cw: f32,
    ch: f32,
    /// feet origin inside a cell (integer pixels)
    ox: f32,
    oy: f32,
    done: u32,
}

/// cell box around the feet origin, in units of the person height h. Walkers' boxes are
/// their ink over all looks and phases (runners reach -0.40..0.38 x -1.15..0.025, walkers
/// -0.28..0.28, or ..0.34 with a phone) plus a little; widen them if `draw_walker` grows
fn cell_box(cyclist: bool, run: bool, phone: bool) -> (f32, f32, f32, f32) {
    if cyclist {
        (-0.56, -1.16, 0.56, 0.05)
    } else if run {
        (-0.41, -1.16, 0.40, 0.035)
    } else {
        (-0.29, -1.16, if phone { 0.35 } else { 0.29 }, 0.035)
    }
}

/// walking poses depend only on the phase (plus the atlas key): sprite them.
/// Dogs (tail wags on state time), errands, chats, sips, waves are drawn live.
/// Walking to the vending machine is the same pose (minus the phone) once the
/// agent has reached the back lane (before that its size changes every tick).
fn cacheable(a: &Agent) -> bool {
    (a.state == St::Walk || (a.state == St::ToVend && a.lane <= 0.0)) && a.act == Act::None && !a.dog && a.flash <= 0.01
}

// sim.js createCrowd defaults
const P_VEND: f32 = 0.5;
const P_LEAN: f32 = 0.035;
const P_CHAT: f32 = 0.5;
const P_PHOTO: f32 = 0.01;
const P_WATCH: f32 = 0.012;
const P_SIP: f32 = 0.08;

impl People {
    /// QML: Sim.createCrowd({ seed, n, vendX, cyclists, pDog: 0.05 })
    pub fn new(seed: u32, n: usize, vend_x: f32, cyclists: usize) -> Self {
        let p_dog = 0.05;
        let mut rng = Rng::new(seed);
        let agents = (0..n).map(|i| new_agent(&mut rng, p_dog, i, i + cyclists >= n, true)).collect();
        let atlas = (0..n).map(|_| None).collect();
        let pose = (0..n).map(|_| None).collect();
        People { rng, vend_x, vend_busy: -1, p_dog, agents, order: Vec::with_capacity(n), vended: false, atlas, pose, pool: vec![] }
    }

    /// true when someone finished buying at the vending machine during the last step
    pub fn vended(&self) -> bool {
        self.vended
    }

    pub fn step(&mut self, _env: &Env, dt: f32) {
        self.vended = false;
        let (r, vend_x, p_dog) = (&mut self.rng, self.vend_x, self.p_dog);
        let agents = &mut self.agents;
        for a in agents.iter_mut() {
            if a.chat_cd > 0.0 {
                a.chat_cd -= dt;
            }
            if a.lean_cd > 0.0 {
                a.lean_cd -= dt;
            }
            if a.state != a.ps {
                a.ps = a.state;
                a.st = 0.0;
            } else {
                a.st += dt;
            }
            if a.act_t > 0.0 {
                a.act_t -= dt;
                if a.act_t <= 0.0 {
                    a.act = Act::None;
                }
            }
            a.flash = (a.flash - dt * 4.0).max(0.0);
            match a.state {
                St::Off => {
                    a.timer -= dt;
                    if a.timer <= 0.0 {
                        let shot = a.shot;
                        *a = new_agent(r, p_dog, a.id, a.cyclist, false);
                        a.shot = shot;
                    }
                }
                St::Walk => 'walk: {
                    a.x += a.dir * a.speed * dt;
                    a.phase += dt * if a.cyclist { 9.0 } else { 6.5 * (a.speed / 0.0145).sqrt() };
                    a.face = a.dir;
                    if !a.cyclist && !a.run {
                        if a.drink && a.act == Act::None && r.next() < P_SIP * dt {
                            a.act = Act::Sip;
                            a.act_t = 2.2;
                        }
                        if !a.dog && r.next() < P_WATCH * dt {
                            a.state = St::Watch;
                            a.timer = 1.4;
                            break 'walk;
                        }
                        if r.next() < P_PHOTO * dt && a.x > 0.1 && a.x < 0.9 {
                            a.state = St::Photo;
                            a.timer = 3.0 + r.next() * 2.0;
                            a.shot = a.timer * (0.3 + 0.3 * r.next());
                            a.face = if r.next() < 0.5 { -1.0 } else { 1.0 };
                            break 'walk;
                        }
                        // vending: decide once when approaching the machine
                        let ahead = (vend_x - a.x) * a.dir;
                        if !a.decided && !a.drink && ahead > 0.0 && ahead < 0.12 {
                            a.decided = true;
                            if self.vend_busy < 0 && !a.dog && r.next() < P_VEND {
                                a.state = St::ToVend;
                                self.vend_busy = a.id as i64;
                            }
                        }
                        // lean on railing
                        if a.state == St::Walk && !a.dog && a.lean_cd <= 0.0 && r.next() < P_LEAN * dt && a.x > 0.05 && a.x < 0.95 {
                            a.state = St::Lean;
                            a.timer = 5.0 + r.next() * 10.0;
                        }
                    }
                    if a.x < -0.06 || a.x > 1.06 {
                        if self.vend_busy == a.id as i64 {
                            self.vend_busy = -1;
                        }
                        a.state = St::Off;
                        a.timer = 2.0 + r.next() * 10.0;
                    }
                }
                St::ToVend => {
                    let tx = vend_x - 0.004;
                    let dx = tx - a.x;
                    a.face = if dx >= 0.0 { 1.0 } else { -1.0 };
                    let step_x = a.speed * dt;
                    if dx.abs() <= step_x {
                        a.x = tx;
                        a.state = St::Buy;
                        a.timer = 2.5 + r.next() * 2.5;
                        a.face = 1.0;
                    } else {
                        a.x += dx.signum() * step_x;
                        a.phase += dt * 6.5;
                    }
                    // drift to the back lane, where the machine stands
                    a.lane = (a.lane - dt * 0.6).max(0.0);
                }
                St::Watch => {
                    a.timer -= dt;
                    if a.timer <= 0.0 {
                        a.state = St::Walk;
                        a.run = true;
                        a.speed *= 2.4;
                    }
                }
                St::Photo => {
                    a.timer -= dt;
                    if a.shot > 0.0 && a.timer <= a.shot {
                        a.shot = 0.0;
                        a.flash = 1.0;
                    }
                    if a.timer <= 0.0 {
                        a.state = St::Walk;
                        a.face = a.dir;
                    }
                }
                St::Buy => {
                    a.timer -= dt;
                    if a.timer <= 0.0 {
                        a.drink = true;
                        a.state = St::Walk;
                        self.vend_busy = -1;
                        self.vended = true;
                    }
                }
                St::Lean => {
                    a.timer -= dt;
                    if a.timer <= 0.0 {
                        a.state = St::Walk;
                        a.lean_cd = 15.0 + r.next() * 20.0;
                    }
                }
                St::Chat => {
                    a.timer -= dt;
                    if a.timer <= 0.0 {
                        a.state = St::Walk;
                        a.chat_cd = 25.0 + r.next() * 20.0;
                    }
                }
            }
        }
        // chats: two walkers meeting head-on, both free
        let n = agents.len();
        let free = |a: &Agent| a.state == St::Walk && !a.cyclist && !a.run && a.chat_cd <= 0.0;
        for i in 0..n {
            if !free(&agents[i]) {
                continue;
            }
            for j in i + 1..n {
                let (lo, hi) = agents.split_at_mut(j);
                let (a, b) = (&mut lo[i], &mut hi[0]);
                if !free(b) || a.dir == b.dir {
                    continue;
                }
                let gap = (b.x - a.x) * a.dir;
                if gap > 0.0 && gap < 0.03 && (a.lane - b.lane).abs() < 0.35 {
                    if r.next() < P_CHAT {
                        let t = 4.0 + r.next() * 6.0;
                        a.state = St::Chat;
                        b.state = St::Chat;
                        a.timer = t;
                        b.timer = t;
                        a.face = a.dir;
                        b.face = b.dir;
                    } else {
                        // just a wave in passing
                        a.chat_cd = 10.0;
                        b.chat_cd = 10.0;
                        if r.next() < 0.6 {
                            a.act = Act::Wave;
                            b.act = Act::Wave;
                            a.act_t = 1.3;
                            b.act_t = 1.3;
                        }
                    }
                    break;
                }
            }
        }
    }

    /// x fractions of everyone on screen (pigeons flee from these)
    pub fn xs(&self) -> Vec<f32> {
        self.agents.iter().filter(|a| a.state != St::Off).map(|a| a.x).collect()
    }

    /// draw everyone; `walk_y` = feet line as fraction of height (QML walkY 0.905)
    pub fn draw(&mut self, c: &mut Cv, env: &Env, walk_y: f32) {
        // z = 1 + lane (stable for ties, like QML sibling order)
        self.order.clear();
        self.order.extend((0..self.agents.len()).filter(|&i| self.agents[i].state != St::Off));
        let ag = &self.agents;
        self.order.sort_by(|&i, &j| ag[i].lane.partial_cmp(&ag[j].lane).unwrap_or(std::cmp::Ordering::Equal));
        // free the atlases of agents that left (a respawn gets a new look)
        for (i, at) in self.atlas.iter_mut().enumerate() {
            if ag[i].state == St::Off {
                if let Some(at) = at.take() {
                    give_back(c, &mut self.pool, at);
                }
                if let Some(pi) = self.pose[i].take() {
                    c.delete_image(pi.img);
                }
            }
        }
        for &i in &self.order {
            let a = &ag[i];
            // Promenade.qml laneY / laneH (0.918 = walkY + 0.013)
            let y = (walk_y + 0.013 + 0.06 * a.lane) * env.h;
            let h = 0.13 * env.h * (0.92 + 0.25 * a.lane);
            if cacheable(a) {
                // ToVend never shows the phone (Walk does for tint 2 without a drink)
                let key = (a.style, h.to_bits(), a.run, a.drink, a.state == St::ToVend && a.tint == 2);
                let slot = &mut self.atlas[i];
                if slot.as_ref().is_some_and(|at| at.key != key) {
                    give_back(c, &mut self.pool, slot.take().unwrap());
                }
                let at = slot.get_or_insert_with(|| new_atlas(c, &mut self.pool, a, h, key));
                let tau = 2.0 * PI;
                let f = ((a.phase.rem_euclid(tau) / tau * FRAMES as f32).round() as u32) % FRAMES;
                if at.done & (1 << f) == 0 {
                    bake_frame(c, at, a, h, f);
                }
                // integer pixels: the sprite maps 1:1 onto the screen (crisp, no resampling)
                let (x, y) = ((a.x * env.w).round(), y.round());
                let (cx, cy) = ((f % COLS) as f32 * at.cw, (f / COLS) as f32 * at.ch);
                let (aw, ah) = (at.iw, at.ih);
                c.save();
                c.translate(x, y);
                c.scale(a.face, 1.0);
                let mut p = Path::new();
                p.rect(-at.ox, -at.oy, at.cw, at.ch);
                let mut pi = Paint::image(at.img, -at.ox - cx, -at.oy - cy, aw, ah, 0.0, 1.0);
                pi.set_anti_alias(false);
                c.fill_path(&p, &pi);
                if a.cyclist {
                    draw_blink(c, a, h);
                }
                c.restore();
            } else if let Some((key, st)) = pose_key(a, h) {
                let slot = &mut self.pose[i];
                let pi = slot.get_or_insert_with(|| new_pose(c, h));
                if pi.key != key {
                    if (pi.cw, pi.ch) != (new_pose_size(h).2, new_pose_size(h).3) {
                        c.delete_image(pi.img);
                        *pi = new_pose(c, h);
                    }
                    bake_pose(c, pi, a, h, st);
                    pi.key = key;
                }
                let (x, y) = ((a.x * env.w).round(), y.round());
                c.save();
                c.translate(x, y);
                c.scale(a.face, 1.0);
                let mut p = Path::new();
                p.rect(-pi.ox, -pi.oy, pi.cw, pi.ch);
                let mut pt = Paint::image(pi.img, -pi.ox, -pi.oy, pi.cw, pi.ch, 0.0, 1.0);
                pt.set_anti_alias(false);
                c.fill_path(&p, &pt);
                c.restore();
            } else {
                c.save();
                c.translate(a.x * env.w, y);
                draw_person(c, a, h);
                c.restore();
            }
        }
    }
}

/// (ox, oy, cw, ch) of a pose image for person height h
fn new_pose_size(h: f32) -> (f32, f32, f32, f32) {
    let (x0, y0, x1, y1) = POSE_BOX;
    let (ox, oy) = ((-x0 * h).ceil() + 1.0, (-y0 * h).ceil() + 1.0);
    (ox, oy, ox + (x1 * h).ceil() + 1.0, oy + (y1 * h).ceil() + 1.0)
}

fn new_pose(c: &mut Cv, h: f32) -> PoseImg {
    let (ox, oy, cw, ch) = new_pose_size(h);
    let img = c
        .create_image_empty(cw as usize, ch as usize, PixelFormat::Rgba8, ImageFlags::FLIP_Y | ImageFlags::PREMULTIPLIED)
        .expect("people pose");
    PoseImg { img, key: (u8::MAX, 0, 0, 0), cw, ch, ox, oy }
}

/// paint agent `a` (facing right, state time `st`) into its pose image
fn bake_pose(c: &mut Cv, pi: &PoseImg, a: &Agent, h: f32, st: f32) {
    let mut b = a.clone();
    b.st = st;
    b.face = 1.0;
    b.bake = true;
    c.set_render_target(RenderTarget::Image(pi.img));
    c.clear_rect(0, 0, pi.cw as u32, pi.ch as u32, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
    c.save();
    c.reset_transform();
    c.reset_scissor();
    c.translate(pi.ox, pi.oy);
    // no anti-aliasing: same look as the live drawing it replaces, and cheaper
    draw_person(c, &b, h);
    c.restore();
    c.set_render_target(RenderTarget::Screen);
}

/// put an atlas image into the spare pool (the oldest spare is freed when full)
fn give_back(c: &mut Cv, pool: &mut Vec<(ImageId, u32, u32)>, at: Atlas) {
    pool.push((at.img, at.iw as u32, at.ih as u32));
    if pool.len() > POOL_MAX {
        c.delete_image(pool.remove(0).0);
    }
}

fn new_atlas(c: &mut Cv, pool: &mut Vec<(ImageId, u32, u32)>, a: &Agent, h: f32, key: (u32, u32, bool, bool, bool)) -> Atlas {
    let (x0, y0, x1, y1) = cell_box(a.cyclist, a.run, a.tint == 2 && !a.drink);
    let (ox, oy) = ((-x0 * h).ceil() + 1.0, (-y0 * h).ceil() + 1.0);
    let (cw, ch) = (ox + (x1 * h).ceil() + 1.0, oy + (y1 * h).ceil() + 1.0);
    let (aw, ah) = (cw as u32 * COLS, ch as u32 * FRAMES.div_ceil(COLS));
    // reuse a spare that is large enough but not much larger (memory)
    let fit = pool.iter().position(|&(_, w, h)| w >= aw && h >= ah && (w * h) as f32 <= 1.6 * (aw * ah) as f32);
    let (img, iw, ih) = match fit {
        Some(k) => pool.remove(k),
        None => {
            let img = c
                .create_image_empty(aw as usize, ah as usize, PixelFormat::Rgba8, ImageFlags::FLIP_Y | ImageFlags::PREMULTIPLIED)
                .expect("people atlas");
            (img, aw, ah)
        }
    };
    paint_into(c, img, |c| c.clear_rect(0, 0, iw, ih, Color::rgbaf(0.0, 0.0, 0.0, 0.0)));
    Atlas { img, key, iw: iw as f32, ih: ih as f32, cw, ch, ox, oy, done: 0 }
}

/// paint walk frame `f` (phase f / FRAMES of a cycle, facing right) into its cell
fn bake_frame(c: &mut Cv, at: &mut Atlas, a: &Agent, h: f32, f: u32) {
    let mut b = a.clone();
    b.phase = f as f32 / FRAMES as f32 * 2.0 * PI;
    b.face = 1.0;
    b.bake = true;
    let (cx, cy) = ((f % COLS) as f32 * at.cw, (f / COLS) as f32 * at.ch);
    paint_into(c, at.img, |c| {
        c.save();
        c.reset_transform();
        c.scissor(cx, cy, at.cw, at.ch);
        c.translate(cx + at.ox, cy + at.oy);
        AA.store(true, Relaxed);
        draw_person(c, &b, h);
        AA.store(false, Relaxed);
        c.restore();
    });
    at.done |= 1 << f;
}

// ------------------------------------------------------------------ drawing helpers

fn alpha(mut c: Color, a: f32) -> Color {
    c.a *= a;
    c
}
/// Qt.darker: HSV value / f
fn dk(c: Color, f: f32) -> Color {
    Color::rgbaf(c.r / f, c.g / f, c.b / f, c.a)
}
/// Qt.lighter: HSV value * f; overflow eats saturation
fn lt(c: Color, f: f32) -> Color {
    let v = c.r.max(c.g).max(c.b);
    let mn = c.r.min(c.g).min(c.b);
    if v <= 0.0 {
        return c;
    }
    let nv = v * f;
    if nv <= 1.0 {
        return Color::rgbaf(c.r * f, c.g * f, c.b * f, c.a);
    }
    let s = (v - mn) / v;
    let ns = (s - (nv - 1.0)).max(0.0);
    let ch = |x: f32| {
        let k = if s > 0.0 { (v - x) / (v * s) } else { 0.0 };
        1.0 - ns * k
    };
    Color::rgbaf(ch(c.r), ch(c.g), ch(c.b), c.a)
}

/// QML Rectangle (radius clamped like Qt)
fn rr(c: &mut Cv, x: f32, y: f32, w: f32, h: f32, r: f32, col: Color) {
    let mut p = Path::new();
    let r = r.min(w.min(h) * 0.5).max(0.0);
    if r > 0.0 {
        p.rounded_rect(x, y, w, h, r);
    } else {
        p.rect(x, y, w, h);
    }
    c.fill_path(&p, &aap(col));
}
/// rectangle given in units of `k` (person height)
#[allow(clippy::too_many_arguments)]
fn rk(c: &mut Cv, k: f32, x: f32, y: f32, w: f32, h: f32, r: f32, col: Color) {
    rr(c, x * k, y * k, w * k, h * k, r * k, col);
}
/// rectangle rotated `deg` around (ox, oy)
#[allow(clippy::too_many_arguments)]
fn rr_rot(c: &mut Cv, x: f32, y: f32, w: f32, h: f32, r: f32, col: Color, deg: f32, ox: f32, oy: f32) {
    c.save();
    c.translate(ox, oy);
    c.rotate(deg.to_radians());
    c.translate(-ox, -oy);
    rr(c, x, y, w, h, r, col);
    c.restore();
}
/// Person.qml Seg: capsule from (x1,y1) towards (x2,y2)
fn seg(c: &mut Cv, x1: f32, y1: f32, x2: f32, y2: f32, w: f32, col: Color) {
    let (dx, dy) = (x2 - x1, y2 - y1);
    let len = (dx * dx + dy * dy).sqrt() + w * 0.3;
    c.save();
    c.translate(x1, y1);
    c.rotate((-dx).atan2(dy));
    rr(c, -w / 2.0, 0.0, w, len, w / 2.0, col);
    c.restore();
}
fn stroke_line(c: &mut Cv, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, col: Color, cap: LineCap) {
    let mut p = Path::new();
    p.move_to(x0, y0);
    p.line_to(x1, y1);
    c.stroke_path(&p, &aap(col).with_line_width(w).with_line_cap(cap));
}
fn ring(c: &mut Cv, x: f32, y: f32, r: f32, bw: f32, col: Color) {
    let mut p = Path::new();
    p.circle(x, y, r - bw / 2.0);
    c.stroke_path(&p, &aap(col).with_line_width(bw));
}

struct Pose {
    uf: f32,
    ff: f32,
    ub: f32,
    fb: f32,
    head: f32,
}

#[allow(clippy::too_many_arguments)]
fn skirt(c: &mut Cv, h: f32, y: f32, len: f32, top_w: f32, bot_w: f32, col: Color, hem: Option<Color>, pleats: u32, sw: f32, flare: f32, rim_on: bool) {
    c.save();
    c.translate(0.0, y);
    c.scale(1.0 + flare, 1.0);
    c.rotate(sw.to_radians());
    let mut p = Path::new();
    p.move_to(-top_w / 2.0, 0.0);
    p.line_to(top_w / 2.0, 0.0);
    p.line_to(bot_w / 2.0, len);
    p.line_to(-bot_w / 2.0, len);
    p.close();
    c.fill_path(&p, &aap(col));
    if let Some(hc) = hem {
        let yy = len - 0.01 * h;
        stroke_line(c, -bot_w / 2.0, yy, bot_w / 2.0, yy, (0.018 * h).max(1.5), hc, LineCap::Butt);
    }
    if rim_on {
        stroke_line(c, top_w / 2.0, 0.03 * h, bot_w / 2.0, len, (0.022 * h).max(1.5), Color::hex(RIM), LineCap::Round);
    }
    if pleats > 0 {
        let pw = (0.012 * h).max(1.0);
        let pc = alpha(dk(col, 1.35), 0.7);
        for i in 0..pleats {
            let f = (i as f32 + 0.5) / pleats as f32;
            let tx = -top_w / 2.0 + f * top_w;
            let bx = -bot_w / 2.0 + f * bot_w;
            let deg = -(bx - tx).atan2(len).to_degrees();
            rr_rot(c, tx, 0.0, pw, len, 0.0, pc, deg, tx + pw / 2.0, 0.0);
        }
    }
    c.restore();
}

fn draw_person(c: &mut Cv, a: &Agent, h: f32) {
    let l = &a.look;
    let ink = Color::hex(INK);
    let rim = Color::hex(RIM);
    // ground shadow (not mirrored)
    let sw = (if a.cyclist { 0.95 } else { 0.42 }) * h;
    let sh = 0.045 * h;
    rr(c, -sw / 2.0, -sh / 2.0, sw, sh, sh / 2.0, alpha(Color::hex("#0a0c24"), 0.3));
    c.scale(a.face, 1.0);
    if a.cyclist {
        draw_cyclist(c, a, h);
    } else {
        draw_walker(c, a, h, l, ink, rim);
    }
}

fn draw_walker(c: &mut Cv, a: &Agent, h: f32, l: &Look, ink: Color, rim: Color) {
    let k = h;
    let mode = a.state;
    let st = a.st;
    let pid = a.id as f32;
    let moving = mode == St::Walk || mode == St::ToVend;
    let (sin_p, cos_p) = a.phase.sin_cos();
    let g_a = if moving { if a.run { 40.0 } else { 24.0 } } else { 0.0 };
    let k_b = if moving { if a.run { 90.0 } else { 40.0 } } else { 0.0 };
    let crouching = mode == St::Buy && st > 1.2 && st < 2.4;
    let crouch = if crouching { 0.1 * h } else { 0.0 };
    let bob = if moving {
        -(if a.run { 0.03 } else { 0.012 }) * h * (2.0 * a.phase).cos()
    } else {
        0.004 * h * (st * 1.7 + pid).sin()
    };
    let hip_y = -0.49 * h + crouch + bob;
    let tilt: f32 = if a.run {
        10.0
    } else if crouching {
        24.0
    } else if a.dog && moving {
        4.0
    } else {
        2.0
    };
    let talking = mode == St::Chat && (((st / 1.8).floor() as i64 + a.id as i64) % 2 == 0);
    let phone = (mode == St::Walk && a.tint == 2 && !a.drink) || (mode == St::Chat && a.tint == 4);
    let thigh_f = if crouching { -60.0 } else if moving { -g_a * sin_p } else { 3.0 };
    let knee_f = if crouching { 95.0 } else { k_b * cos_p.max(0.0) };
    let thigh_b = if crouching { -25.0 } else if moving { g_a * sin_p } else { -3.0 };
    let knee_b = if crouching { 70.0 } else { k_b * (-cos_p).max(0.0) };

    // pose (degrees)
    let av = g_a * 0.85 * sin_p;
    let fo = if a.run { -100.0 } else { -16.0 };
    let mut p = Pose { uf: av, ff: fo, ub: -av, fb: fo, head: if a.run { -6.0 } else { 0.0 } };
    if a.dog && moving {
        p.uf = -22.0 + av * 0.2;
        p.ff = -30.0;
    }
    if phone && moving {
        p.uf = -25.0;
        p.ff = -95.0;
        p.head = 12.0;
    }
    match mode {
        St::Buy => {
            if st < 1.2 {
                p.uf = -78.0;
                p.ff = -12.0;
                p.head = -4.0;
            } else if st < 2.4 {
                p.uf = -15.0;
                p.ff = -15.0;
                p.ub = 10.0;
                p.head = 20.0;
            } else {
                p.uf = -30.0;
                p.ff = -105.0;
                p.ub = -20.0;
                p.fb = -90.0;
                p.head = 8.0;
            }
        }
        St::Lean => {
            p.uf = -55.0;
            p.ff = -40.0;
            p.ub = -45.0;
            p.fb = -40.0;
            p.head = -6.0 + 7.0 * (st * 0.6).sin();
        }
        St::Chat => {
            if talking {
                p.uf = -35.0 + 18.0 * (st * 3.1 + pid).sin();
                p.ff = -70.0 + 30.0 * (st * 4.7).sin();
                p.head = 5.0 * (st * 5.0).sin();
            } else {
                p.uf = 4.0;
                p.ff = -10.0;
                p.head = 3.0 + 3.0 * (st * 1.3).sin();
                if a.drink {
                    p.uf = -20.0;
                    p.ff = -80.0;
                }
            }
        }
        St::Watch => {
            p.uf = -70.0;
            p.ff = -100.0;
            p.head = 22.0;
        }
        St::Photo => {
            p.uf = -125.0;
            p.ff = -35.0;
            p.ub = -110.0;
            p.fb = -55.0;
            p.head = -14.0;
        }
        _ => {}
    }
    match a.act {
        Act::Sip => {
            p.uf = -40.0;
            p.ff = -145.0;
            p.head = -16.0;
        }
        Act::Wave => {
            p.uf = -165.0;
            p.ff = -20.0 + 28.0 * (st * 14.0).sin();
            p.head = 8.0;
        }
        Act::None => {}
    }

    // ---- dog on a leash
    if a.dog {
        let dp = a.phase * 1.7;
        let trot = moving;
        let dark = Color::hex("#1a1e4a");
        let body = Color::hex("#232858");
        let headc = Color::hex("#262c5e");
        c.save();
        c.translate(0.5 * h, 0.0);
        const LX: [f32; 4] = [-0.13, -0.08, 0.09, 0.14];
        const LP: [f32; 4] = [0.0, PI, PI, 0.0];
        let lw = 0.035 * h;
        for i in 0..4 {
            let x = LX[i] * h;
            let rot = if trot { 28.0 * (dp + LP[i]).sin() } else { 0.0 };
            rr_rot(c, x, -0.17 * h, lw, 0.17 * h, lw / 2.0, if i % 2 == 1 { body } else { dark }, rot, x + lw / 2.0, -0.17 * h);
        }
        let (bx, by, bw, bh) = (-0.16 * h, -0.28 * h, 0.34 * h, 0.13 * h);
        rr_rot(c, bx, by, bw, bh, bh / 2.0, body, if trot { 2.0 * (dp * 2.0).sin() } else { 0.0 }, bx + bw / 2.0, by + bh / 2.0);
        rk(c, k, -0.1, -0.285, 0.24, 0.025, 0.0125, alpha(rim, 0.45));
        // tail
        c.save();
        c.translate(-0.15 * h, -0.25 * h);
        c.rotate((-50.0 + 28.0 * (a.phase * 3.0 + st * 9.0).sin()).to_radians());
        rk(c, k, -0.015, -0.13, 0.03, 0.13, 0.015, body);
        c.restore();
        // head (sniffs when stopped)
        c.save();
        c.translate(0.16 * h, -0.25 * h);
        let hr: f32 = if trot { -5.0 + 4.0 * (dp * 2.0).sin() } else { 35.0 + 10.0 * (st * 7.0).sin() };
        c.rotate(hr.to_radians());
        rk(c, k, -0.02, -0.1, 0.13, 0.12, 0.05, headc);
        rk(c, k, 0.08, -0.05, 0.09, 0.06, 0.025, headc);
        let (ex, ey, ew, eh) = (0.0, -0.13 * h, 0.045 * h, 0.08 * h);
        rr_rot(c, ex, ey, ew, eh, ew / 2.0, dark, -20.0 + 15.0 * (a.phase * 2.0).sin(), ex + ew / 2.0, ey + eh / 2.0);
        rk(c, k, 0.0, -0.005, 0.06, 0.018, 0.0, l.accent); // collar
        c.restore();
        c.restore();
        // leash from the front hand
        let t = tilt.to_radians();
        let ll = 0.165 * h;
        let sx = 0.34 * h * t.sin();
        let sy = hip_y - 0.34 * h * t.cos();
        let a1 = t + p.uf.to_radians();
        let a2 = a1 + p.ff.to_radians();
        let hx = sx - ll * a1.sin() - ll * a2.sin();
        let hy = sy + ll * a1.cos() + ll * a2.cos();
        seg(c, hx, hy, 0.68 * h, -0.26 * h, (0.012 * h).max(1.0), alpha(l.accent, 0.85));
    }

    // ---- legs (back first)
    for front in [false, true] {
        let col = dk(l.leg, if front { 1.0 } else { 1.4 });
        c.save();
        c.translate(0.0, hip_y);
        c.rotate((if front { thigh_f } else { thigh_b }).to_radians());
        rk(c, k, -0.05, -0.02, 0.1, 0.28, 0.05, col);
        c.translate(0.0, 0.245 * h);
        c.rotate((if front { knee_f } else { knee_b }).to_radians());
        rk(c, k, -0.042, -0.01, 0.084, 0.25, 0.042, col);
        rk(c, k, -0.045, 0.215, 0.13, 0.045, 0.0225, l.shoe);
        c.restore();
    }

    // ---- coat tail / dress / skirt (over the legs, under the torso)
    if l.has_skirt {
        let swing = if moving { -0.2 * g_a * sin_p } else { 1.3 * (st * 1.5 + pid).sin() };
        let fl = if moving { 0.09 * sin_p.abs() } else { 0.0 };
        let len = l.skirt_len * h;
        let y = hip_y - 0.03 * h;
        let o2 = l.outfit == 2;
        skirt(c, h, y, len, 0.21 * h, (if o2 { 0.40 } else { 0.34 }) * h, dk(l.skirt, 1.4), None, 0, -swing * 0.8, fl, false);
        let hem = if o2 {
            Some(l.accent)
        } else if l.outfit == 1 {
            Some(dk(l.skirt, 1.3))
        } else {
            None
        };
        let pleats = if l.outfit == 5 { 5 } else { 0 };
        skirt(c, h, y, len, 0.23 * h, (if o2 { 0.37 } else { 0.33 }) * h, l.skirt, hem, pleats, swing, fl * 0.6, true);
    }

    // ---- upper body (tilts around the hip)
    c.save();
    c.translate(0.0, hip_y);
    c.rotate(tilt.to_radians());
    let ak = l.arm_k;
    // back arm (+ briefcase / tote)
    c.save();
    c.translate(0.0, -0.34 * h);
    c.rotate(p.ub.to_radians());
    rr(c, -0.035 * h * ak, -0.02 * h, 0.07 * h * ak, 0.19 * h, 0.035 * h * ak, dk(l.top, 1.4));
    c.translate(0.0, 0.165 * h);
    c.rotate(p.fb.to_radians());
    rr(c, -0.03 * h * ak, -0.01 * h, 0.06 * h * ak, 0.18 * h, 0.03 * h * ak, dk(l.top, 1.5));
    rk(c, k, -0.028, 0.15, 0.056, 0.058, 0.028, dk(l.skin, 1.3)); // hand
    if !a.dog && mode != St::Photo && (l.outfit == 0 || l.outfit == 2) {
        c.translate(0.0, 0.17 * h);
        c.rotate(-(tilt + p.ub + p.fb).to_radians());
        rk(c, k, -0.012, -0.01, 0.024, 0.05, 0.0, ink);
        if l.outfit == 2 {
            // tote handle
            let bw = (0.011 * h).max(1.0);
            let mut pp = Path::new();
            pp.rounded_rect(-0.035 * h + bw / 2.0, bw / 2.0, 0.07 * h - bw, 0.09 * h - bw, 0.03 * h - bw / 2.0);
            c.stroke_path(&pp, &aap(Color::hex("#6a4a80")).with_line_width(bw));
        }
        let o0 = l.outfit == 0;
        let (bx, by) = (if o0 { -0.08 * h } else { -0.07 * h }, if o0 { 0.03 * h } else { 0.06 * h });
        let (bw, bh) = ((if o0 { 0.17 } else { 0.14 }) * h, (if o0 { 0.12 } else { 0.15 }) * h);
        rr(c, bx, by, bw, bh, 0.015 * h, Color::hex(if o0 { "#5a3350" } else { "#d6c2ec" }));
        if o0 {
            rr(c, bx, by + bh * 0.4, bw, (0.01 * h).max(1.0), 0.0, Color::hex("#2a1830"));
        } else {
            rr(c, bx, by, bw, 0.03 * h, 0.0, l.accent);
        }
    }
    c.restore();
    // backpack (casual)
    if l.outfit == 3 {
        rk(c, k, -0.2, -0.37, 0.13, 0.3, 0.045, dk(l.accent, 1.5));
        rk(c, k, -0.18, -0.2, 0.09, 0.07, 0.02, dk(l.accent, 1.9));
    }
    // torso: jacket / coat / hoodie / puffer
    if l.hoodie {
        rk(c, k, -0.15, -0.4, 0.1, 0.1, 0.05, l.top);
    }
    rk(c, k, -l.torso_w / 2.0, -0.39, l.torso_w, 0.39 + l.torso_bot, 0.07, l.top);
    rk(c, k, l.torso_w / 2.0 - 0.04, -0.36, 0.026, 0.31 + l.torso_bot, 0.013, alpha(rim, 0.55));
    // neck
    rk(c, k, -0.01, -0.44, 0.06, 0.07, 0.0, dk(l.skin, 1.2));
    // salaryman + student: white shirt, collar, tie
    if l.outfit == 0 || l.outfit == 5 {
        rk(c, k, 0.01, -0.385, 0.09, 0.2, 0.02, Color::hex("#e6ecff"));
        rk(c, k, -0.02, -0.425, 0.1, 0.045, 0.015, Color::hex("#f4f7ff"));
        if l.outfit == 0 {
            rk(c, k, 0.046, -0.38, 0.026, 0.17, 0.01, l.accent);
        } else {
            rk(c, k, 0.04, -0.38, 0.04, 0.04, 0.01, l.accent); // bow
        }
        let lap = dk(l.top, 1.5);
        rk(c, k, 0.005, -0.385, 0.02, 0.2, 0.01, lap);
        rk(c, k, 0.085, -0.385, 0.018, 0.2, 0.009, lap);
    }
    match l.outfit {
        1 => {
            // trench: belt, collar, pocket line
            rk(c, k, -0.125, -0.1, 0.25, 0.04, 0.0, dk(l.top, 1.5));
            rr_rot(c, 0.0, -0.41 * h, 0.1 * h, 0.1 * h, 0.02 * h, dk(l.top, 1.3), 8.0, 0.05 * h, -0.36 * h);
            rk(c, k, 0.05, -0.34, 0.012, 0.3, 0.0, alpha(dk(l.top, 1.4), 0.8));
        }
        2 => rk(c, k, 0.03, -0.37, 0.07, 0.3, 0.02, l.skirt), // dress bodice
        3 => {
            if l.hoodie {
                rk(c, k, -0.07, -0.1, 0.15, 0.08, 0.02, dk(l.top, 1.3));
                rk(c, k, 0.04, -0.36, 0.012, 0.1, 0.006, Color::hex("#e9eeff"));
            } else {
                rk(c, k, -0.12, -0.24, 0.24, 0.04, 0.0, alpha(Color::hex("#e9eeff"), 0.85));
            }
        }
        4 => {
            let bc = alpha(dk(l.top, 1.5), 0.85);
            for i in 0..3 {
                rr(c, -0.14 * h, (-0.26 + i as f32 * 0.12) * h, 0.28 * h, (0.014 * h).max(1.5), 0.0, bc);
            }
        }
        5 => {
            // shoulder bag strap + bag
            let sw = (0.025 * h).max(2.0);
            rr_rot(c, 0.05 * h, -0.37 * h, sw, 0.4 * h, 0.0, Color::hex("#4b2c48"), 20.0, 0.05 * h + sw / 2.0, -0.37 * h);
            rk(c, k, -0.19, -0.04, 0.14, 0.1, 0.02, Color::hex("#6a3a60"));
            rk(c, k, -0.19, -0.04, 0.14, 0.035, 0.02, alpha(l.accent, 0.8));
        }
        _ => {}
    }
    // scarf
    if l.scarf {
        rk(c, k, -0.11, -0.43, 0.21, 0.075, 0.0375, l.accent);
        let rot: f32 = if moving { 4.0 * sin_p } else { 0.0 };
        rr_rot(c, 0.03 * h, -0.4 * h, 0.05 * h, 0.2 * h, 0.015 * h, l.accent, rot, 0.055 * h, -0.4 * h);
    }
    // head
    c.save();
    c.translate(0.01 * h, -0.39 * h);
    c.rotate(p.head.to_radians());
    rk(c, k, -0.095, -0.185, 0.09, if l.hair_style == 1 { 0.34 } else { 0.13 }, 0.04, l.hair);
    if l.hair_style == 2 {
        rk(c, k, -0.125, -0.21, 0.075, 0.075, 0.0375, l.hair); // bun
    }
    if l.hair_style == 3 {
        c.save();
        c.translate(-0.08 * h, -0.16 * h);
        let rot: f32 = 25.0 + if moving { 14.0 * (a.phase * 2.0).sin() } else { 4.0 * (st * 2.0).sin() };
        c.rotate(rot.to_radians());
        rk(c, k, -0.02, 0.0, 0.045, 0.21, 0.0225, l.hair);
        c.restore();
    }
    rk(c, k, -0.075, -0.175, 0.15, 0.17, 0.075, l.skin);
    rk(c, k, -0.082, -0.19, 0.13, 0.095, 0.045, l.hair); // hair top
    rk(c, k, 0.03, -0.185, 0.045, 0.04, 0.02, l.hair); // fringe
    rk(c, k, 0.035, -0.1, 0.014, 0.014, 0.007, ink); // eye
    if l.outfit == 4 {
        // beanie
        rk(c, k, -0.09, -0.21, 0.175, 0.09, 0.035, l.accent);
        rk(c, k, -0.095, -0.135, 0.185, 0.026, 0.01, dk(l.accent, 1.3));
        rk(c, k, -0.03, -0.245, 0.05, 0.05, 0.025, lt(l.accent, 1.2));
    }
    if l.cap {
        rk(c, k, -0.085, -0.21, 0.16, 0.085, 0.04, dk(l.top, 1.2));
        rk(c, k, 0.04, -0.14, 0.085, 0.022, 0.011, dk(l.top, 1.5));
    }
    if l.outfit == 3 && !l.cap {
        // headphones: top half of a ring + ear cup
        let bw = (0.014 * h).max(1.5);
        let mut pp = Path::new();
        pp.arc(0.0, -0.115 * h, 0.085 * h - bw / 2.0, PI, 2.0 * PI, femtovg::Solidity::Hole);
        c.stroke_path(&pp, &aap(l.accent).with_line_width(bw).with_line_cap(LineCap::Butt));
        rk(c, k, -0.05, -0.125, 0.05, 0.065, 0.02, l.accent);
    }
    rk(c, k, 0.05, -0.15, 0.02, 0.1, 0.01, alpha(rim, 0.65));
    c.restore();
    // front arm (+ can / phone)
    c.save();
    c.translate(0.0, -0.34 * h);
    c.rotate(p.uf.to_radians());
    rr(c, -0.035 * h * ak, -0.02 * h, 0.07 * h * ak, 0.19 * h, 0.035 * h * ak, dk(l.top, 1.05));
    c.translate(0.0, 0.165 * h);
    c.rotate(p.ff.to_radians());
    rr(c, -0.03 * h * ak, -0.01 * h, 0.06 * h * ak, 0.18 * h, 0.03 * h * ak, l.top);
    rk(c, k, -0.028, 0.15, 0.056, 0.058, 0.028, l.skin); // hand
    if (a.drink && !phone && mode != St::Photo) || (mode == St::Buy && st > 2.4) {
        rk(c, k, -0.035, 0.15, 0.065, 0.1, 0.015, Color::hex(if a.tint % 2 == 1 { "#ff6fb5" } else { "#6fe0ff" }));
    }
    if phone || mode == St::Photo {
        let pc = Color::hex("#9ff4ff");
        rk(c, k, -0.03, 0.15, 0.06, 0.09, 0.01, pc);
        let (cx, cy) = (0.0, 0.195 * h);
        let mut gp = Path::new();
        gp.circle(cx, cy, 0.09 * h);
        c.fill_path(&gp, &aap(alpha(pc, 0.18)));
        if a.flash > 0.01 {
            let mut fp = Path::new();
            fp.circle(cx, cy, h * (0.3 + 0.9 * a.flash) / 2.0);
            c.fill_path(&fp, &aap(alpha(Color::white(), 0.85 * a.flash)));
        }
    }
    c.restore();
    c.restore();
}

fn draw_cyclist(c: &mut Cv, a: &Agent, h: f32) {
    let l = &a.look;
    let k = h;
    let ink = Color::hex(INK);
    let b_r = 0.16 * h;
    let bb = (-0.02 * h, -0.2 * h);
    let hip = (-0.1 * h, -0.57 * h);
    // two-bone IK leg to the pedal
    let ik = |off: f32| {
        let cc = a.phase + off;
        let px = bb.0 + 0.075 * h * cc.cos();
        let py = bb.1 + 0.075 * h * cc.sin();
        let (l1, l2) = (0.27 * h, 0.28 * h);
        let (dx, dy) = (px - hip.0, py - hip.1);
        let d = (dx * dx + dy * dy).sqrt().min(l1 + l2 - 0.5);
        let al = dy.atan2(dx);
        let be = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0).acos();
        let k1 = (hip.0 + l1 * (al - be).cos(), hip.1 + l1 * (al - be).sin());
        let k2 = (hip.0 + l1 * (al + be).cos(), hip.1 + l1 * (al + be).sin());
        let kn = if k1.0 > k2.0 { k1 } else { k2 }; // knee forward
        (kn.0, kn.1, px, py)
    };
    let la = ik(0.0);
    let lb = ik(PI);
    // back leg
    seg(c, hip.0, hip.1, lb.0, lb.1, 0.09 * h, dk(l.leg, 1.4));
    seg(c, lb.0, lb.1, lb.2, lb.3, 0.075 * h, dk(l.leg, 1.5));
    // wheels
    let spoke = alpha(Color::hex("#5560b0"), 0.8);
    for wx in [-0.37 * h, 0.37 * h] {
        let wy = -b_r;
        ring(c, wx, wy, b_r, (0.028 * h).max(2.0), ink);
        ring(c, wx, wy, 0.86 * b_r, (0.008 * h).max(1.0), Color::hex("#3a4290"));
        let base = (a.phase * 57.3 * 1.6).to_radians();
        let mut sp = Path::new();
        for i in 0..4 {
            let an = base + i as f32 * PI / 4.0;
            let (s, co) = an.sin_cos();
            let r = 0.85 * b_r;
            sp.move_to(wx - co * r, wy - s * r);
            sp.line_to(wx + co * r, wy + s * r);
        }
        c.stroke_path(&sp, &aap(spoke).with_line_width((0.006 * h).max(1.0)).with_line_cap(LineCap::Butt));
        let mut hub = Path::new();
        hub.circle(wx, wy, 0.02 * h);
        c.fill_path(&hub, &aap(Color::hex("#5560b0")));
    }
    // frame
    let mut f = Path::new();
    f.move_to(-0.37 * h, -b_r);
    f.line_to(bb.0, bb.1); // chain stay
    f.line_to(-0.12 * h, -0.5 * h); // seat tube
    f.line_to(-0.37 * h, -b_r); // seat stay
    f.move_to(-0.12 * h, -0.5 * h);
    f.line_to(0.27 * h, -0.5 * h); // top tube
    f.line_to(bb.0, bb.1); // down tube
    f.move_to(0.27 * h, -0.5 * h);
    f.line_to(0.37 * h, -b_r); // fork
    f.move_to(0.27 * h, -0.5 * h);
    f.line_to(0.25 * h, -0.6 * h); // stem
    f.line_to(0.31 * h, -0.61 * h); // bar
    c.stroke_path(
        &f,
        &aap(l.accent).with_line_width((0.03 * h).max(2.0)).with_line_cap(LineCap::Round).with_line_join(LineJoin::Round),
    );
    rk(c, k, -0.19, -0.545, 0.15, 0.035, 0.0175, ink); // saddle
    // crank + pedals
    seg(c, bb.0, bb.1, la.2, la.3, 0.025 * h, Color::hex("#8a93d8"));
    seg(c, bb.0, bb.1, lb.2, lb.3, 0.025 * h, Color::hex("#5560b0"));
    // rider torso, head, arm
    seg(c, 0.16 * h, -0.93 * h, hip.0, hip.1, 0.22 * h, l.top);
    let arm = dk(l.top, 1.1);
    seg(c, 0.16 * h, -0.88 * h, 0.25 * h, -0.74 * h, 0.065 * h, arm);
    seg(c, 0.25 * h, -0.74 * h, 0.3 * h, -0.61 * h, 0.055 * h, arm);
    rk(c, k, 0.145, -0.95, 0.06, 0.06, 0.0, dk(l.skin, 1.2)); // neck
    if l.bike_pack {
        rr_rot(c, -0.18 * h, -0.93 * h, 0.12 * h, 0.2 * h, 0.04 * h, dk(l.accent, 1.5), -12.0, -0.12 * h, -0.83 * h);
    }
    rk(c, k, 0.28, -0.66, 0.05, 0.05, 0.025, l.skin); // hand
    rk(c, k, 0.15, -1.09, 0.15, 0.17, 0.075, l.skin);
    rk(c, k, 0.2, -0.84, 0.2, 0.04, 0.02, l.accent); // scarf
    rk(c, k, 0.14, -1.11, 0.17, 0.09, 0.045, l.helmet);
    rk(c, k, 0.25, -1.06, 0.02, 0.1, 0.01, alpha(Color::hex(RIM), 0.65));
    // front leg
    seg(c, hip.0, hip.1, la.0, la.1, 0.1 * h, l.leg);
    seg(c, la.0, la.1, la.2, la.3, 0.08 * h, dk(l.leg, 1.1));
    // lights: white front lamp, blinking red rear
    rk(c, k, 0.33, -0.55, 0.04, 0.03, 0.01, Color::hex("#f4fbff"));
    rk(c, k, 0.3, -0.59, 0.14, 0.11, 0.07, alpha(Color::hex("#bff4ff"), 0.3));
    if !a.bake {
        draw_blink(c, a, h);
    }
}

/// cyclist rear light (blinks on its own beat, so it stays live over the sprite)
fn draw_blink(c: &mut Cv, a: &Agent, h: f32) {
    let blink = if ((a.phase * 0.6).floor() as i64) % 2 != 0 { 1.0 } else { 0.25 };
    rk(c, h, -0.47, -0.42, 0.035, 0.03, 0.01, alpha(Color::hex("#ff3b5c"), blink));
}

/// anti-aliasing for people fills: on while baking sprites (free there), off live
static AA: AtomicBool = AtomicBool::new(false);

fn aap(col: Color) -> Paint {
    let mut p = Paint::color(col);
    p.set_anti_alias(AA.load(Relaxed));
    p
}

