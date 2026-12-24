//! Offscreen measuring: `--bench ID` (JSON for `engine/tools/bench.py`) and the
//! `PROF` / `BREAK` lines of `--shot` with DYNB_PROF=1|2. Nothing here runs in a
//! normal wallpaper. How to read the numbers: `backgrounds/README.md`, "Benchmarking".
//!
//! Two kinds of run, in separate processes so one does not disturb the other:
//! - timing: frames drawn as live (one flush at the end), clock reads between parts
//!   and one pair of GPU timestamps around the frame;
//! - detail (`--detail`): flush after every part, GL calls counted, GPU timestamps and
//!   instruction counts per part. Says who causes the flush and GPU cost.

use std::{
    fmt::Write as _,
    time::{Duration, Instant},
};

use femtovg::{renderer::OpenGl, Canvas};
use glow::HasContext;

use crate::{
    api, backgrounds,
    os::{cpu_us, gpu_clock_reader, memory, proc_us, vram_kb, Instr, Offscreen},
    report, Config,
};

/// Background id of the reference row: one empty part, so what it costs is the engine.
const ENGINE: &str = "@engine";
const GPU_DISJOINT: u32 = 0x8FBB;
const DT: f32 = 1.0 / 30.0;
/// frames drawn before measuring: caches painted, shaders compiled, clocks up
const WARMUP: usize = 60;
/// frames the GPU may lag behind before the CPU waits (outside the measured time)
const LAG: usize = 3;

#[derive(Clone)]
pub struct Opts {
    pub id: String,
    pub size: (u32, u32),
    /// scene time to simulate before measuring
    pub secs: f32,
    pub frames: usize,
    pub detail: bool,
    /// draw at 60 frames a second, not back to back: how the driver holds memory when live
    pub paced: bool,
}
impl Default for Opts {
    fn default() -> Self {
        Opts { id: String::new(), size: (2560, 1440), secs: 30.0, frames: 300, detail: false, paced: false }
    }
}

