//! Windows side of `crate::bench`: the offscreen context, clocks and counters. No
//! instruction counts, GPU clock or video memory here: they read 0.

use std::{mem::zeroed, sync::LazyLock, time::Instant};

use femtovg::{renderer::OpenGl, Canvas};
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX},
        Threading::{GetCurrentProcess, GetProcessTimes},
    },
};

use super::{fatal, gl::Wgl};
use crate::bench::glprof;

/// GL context on a pbuffer with a femtovg canvas.
pub struct Offscreen {
    pub canvas: Canvas<OpenGl>,
    pub glc: glow::Context,
    _wgl: Wgl,
}
impl Offscreen {
    /// `count` installs the GL call counters
    pub fn new(w: u32, h: u32, count: bool) -> Self {
        let wgl = Wgl::new(Some((w, h))).unwrap_or_else(|e| fatal(&e));
        let load = |n: &str| {
            let p = wgl.load(n);
            if count { glprof::wrap(n, p) } else { p }
        };
        let mut canvas = Canvas::new(unsafe { OpenGl::new_from_function(load) }.unwrap()).unwrap();
        canvas.set_size(w, h, 1.0);
        let glc = unsafe { glow::Context::from_loader_function(load) };
        Offscreen { canvas, glc, _wgl: wgl }
    }
}

/// wall clock: Windows' thread times step in 16 ms, too coarse for one frame
pub fn cpu_us() -> f64 {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed().as_secs_f64() * 1e6
}

/// CPU time of all threads
pub fn proc_us() -> f64 {
    let mut t: [FILETIME; 4] = unsafe { zeroed() };
    let [a, b, c, d] = &mut t;
    unsafe { GetProcessTimes(GetCurrentProcess(), a, b, c, d) };
    let us = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 10.0;
    us(t[2]) + us(t[3])
}

pub struct Instr;
impl Instr {
    pub fn new() -> Self {
        Instr
    }
    pub fn read(&self) -> u64 {
        0
    }
}

pub fn vram_kb() -> u64 {
    0
}

pub fn gpu_clock_reader() -> impl Fn() -> Option<f64> {
    || None
}

/// kB: (working set, private bytes, unknown, unknown)
pub fn memory() -> [u64; 4] {
    let mut m: PROCESS_MEMORY_COUNTERS_EX = unsafe { zeroed() };
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut m).cast::<PROCESS_MEMORY_COUNTERS>(), size) };
    [m.WorkingSetSize as u64 / 1024, m.PrivateUsage as u64 / 1024, 0, 0]
}
