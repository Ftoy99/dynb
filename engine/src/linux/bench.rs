//! Linux side of `crate::bench`: the offscreen context, clocks and counters.

use std::{
    ffi::c_void,
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    rc::Rc,
};

use femtovg::{renderer::OpenGl, Canvas};
use khronos_egl as egl;
use wayland_client::Connection;

use super::Egl;
use crate::bench::glprof;

/// GLES context on pbuffers (no window, no compositor) with a femtovg canvas.
pub struct Offscreen {
    _egl: Rc<Egl>,
    pub canvas: Canvas<OpenGl>,
    pub glc: glow::Context,
    _conn: Option<Connection>,
}
impl Offscreen {
    /// `count` installs the GL call counters
    pub fn new(w: u32, h: u32, count: bool) -> Self {
        // no Wayland: EGL's default display, the X server
        let conn = Connection::connect_to_env().ok();
        let native = conn.as_ref().map_or(egl::DEFAULT_DISPLAY, |c| c.backend().display_ptr() as egl::NativeDisplayType);
        let egl = Rc::new(egl::Instance::new(egl::Static));
        let display = unsafe { egl.get_display(native) }.expect("no display");
        egl.initialize(display).expect("init");
        egl.bind_api(egl::OPENGL_ES_API).unwrap();
        let attrs = [
            egl::RED_SIZE, 8, egl::GREEN_SIZE, 8, egl::BLUE_SIZE, 8, egl::ALPHA_SIZE, 8, egl::STENCIL_SIZE, 8,
            egl::SURFACE_TYPE, egl::PBUFFER_BIT, egl::RENDERABLE_TYPE, egl::OPENGL_ES3_BIT, egl::NONE,
        ];
        let config = egl.choose_first_config(display, &attrs).unwrap().expect("pbuffer config");
        let ctx = egl.create_context(display, config, None, &[egl::CONTEXT_MAJOR_VERSION, 3, egl::NONE]).unwrap();
        let surf = egl.create_pbuffer_surface(display, config, &[egl::WIDTH, w as i32, egl::HEIGHT, h as i32, egl::NONE]).unwrap();
        egl.make_current(display, Some(surf), Some(surf), Some(ctx)).unwrap();
        let load = |n: &str| {
            let p = egl.get_proc_address(n).map_or(std::ptr::null(), |p| p as *const c_void);
            if count { glprof::wrap(n, p) } else { p }
        };
        let mut canvas = Canvas::new(unsafe { OpenGl::new_from_function(load) }.unwrap()).unwrap();
        canvas.set_size(w, h, 1.0);
        let glc = unsafe { glow::Context::from_loader_function(load) };
        Offscreen { _egl: egl, canvas, glc, _conn: conn }
    }
}

fn clock_us(id: libc::clockid_t) -> f64 {
    let mut t: libc::timespec = unsafe { std::mem::zeroed() };
    unsafe { libc::clock_gettime(id, &mut t) };
    t.tv_sec as f64 * 1e6 + t.tv_nsec as f64 / 1e3
}
/// CPU time of this thread: time spent preempted or asleep does not count
pub fn cpu_us() -> f64 {
    clock_us(libc::CLOCK_THREAD_CPUTIME_ID)
}
/// CPU time of all threads (Mesa's included)
pub fn proc_us() -> f64 {
    clock_us(libc::CLOCK_PROCESS_CPUTIME_ID)
}
/// User-space instructions run by this thread (`perf_event_open` on ourselves, allowed
/// for normal users up to perf_event_paranoid 2). Hardly moves with machine load.
pub struct Instr(Option<OwnedFd>);
impl Instr {
    pub fn new() -> Self {
        // struct perf_event_attr, version 0 (64 bytes): type HARDWARE (0) + size,
        // config INSTRUCTIONS (1), ..., flags exclude_kernel (bit 5) + exclude_hv (bit 6)
        let attr: [u64; 8] = [64 << 32, 1, 0, 0, 0, 1 << 5 | 1 << 6, 0, 0];
        let fd = unsafe { libc::syscall(libc::SYS_perf_event_open, attr.as_ptr(), 0, -1, -1, 8 /* CLOEXEC */) };
        Instr((fd >= 0).then(|| unsafe { OwnedFd::from_raw_fd(fd as i32) }))
    }
    /// count so far; 0 when not available
    pub fn read(&self) -> u64 {
        let mut v = 0u64;
        if let Some(fd) = &self.0 {
            unsafe { libc::read(fd.as_raw_fd(), &mut v as *mut u64 as *mut c_void, 8) };
        }
        v
    }
}

/// Video memory of this process in kB and the GPU's PCI address, from the kernel (DRM fdinfo).
fn drm_info() -> Option<(u64, String)> {
    std::fs::read_dir("/proc/self/fdinfo").ok()?.flatten().find_map(|e| {
        let s = std::fs::read_to_string(e.path()).ok()?;
        let get = |k: &str| s.lines().find_map(|l| Some(l.strip_prefix(k)?.split_whitespace().next()?.to_string()));
        let vram: u64 = get("drm-memory-vram:").or(get("drm-resident-vram:"))?.parse().ok()?;
        (vram > 0).then_some((vram, get("drm-pdev:")?))
    })
}
/// kB of video memory in use, 0 when unknown
pub fn vram_kb() -> u64 {
    drm_info().map_or(0, |d| d.0)
}
/// reads the GPU core clock in MHz, None when unknown
pub fn gpu_clock_reader() -> impl Fn() -> Option<f64> {
    let freq = drm_info().and_then(|d| gpu_freq_file(&d.1));
    move || Some(freq.as_ref().and_then(|p| std::fs::read_to_string(p).ok()?.trim().parse::<f64>().ok())? / 1e6)
}
/// sysfs file with the GPU core clock in Hz
fn gpu_freq_file(pdev: &str) -> Option<std::path::PathBuf> {
    let d = std::fs::read_dir(format!("/sys/bus/pci/devices/{pdev}/hwmon")).ok()?.flatten().next()?;
    Some(d.path().join("freq1_input"))
}

/// kB after giving freed heap back: (rss, anon, file, heap in use)
pub fn memory() -> [u64; 4] {
    unsafe { libc::malloc_trim(0) };
    let st = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kb = |k: &str| st.lines().find_map(|l| l.strip_prefix(k)?.split_whitespace().next()?.parse().ok()).unwrap_or(0);
    [kb("VmRSS:"), kb("RssAnon:"), kb("RssFile:"), unsafe { libc::mallinfo2() }.uordblks as u64 / 1024]
}