/// GL call counters: the loader hands out counting wrappers for the calls that make
/// up draw and flush cost. Only installed for detail runs.
pub mod glprof {
    use std::{
        ffi::c_void,
        sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed},
    };
    pub const N: usize = 8;
    /// `upload` = bytes sent in buffers and textures
    pub const NAMES: [&str; N] = ["draws", "verts", "tex", "unif", "fbo", "prog", "state", "upload"];
    static CNT: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];
    pub fn snap() -> [u64; N] {
        std::array::from_fn(|i| CNT[i].load(Relaxed))
    }
    fn add(i: usize, n: u64) {
        CNT[i].fetch_add(n, Relaxed);
    }
    fn upload(p: *const c_void, n: u64) {
        if !p.is_null() {
            add(7, n);
        }
    }
    /// bytes of a w x h image in this GL format and type
    pub fn image_bytes(w: i32, h: i32, format: u32, ty: u32) -> u64 {
        let comps = match format {
            glow::RED | glow::RED_INTEGER | glow::ALPHA | glow::LUMINANCE | glow::DEPTH_COMPONENT => 1,
            glow::RG | glow::RG_INTEGER | glow::LUMINANCE_ALPHA => 2,
            glow::RGB | glow::RGB_INTEGER => 3,
            _ => 4,
        };
        let px = match ty {
            glow::UNSIGNED_BYTE | glow::BYTE => comps,
            glow::HALF_FLOAT | glow::UNSIGNED_SHORT | glow::SHORT => comps * 2,
            glow::FLOAT | glow::UNSIGNED_INT | glow::INT => comps * 4,
            glow::UNSIGNED_SHORT_5_6_5 | glow::UNSIGNED_SHORT_4_4_4_4 | glow::UNSIGNED_SHORT_5_5_5_1 => 2,
            _ => 4, // packed 32-bit types
        };
        w.max(0) as u64 * h.max(0) as u64 * px
    }
    macro_rules! hooks {
        ($( $slot:ident $name:literal fn($($a:ident: $t:ty),*) $body:block )*) => {
            $( static $slot: AtomicUsize = AtomicUsize::new(0); )*
            mod w {
                #[allow(unused_imports)]
                use super::*;
                $(
                    #[allow(non_snake_case, clippy::too_many_arguments)]
                    pub extern "system" fn $slot($($a: $t),*) {
                        $body
                        let f: extern "system" fn($($t),*) = unsafe { std::mem::transmute(super::$slot.load(Relaxed)) };
                        f($($a),*)
                    }
                )*
            }
            /// wrap `real` if `name` is one we count
            pub fn wrap(name: &str, real: *const c_void) -> *const c_void {
                if real.is_null() { return real; }
                $( if name == $name { $slot.store(real as usize, Relaxed); return w::$slot as *const c_void; } )*
                real
            }
        };
    }
    hooks! {
        DRAW_ARRAYS "glDrawArrays" fn(_m: u32, _f: i32, n: i32) { add(0, 1); add(1, n as u64); }
        DRAW_ELEMENTS "glDrawElements" fn(_m: u32, n: i32, _t: u32, _o: *const c_void) { add(0, 1); add(1, n as u64); }
        DRAW_ARRAYS_I "glDrawArraysInstanced" fn(_m: u32, _f: i32, n: i32, k: i32) { add(0, 1); add(1, n as u64 * k as u64); }
        DRAW_ELEMENTS_I "glDrawElementsInstanced" fn(_m: u32, n: i32, _t: u32, _o: *const c_void, k: i32) { add(0, 1); add(1, n as u64 * k as u64); }
        BIND_TEXTURE "glBindTexture" fn(_t: u32, _x: u32) { add(2, 1); }
        UNIFORM4FV "glUniform4fv" fn(_l: i32, _n: i32, _v: *const f32) { add(3, 1); }
        BIND_FB "glBindFramebuffer" fn(_t: u32, _f: u32) { add(4, 1); }
        USE_PROGRAM "glUseProgram" fn(_p: u32) { add(5, 1); }
        BUFFER_DATA "glBufferData" fn(_t: u32, n: isize, d: *const c_void, _u: u32) { upload(d, n as u64); }
        BUFFER_SUB "glBufferSubData" fn(_t: u32, _o: isize, n: isize, d: *const c_void) { upload(d, n as u64); }
        TEX_IMAGE "glTexImage2D" fn(_t: u32, _l: i32, _i: i32, w: i32, h: i32, _b: i32, f: u32, ty: u32, d: *const c_void) { upload(d, image_bytes(w, h, f, ty)); }
        TEX_SUB "glTexSubImage2D" fn(_t: u32, _l: i32, _x: i32, _y: i32, w: i32, h: i32, f: u32, ty: u32, d: *const c_void) { upload(d, image_bytes(w, h, f, ty)); }
        STENCIL_FUNC "glStencilFunc" fn(_a: u32, _b: i32, _c: u32) { add(6, 1); }
        STENCIL_OP "glStencilOp" fn(_a: u32, _b: u32, _c: u32) { add(6, 1); }
        STENCIL_OP_SEP "glStencilOpSeparate" fn(_a: u32, _b: u32, _c: u32, _d: u32) { add(6, 1); }
        STENCIL_MASK "glStencilMask" fn(_a: u32) { add(6, 1); }
        COLOR_MASK "glColorMask" fn(_a: u8, _b: u8, _c: u8, _d: u8) { add(6, 1); }
        BLEND_SEP "glBlendFuncSeparate" fn(_a: u32, _b: u32, _c: u32, _d: u32) { add(6, 1); }
        ENABLE "glEnable" fn(_a: u32) { add(6, 1); }
        DISABLE "glDisable" fn(_a: u32) { add(6, 1); }
        ACTIVE_TEX "glActiveTexture" fn(_a: u32) { add(6, 1); }
        SCISSOR "glScissor" fn(_a: i32, _b: i32, _c: i32, _d: i32) { add(6, 1); }
    }
}

// ---- clocks and counters (the platform ones: `linux/bench.rs`, `win/bench.rs`) ----

fn us(d: Duration) -> f64 {
    d.as_secs_f64() * 1e6
}

/// GPU timestamps (`GL_EXT_disjoint_timer_query`), read `LAG` frames later. Reading also
/// paces the loop: without a swap the CPU would queue frames without limit.
struct GpuClock {
    ring: Vec<Vec<glow::Query>>,
    used: [usize; LAG],
    frame: usize,
    ok: bool,
}
impl GpuClock {
    fn new(g: &glow::Context, stamps: usize) -> Self {
        let ok = g.supported_extensions().contains("GL_EXT_disjoint_timer_query");
        let n = if ok { stamps } else { 0 };
        let ring = (0..LAG).map(|_| (0..n).map(|_| unsafe { g.create_query() }.expect("query")).collect()).collect();
        if ok {
            unsafe { g.get_parameter_i32(GPU_DISJOINT) }; // reading clears it
        }
        GpuClock { ring, used: [0; LAG], frame: 0, ok }
    }
    fn stamp(&mut self, g: &glow::Context) {
        let k = self.frame % LAG;
        if self.ok {
            unsafe { g.query_counter(self.ring[k][self.used[k]], glow::TIMESTAMP) };
            self.used[k] += 1;
        }
    }
    /// move to the next frame; gives the stamps (us) of the frame that used this slot before
    fn next(&mut self, g: &glow::Context) -> Option<Vec<f64>> {
        self.frame += 1;
        let k = self.frame % LAG;
        let n = std::mem::take(&mut self.used[k]);
        if !self.ok && k == 0 {
            unsafe { g.finish() }; // no timer: still keep the CPU from running ahead
        }
        (n > 0).then(|| self.ring[k][..n].iter().map(|q| unsafe { g.get_query_parameter_u64(*q, glow::QUERY_RESULT) } as f64 / 1e3).collect())
    }
    /// the stamps of the frames still in flight, oldest first
    fn drain(&mut self, g: &glow::Context) -> Vec<Vec<f64>> {
        (0..LAG).filter_map(|_| self.next(g)).collect()
    }
    /// the GPU clock was disturbed (suspend, reset) since `new`: the times mean nothing
    fn disjoint(&self, g: &glow::Context) -> bool {
        self.ok && unsafe { g.get_parameter_i32(GPU_DISJOINT) } != 0
    }
}

// ---- measuring ----

/// One value per measured frame, times in us.
#[derive(Default)]
struct Timing {
    /// CPU time (this thread) of each phase; `submit` = glFlush, part of the swap when live
    step: Vec<f64>,
    draw: Vec<f64>,
    flush: Vec<f64>,
    submit: Vec<f64>,
    /// step + draw + flush by the wall clock: also shows waits on the GPU
    wall: Vec<f64>,
    instr: Vec<f64>,
    /// empty without GPU timers
    gpu: Vec<f64>,
    /// [part][frame], wall clock
    part_step: Vec<Vec<f64>>,
    part_draw: Vec<Vec<f64>>,
    /// CPU time of all threads, mean per frame
    proc: f64,
    gpu_mhz: f64,
}

fn timing(world: &mut api::World, c: &mut Canvas<OpenGl>, g: &glow::Context, dt: f32, frames: usize, pace: Option<std::time::Duration>) -> Timing {
    let n = world.part_names().len();
    let mut r = Timing { part_step: vec![vec![]; n], part_draw: vec![vec![]; n], ..Default::default() };
    let instr = Instr::new();
    let mut clock = GpuClock::new(g, 2);
    let (mut gpu, mut mhz, mut proc0) = (vec![], vec![], 0.0);
    let gpu_mhz = gpu_clock_reader();
    for f in 0..WARMUP + frames {
        let on = f >= WARMUP;
        if f == WARMUP {
            proc0 = proc_us();
        }
        let i0 = instr.read();
        let (c0, w0) = (cpu_us(), Instant::now());
        let mut last = w0;
        world.step_with(dt, |i| {
            let now = Instant::now();
            if on { r.part_step[i].push(us(now - last)); }
            last = now;
        });
        let c1 = cpu_us();
        clock.stamp(g);
        let c2 = cpu_us();
        last = Instant::now();
        world.draw_with(c, g, &mut |_, i| {
            let now = Instant::now();
            if on { r.part_draw[i].push(us(now - last)); }
            last = now;
        });
        let c3 = cpu_us();
        c.flush();
        let (c4, w1) = (cpu_us(), Instant::now());
        let i1 = instr.read();
        clock.stamp(g);
        let c5 = cpu_us();
        unsafe { g.flush() };
        let c6 = cpu_us();
        if on {
            r.step.push(c1 - c0);
            r.draw.push(c3 - c2);
            r.flush.push(c4 - c3);
            r.submit.push(c6 - c5);
            r.wall.push(us(w1 - w0));
            r.instr.push((i1 - i0) as f64);
            if f % 50 == 0 && let Some(m) = gpu_mhz() {
                mhz.push(m);
            }
        }
        gpu.extend(clock.next(g));
        if let Some(p) = pace {
            std::thread::sleep(p.saturating_sub(w0.elapsed()));
        }
    }
    r.proc = (proc_us() - proc0) / frames as f64;
    gpu.extend(clock.drain(g));
    if !clock.disjoint(g) {
        r.gpu = gpu.iter().skip(WARMUP).map(|s| s[1] - s[0]).collect();
    }
    mhz.sort_by(f64::total_cmp);
    r.gpu_mhz = mhz.get(mhz.len() / 2).copied().unwrap_or(0.0);
    r
}

/// Per part, one value per frame, times in us.
#[derive(Default, Clone)]
struct PartDetail {
    draw: Vec<f64>,
    /// CPU time to flush this part alone
    flush: Vec<f64>,
    /// GPU time until this part was done (after the one before it); empty without timers
    gpu: Vec<f64>,
    /// instructions of step + draw + flush
    instr: Vec<f64>,
    /// GL calls summed over all frames, see `glprof::NAMES`
    gl: [u64; glprof::N],
}

fn detail(world: &mut api::World, c: &mut Canvas<OpenGl>, g: &glow::Context, dt: f32, frames: usize) -> Vec<PartDetail> {
    let n = world.part_names().len();
    let mut r = vec![PartDetail::default(); n];
    let instr = Instr::new();
    let mut clock = GpuClock::new(g, n + 1);
    let mut gpu = vec![];
    for f in 0..WARMUP + frames {
        let on = f >= WARMUP;
        let mut step_i = vec![0u64; n];
        let mut last_i = instr.read();
        world.step_with(dt, |i| {
            let now = instr.read();
            step_i[i] = now - last_i;
            last_i = now;
        });
        clock.stamp(g);
        let mut last = (glprof::snap(), instr.read(), cpu_us());
        world.draw_with(c, g, &mut |c, i| {
            let c0 = cpu_us();
            c.flush();
            let now = (glprof::snap(), instr.read(), cpu_us());
            clock.stamp(g);
            if on {
                let p = &mut r[i];
                p.draw.push(c0 - last.2);
                p.flush.push(now.2 - c0);
                p.instr.push((step_i[i] + now.1 - last.1) as f64);
                for k in 0..glprof::N {
                    p.gl[k] += now.0[k] - last.0[k];
                }
            }
            last = (now.0, instr.read(), cpu_us());
        });
        unsafe { g.flush() };
        gpu.extend(clock.next(g));
    }
    gpu.extend(clock.drain(g));
    if !clock.disjoint(g) {
        for s in gpu.iter().skip(WARMUP) {
            for (p, t) in r.iter_mut().zip(s.windows(2)) {
                p.gpu.push(t[1] - t[0]);
            }
        }
    }
    r
}

// ---- --bench ----

fn json_list(v: &[f64]) -> String {
    let v: Vec<String> = v.iter().map(|x| if x.fract() == 0.0 { format!("{x}") } else { format!("{x:.2}") }).collect();
    format!("[{}]", v.join(","))
}

/// `--bench ID`: measure one background, print one line of JSON. `start` = process start.
pub fn run(cfg: &Config, o: &Opts, start: Instant) {
    if o.id == "list" {
        // the engine row first, then what is compiled in
        println!("{ENGINE} {}", env!("CARGO_PKG_VERSION"));
        backgrounds::ALL.iter().for_each(|b| println!("{} {}", b.0, b.2));
        return;
    }
    if o.id != ENGINE && backgrounds::resolve(&o.id) != o.id {
        eprintln!("dynb: background \"{}\" is not built in", o.id);
        std::process::exit(2);
    }
    let (w, h) = o.size;
    let mut off = Offscreen::new(w, h, o.detail);
    let (c, g) = (&mut off.canvas, &off.glc);
    let dt = DT * cfg.speed;
    let t = Instant::now();
    let mut world = if o.id == ENGINE {
        struct Empty;
        impl api::Part for Empty {
            fn step(&mut self, _: &mut api::Env, _: f32) {}
            fn draw(&mut self, _: &mut api::util::Cv, _: &api::Env) {}
        }
        api::World::new(cfg, w as f32, h as f32, vec![("empty", Box::new(Empty))])
    } else {
        backgrounds::make_world(&o.id, cfg, w as f32, h as f32)
    };
    let load = us(t.elapsed());
    let t = Instant::now();
    world.step(dt);
    world.draw(c, g);
    c.flush();
    unsafe { g.finish() };
    let (first, startup) = (us(t.elapsed()), us(start.elapsed()));
    for _ in 1..(o.secs / DT) as usize {
        world.step(dt);
    }
    let gl = report::gl_strings(g);
    let quote = |s: &str| format!("\"{}\"", s.replace(['"', '\\'], ""));
    let quotes = |v: &[&str]| v.iter().map(|n| quote(n)).collect::<Vec<_>>().join(",");
    let mut s = format!(
        "{{\"id\":{},\"engine\":{},\"gl_renderer\":{},\"gl_version\":{},\"parts\":[{}]",
        quote(&o.id),
        quote(env!("CARGO_PKG_VERSION")),
        quote(&gl.0),
        quote(&gl.1),
        quotes(&world.part_names())
    );
    if o.detail {
        let parts: Vec<String> = detail(&mut world, c, g, dt, o.frames)
            .iter()
            .map(|p| {
                let gl: Vec<f64> = p.gl.iter().map(|v| *v as f64 / o.frames as f64).collect();
                format!("{{\"flush\":{},\"gpu\":{},\"instr\":{},\"gl\":{}}}", json_list(&p.flush), json_list(&p.gpu), json_list(&p.instr), json_list(&gl))
            })
            .collect();
        let _ = write!(s, ",\"gl_names\":[{}],\"detail\":[{}]}}", quotes(&glprof::NAMES), parts.join(","));
    } else {
        let pace = o.paced.then(|| std::time::Duration::from_secs_f64(1.0 / 60.0));
        let t = timing(&mut world, c, g, if o.paced { cfg.speed / 60.0 } else { dt }, o.frames, pace);
        let [rss, anon, ..] = memory();
        let vram = vram_kb();
        let _ = write!(
            s,
            ",\"load_us\":{load:.0},\"first_us\":{first:.0},\"start_us\":{startup:.0},\"proc_us\":{:.2},\"rss_kb\":{rss},\"anon_kb\":{anon},\"vram_kb\":{vram},\"gpu_mhz\":{:.0}",
            t.proc, t.gpu_mhz
        );
        for (k, v) in [("step", &t.step), ("draw", &t.draw), ("flush", &t.flush), ("submit", &t.submit), ("wall", &t.wall), ("instr", &t.instr), ("gpu", &t.gpu)] {
            let _ = write!(s, ",\"{k}\":{}", json_list(v));
        }
        for (k, v) in [("part_step", &t.part_step), ("part_draw", &t.part_draw)] {
            let _ = write!(s, ",\"{k}\":[{}]", v.iter().map(|p| json_list(p)).collect::<Vec<_>>().join(","));
        }
        s.push('}');
    }
    println!("{s}");
}

// ---- --shot with DYNB_PROF ----

/// DYNB_PROF=1: mean ms per frame over 300 frames, as text on stderr. DYNB_PROF=2
/// (`breakdown`): also per part the flush alone, GPU time and GL calls.
pub fn print_prof(world: &mut api::World, c: &mut Canvas<OpenGl>, g: &glow::Context, dt: f32, breakdown: bool) {
    let ms = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64 / 1000.0;
    let t = timing(world, c, g, dt, 300, None);
    let names = world.part_names();
    for (name, v) in names.iter().zip(&t.part_draw) {
        eprintln!("PROF {name:10} {:.3} ms", ms(v));
    }
    eprintln!("PROF flush      {:.3} ms", ms(&t.flush));
    eprintln!("PROF step       {:.3} ms", ms(&t.step));
    if !t.gpu.is_empty() {
        eprintln!("PROF gpu        {:.3} ms (GPU time, at {:.0} MHz)", ms(&t.gpu), t.gpu_mhz);
    }
    let [rss, anon, file, heap] = memory();
    eprintln!("PROF mem        rss {rss} kB, anon {anon} kB, file {file} kB, heap used {heap} kB");
    // all threads (incl. Mesa's driver threads), per frame
    eprintln!("PROF cpu        {:.3} ms", t.proc / 1000.0);
    if !breakdown {
        return;
    }
    let m = 60;
    let d = detail(world, c, g, dt, m);
    eprintln!("BREAK {:10} {:>7} {:>7} {:>7} {}", "part", "drawms", "flushms", "gpums", glprof::NAMES.map(|n| format!("{n:>7}")).join(" "));
    for (name, p) in names.iter().zip(&d) {
        let gl: Vec<String> = p.gl.iter().map(|v| format!("{:>7.0}", *v as f64 / m as f64)).collect();
        eprintln!("BREAK {name:10} {:7.3} {:7.3} {:7.3} {}", ms(&p.draw), ms(&p.flush), ms(&p.gpu), gl.join(" "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_sizes() {
        assert_eq!(glprof::image_bytes(4, 2, glow::RGBA, glow::UNSIGNED_BYTE), 32);
        assert_eq!(glprof::image_bytes(4, 2, glow::RED, glow::UNSIGNED_BYTE), 8);
        assert_eq!(glprof::image_bytes(4, 2, glow::RG, glow::HALF_FLOAT), 32);
        assert_eq!(glprof::image_bytes(4, 2, glow::RGB, glow::UNSIGNED_SHORT_5_6_5), 16);
    }

    #[test]
    fn json_numbers() {
        assert_eq!(json_list(&[1.0, 2.346, 0.0]), "[1,2.35,0]");
        assert_eq!(json_list(&[]), "[]");
    }
}
