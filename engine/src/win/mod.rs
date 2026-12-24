//! Windows: one child window per monitor behind the desktop icons, drawn with WGL, the
//! tray icon, and the hidden `dynb_ctl` window the store talks to.

mod bench;
mod gl;
mod tray;

pub use bench::*;

use std::{
    mem::zeroed,
    os::windows::io::IntoRawHandle,
    ptr::{null, null_mut},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use femtovg::{Canvas, renderer::OpenGl};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*, OpenGL::SwapBuffers},
        Storage::FileSystem::{FILE_TYPE_DISK, FILE_TYPE_PIPE, GetFileType},
        System::{
            Console::*, LibraryLoader::GetModuleHandleW, Power::*, RemoteDesktop::*, SystemServices::GUID_CONSOLE_DISPLAY_STATE,
            Threading::*,
        },
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::BOOL,
};

use crate::{Config, api, backgrounds, blit_screen, covered, log, report, shared, tray::Shared, write_state};

/// `dynb_ctl` message: wParam 0 = resume, 1 = pause, 2 = toggle
const CTL_PAUSE: u32 = WM_APP + 1;
/// how often to look for covered monitors and a lost desktop
const CHECK: Duration = Duration::from_millis(500);
const PUBLISH: Duration = Duration::from_secs(3);

/// set by the window procedures, read by the render loop
static PAUSED: AtomicBool = AtomicBool::new(false);
static QUIT: AtomicBool = AtomicBool::new(false);
/// monitors or desktop changed: make the windows again
static REBUILD: AtomicBool = AtomicBool::new(false);
static REPAINT: AtomicBool = AtomicBool::new(false);
static LOCKED: AtomicBool = AtomicBool::new(false);
static DISPLAY_OFF: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(u32::MAX);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn message_box(text: &str) {
    unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide("DynB").as_ptr(), MB_OK | MB_ICONERROR) };
}

/// no usable graphics: say so and stop
fn fatal(why: &str) -> ! {
    let text = format!("DynB cannot draw: {why}.\nInstall the current driver from your graphics card maker.");
    eprintln!("dynb: {why}");
    log::write(&format!("stopped: cannot draw: {why}"));
    message_box(&text);
    std::process::exit(1);
}

fn register_class(name: &str, proc: WNDPROC) {
    let name = wide(name);
    let mut c: WNDCLASSW = unsafe { zeroed() };
    // no CS_OWNDC: Windows does not allow it for the layered windows of the 24H2 desktop
    c.lpfnWndProc = proc;
    c.hInstance = unsafe { GetModuleHandleW(null()) };
    c.hCursor = unsafe { LoadCursorW(null_mut(), IDC_ARROW) };
    c.lpszClassName = name.as_ptr();
    unsafe { RegisterClassW(&c) };
}

/// `rect` = x, y, width, height
fn create_window(class: &str, ex: u32, style: u32, [x, y, w, h]: [i32; 4]) -> HWND {
    let title = wide("DynB");
    unsafe {
        CreateWindowExW(ex, wide(class).as_ptr(), title.as_ptr(), style, x, y, w, h, null_mut(), null_mut(), GetModuleHandleW(null()), null())
    }
}

/// First thing in main: physical pixels on every monitor, and a console for the runs that print.
pub fn init() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let bad = |h: HANDLE| h.is_null() || h == INVALID_HANDLE_VALUE;
        // not for the wallpaper itself: closing that console would kill it
        if std::env::args().any(|a| matches!(a.as_str(), "--version" | "--bench" | "--shot")) && bad(GetStdHandle(STD_OUTPUT_HANDLE)) {
            let err = GetStdHandle(STD_ERROR_HANDLE);
            AttachConsole(ATTACH_PARENT_PROCESS);
            if !bad(err) {
                SetStdHandle(STD_ERROR_HANDLE, err);
            }
        }
    }
}

/// What run.sh passes on Linux.
pub fn settings_defaults(c: &mut Config) {
    let get = shared::get_setting;
    c.preset = get("PRESET").filter(|v| !v.is_empty()).unwrap_or_else(|| c.preset.clone());
    c.fps = get("FPS").and_then(|v| v.parse().ok()).unwrap_or(c.fps);
    c.speed = get("SPEED").and_then(|v| v.parse().ok()).unwrap_or(c.speed);
    c.same = get("MONITORS").as_deref() == Some("same");
}

/// without a console (autostart, tray, store) errors and panics go to rust.log, as with run.sh
fn log_to_file() {
    let mut mode = 0;
    let (h, console) = unsafe {
        let h = GetStdHandle(STD_ERROR_HANDLE);
        (h, GetConsoleMode(h, &mut mode) != 0)
    };
    // the store starts us with NUL, which is a character device but no console
    if console || matches!(unsafe { GetFileType(h) }, FILE_TYPE_DISK | FILE_TYPE_PIPE) {
        return;
    }
    let d = shared::runtime_dir();
    let _ = std::fs::create_dir_all(&d);
    if let Ok(f) = std::fs::File::create(d.join("rust.log")) {
        unsafe { SetStdHandle(STD_ERROR_HANDLE, f.into_raw_handle()) };
    }
}

/// log `msg` only when the flag changes
fn set_and_log(flag: &AtomicBool, value: bool, msg: &str) {
    if flag.swap(value, Relaxed) != value {
        log::repeated(msg);
    }
}

unsafe extern "system" fn ctl_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        CTL_PAUSE => match wp {
            0 => PAUSED.store(false, Relaxed),
            1 => PAUSED.store(true, Relaxed),
            _ => {
                PAUSED.fetch_xor(true, Relaxed);
            }
        },
        WM_CLOSE => QUIT.store(true, Relaxed),
        WM_DISPLAYCHANGE => REBUILD.store(true, Relaxed),
        WM_ENDSESSION if wp != 0 => log::write("stopped: Windows is shutting down or signing out"),
        WM_WTSSESSION_CHANGE => match wp as u32 {
            WTS_SESSION_LOCK => set_and_log(&LOCKED, true, "drawing paused: screen locked"),
            WTS_SESSION_UNLOCK => set_and_log(&LOCKED, false, "drawing again: screen unlocked"),
            _ => {}
        },
        // the only power setting registered is the display state: 0 = off
        WM_POWERBROADCAST if wp as u32 == PBT_POWERSETTINGCHANGE => {
            let s = unsafe { &*(lp as *const POWERBROADCAST_SETTING) };
            let off = s.Data[0] == 0;
            set_and_log(&DISPLAY_OFF, off, if off { "drawing paused: display off" } else { "drawing again: display on" });
        }
        _ if msg == TASKBAR_CREATED.load(Relaxed) => REBUILD.store(true, Relaxed),
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    0
}

/// Wallpaper windows: never input or focus.
unsafe extern "system" fn wall_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            unsafe { ValidateRect(hwnd, null()) };
            REPAINT.store(true, Relaxed);
            0
        }
        // without a desktop to sit in: stay under every other window
        WM_WINDOWPOSCHANGING if unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32 & WS_CHILD == 0 => {
            let p = unsafe { &mut *(lp as *mut WINDOWPOS) };
            p.hwndInsertAfter = HWND_BOTTOM;
            p.flags &= !SWP_NOZORDER;
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

/// `--window`
unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CLOSE => QUIT.store(true, Relaxed),
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            unsafe { ValidateRect(hwnd, null()) };
            REPAINT.store(true, Relaxed);
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    0
}

/// Where the wallpaper windows go: children of `parent`, just under `below` (the icons).
struct Desktop {
    parent: HWND,
    below: HWND,
    /// Windows 11 24H2+: Progman has no surface of its own, children must be layered
    raised: bool,
}

fn child(parent: HWND, after: HWND, class: &str) -> HWND {
    unsafe { FindWindowExW(parent, after, wide(class).as_ptr(), null()) }
}

/// (Progman, the window holding the icons' view, that view)
fn icons() -> Option<(HWND, HWND, HWND)> {
    let progman = unsafe { FindWindowW(wide("Progman").as_ptr(), null()) };
    if progman.is_null() {
        return None;
    }
    let view = child(progman, null_mut(), "SHELLDLL_DefView");
    if !view.is_null() {
        return Some((progman, progman, view));
    }
    let mut w = child(null_mut(), null_mut(), "WorkerW");
    while !w.is_null() {
        let view = child(w, null_mut(), "SHELLDLL_DefView");
        if !view.is_null() {
            return Some((progman, w, view));
        }
        w = child(null_mut(), w, "WorkerW");
    }
    None
}

fn desktop() -> Option<Desktop> {
    let progman = unsafe { FindWindowW(wide("Progman").as_ptr(), null()) };
    if progman.is_null() {
        return None;
    }
    // ask Explorer to split the desktop so that something can sit between wallpaper and icons
    for (w, l) in [(0xD, 1), (0, 0)] {
        let mut r = 0;
        unsafe { SendMessageTimeoutW(progman, 0x052C, w, l, SMTO_NORMAL, 1000, &mut r) };
    }
    let (progman, host, view) = icons()?;
    if host == progman {
        let raised = unsafe { GetWindowLongPtrW(progman, GWL_EXSTYLE) } as u32 & WS_EX_NOREDIRECTIONBITMAP != 0;
        return Some(Desktop { parent: progman, below: view, raised });
    }
    // classic layout: the empty WorkerW right after the one with the icons
    let worker = child(null_mut(), host, "WorkerW");
    (!worker.is_null()).then_some(Desktop { parent: worker, below: null_mut(), raised: false })
}

/// Make `hwnd` part of the desktop at `rect` (screen coordinates); false if Windows refuses.
fn attach(hwnd: HWND, d: &Desktop, rect: RECT) -> bool {
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_STYLE, (WS_CHILD | WS_DISABLED | WS_CLIPSIBLINGS | WS_CLIPCHILDREN) as isize);
        if SetParent(hwnd, d.parent).is_null() {
            return false;
        }
        // only once it is a child: set before, Windows never shows the window
        if d.raised {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED as isize);
            SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
        }
        let mut p = POINT { x: rect.left, y: rect.top };
        ScreenToClient(d.parent, &mut p);
        let after = if d.below.is_null() { HWND_TOP } else { d.below };
        SetWindowPos(hwnd, after, p.x, p.y, rect.right - rect.left, rect.bottom - rect.top, SWP_NOACTIVATE);
        // the WorkerW child that paints the still wallpaper has to stay under us
        if d.raised {
            let still = child(d.parent, null_mut(), "WorkerW");
            if !still.is_null() {
                SetWindowPos(still, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
        true
    }
}

fn monitor_info(m: HMONITOR) -> MONITORINFOEXW {
    let mut i: MONITORINFOEXW = unsafe { zeroed() };
    i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    unsafe { GetMonitorInfoW(m, (&raw mut i).cast()) };
    i
}

fn monitors() -> Vec<HMONITOR> {
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        unsafe { (*(out as *mut Vec<HMONITOR>)).push(m) };
        1
    }
    let mut out: Vec<HMONITOR> = vec![];
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(add), (&raw mut out) as LPARAM) };
    out
}

/// Rects of the windows that can hide the desktop.
fn windows_on_screen() -> Vec<[i32; 4]> {
    unsafe extern "system" fn add(w: HWND, out: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(w) == 0 || IsIconic(w) != 0 {
                return 1;
            }
            // click-through overlays cover the screen without hiding it
            if GetWindowLongPtrW(w, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0 {
                return 1;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(w, &mut pid);
            let mut cloaked = 0u32;
            DwmGetWindowAttribute(w, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
            let mut class = [0u16; 16];
            let n = GetClassNameW(w, class.as_mut_ptr(), 16).max(0) as usize;
            let class = String::from_utf16_lossy(&class[..n]);
            let mut r: RECT = zeroed();
            if pid != GetCurrentProcessId() && cloaked == 0 && !["Progman", "WorkerW", "dynb_wallpaper"].contains(&class.as_str()) && GetWindowRect(w, &mut r) != 0 {
                (*(out as *mut Vec<[i32; 4]>)).push([r.left, r.top, r.right, r.bottom]);
            }
        }
        1
    }
    let mut out: Vec<[i32; 4]> = vec![];
    unsafe { EnumWindows(Some(add), (&raw mut out) as LPARAM) };
    out
}

struct Screen {
    hwnd: HWND,
    dc: HDC,
    /// null for `--window`
    monitor: HMONITOR,
    name: String,
    /// window size in pixels
    size: (u32, u32),
    /// its scene in `App::worlds`
    world: Option<usize>,
    /// nothing to see: covered by a window, or minimised
    hidden: bool,
    /// nothing drawn yet, or Windows asked for a repaint (matters while paused)
    dirty: bool,
    frames: u32,
}

struct App {
    cfg: Config,
    wgl: gl::Wgl,
    canvas: Option<Canvas<OpenGl>>,
    glc: Option<glow::Context>,
    screens: Vec<Screen>,
    /// as on Linux: one scene per monitor, kept when it goes; `--same`: one per size
    worlds: Vec<api::World>,
    world_sizes: Vec<(u32, u32)>,
    /// the windows are children of the desktop (else bottom-most popups)
    on_desktop: bool,
    /// Explorer had no icons view when the windows were made: look again
    no_icons: bool,
    u: report::Usage,
    gpu: Option<(String, String)>,
}

impl App {
    fn drop_screens(&mut self) {
        self.wgl.make_home_current();
        for s in self.screens.drain(..) {
            unsafe {
                ReleaseDC(s.hwnd, s.dc);
                DestroyWindow(s.hwnd);
            }
        }
    }

    fn add_screen(&mut self, hwnd: HWND, monitor: HMONITOR, name: String, size: (u32, u32)) {
        let dc = unsafe { GetDC(hwnd) };
        if !self.wgl.set_format(dc) || !self.wgl.make_current(dc) {
            eprintln!("dynb: cannot draw on {name}");
            log::error(&format!("cannot draw on screen {name}"));
            unsafe { DestroyWindow(hwnd) };
            return;
        }
        self.wgl.no_vsync();
        if self.canvas.is_none() {
            let load = |n: &str| self.wgl.load(n);
            let renderer = unsafe { OpenGl::new_from_function(load) }.expect("femtovg renderer");
            self.canvas = Some(Canvas::new(renderer).expect("canvas"));
            let glc = unsafe { glow::Context::from_loader_function(load) };
            let g = report::gl_strings(&glc);
            eprintln!("GPU {} | {}", g.0, g.1);
            log::write(&format!("GPU {}, driver {}", g.0, g.1));
            self.gpu = Some(g);
            self.glc = Some(glc);
        }
        let scale = unsafe { GetDpiForWindow(hwnd) } * 100 / 96;
        log::repeated(&format!("screen {name}: {}x{} pixels, scale {scale}%", size.0, size.1));
        self.screens.push(Screen { hwnd, dc, monitor, name, size, world: None, hidden: false, dirty: true, frames: 0 });
        self.give_world(self.screens.len() - 1);
    }

    /// Scene for screen `i` at its size.
    fn give_world(&mut self, i: usize) {
        let size = self.screens[i].size;
        let same = self.cfg.same;
        let others = || self.screens.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, s)| s);
        if let Some(k) = others().find(|s| same && s.size == size && s.world.is_some()).map(|s| s.world) {
            self.screens[i].world = k;
            return;
        }
        let k = (0..).find(|k| others().all(|s| s.world != Some(*k))).unwrap();
        self.screens[i].world = Some(k);
        match self.worlds.get_mut(k) {
            Some(w) => {
                if self.world_sizes[k] != size {
                    w.resize(size.0 as f32, size.1 as f32);
                    self.world_sizes[k] = size;
                }
            }
            None => {
                api::util::set_screen(if same { 0 } else { k as u32 });
                self.worlds.push(backgrounds::make_world(&self.cfg.preset, &self.cfg, size.0 as f32, size.1 as f32));
                self.world_sizes.push(size);
            }
        }
    }

    /// The `--window` window.
    fn open_window(&mut self) {
        register_class("dynb_window", Some(window_proc));
        let mut r = RECT { left: 0, top: 0, right: 960, bottom: 540 };
        unsafe { AdjustWindowRectEx(&mut r, WS_OVERLAPPEDWINDOW, 0, 0) };
        let hwnd = create_window("dynb_window", 0, WS_OVERLAPPEDWINDOW, [CW_USEDEFAULT, CW_USEDEFAULT, r.right - r.left, r.bottom - r.top]);
        unsafe { SetWindowTextW(hwnd, wide(&format!("DynB {}", self.cfg.preset)).as_ptr()) };
        self.add_screen(hwnd, null_mut(), "window".into(), (960, 540));
        unsafe { ShowWindow(hwnd, SW_SHOW) };
    }

    /// (Re)make one window per monitor; the scenes stay.
    fn build(&mut self) {
        self.drop_screens();
        let desk = desktop();
        self.on_desktop = desk.is_some();
        self.no_icons = icons().is_none();
        for m in monitors() {
            let info = monitor_info(m);
            let r = info.monitorInfo.rcMonitor;
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            if w <= 0 || h <= 0 {
                continue;
            }
            let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let popup = WS_POPUP | WS_DISABLED | WS_CLIPSIBLINGS | WS_CLIPCHILDREN;
            let mut hwnd = create_window("dynb_wallpaper", ex, popup, [r.left, r.top, w, h]);
            if desk.as_ref().is_some_and(|d| !attach(hwnd, d, r)) {
                eprintln!("dynb: cannot attach to the desktop");
                log::error("cannot attach to the desktop");
                unsafe { DestroyWindow(hwnd) };
                hwnd = create_window("dynb_wallpaper", ex, popup, [r.left, r.top, w, h]);
                self.on_desktop = false;
            }
            let device = info.szDevice;
            let name = String::from_utf16_lossy(&device[..device.iter().position(|&c| c == 0).unwrap_or(device.len())]);
            self.add_screen(hwnd, m, name.trim_start_matches(r"\\.\").to_string(), (w as u32, h as u32));
        }
        let desktop = match &desk {
            Some(d) if d.raised => "behind the icons (Windows 11 24H2 desktop)",
            Some(_) => "behind the icons (classic desktop)",
            None => "below all windows (no desktop found)",
        };
        log::repeated(&format!("{} screen(s) {desktop}", self.screens.len()));
        // warm up off screen (caches, shaders): the windows cover the old wallpaper once shown
        for s in &self.screens {
            let (Some(k), Some(canvas), Some(glc)) = (s.world, self.canvas.as_mut(), self.glc.as_ref()) else { continue };
            if self.wgl.make_current(s.dc) {
                canvas.set_size(s.size.0, s.size.1, 1.0);
                self.worlds[k].draw(canvas, glc);
                canvas.flush();
            }
        }
        // shown without taking focus; the popups go to the bottom (`wall_proc`)
        for s in &self.screens {
            unsafe { ShowWindow(s.hwnd, SW_SHOWNA) };
        }
    }

    /// Look for covered monitors (`--window`: minimised or resized).
    fn check(&mut self) {
        if self.cfg.window {
            let Some(s) = self.screens.first_mut() else { return };
            let mut r: RECT = unsafe { zeroed() };
            unsafe { GetClientRect(s.hwnd, &mut r) };
            let size = (r.right as u32, r.bottom as u32);
            s.hidden = unsafe { IsIconic(s.hwnd) } != 0 || size.0 == 0 || size.1 == 0;
            if !s.hidden && size != s.size {
                s.size = size;
                s.dirty = true;
                self.give_world(0);
            }
            return;
        }
        let windows = windows_on_screen();
        for s in self.screens.iter_mut() {
            let r = monitor_info(s.monitor).monitorInfo.rcWork;
            s.hidden = covered([r.left, r.top, r.right, r.bottom], &windows);
        }
    }

    fn visible(&self) -> bool {
        !LOCKED.load(Relaxed) && !DISPLAY_OFF.load(Relaxed) && self.screens.iter().any(|s| !s.hidden)
    }

    /// Step (`dt` 0: not) and draw every visible screen.
    fn render(&mut self, dt: f32) {
        let (Some(canvas), Some(glc)) = (self.canvas.as_mut(), self.glc.as_ref()) else { return };
        let mut drew = false;
        for (k, world) in self.worlds.iter_mut().enumerate() {
            let mut shown = self.screens.iter_mut().filter(|s| s.world == Some(k)).peekable();
            if shown.peek().is_none() {
                continue; // its monitor is gone
            }
            if dt > 0.0 {
                let t = Instant::now();
                world.step(dt);
                self.u.step += t.elapsed().as_secs_f64();
            }
            // drawn on the first monitor, which is shown last: the others copy its back buffer
            let mut first: Option<&mut Screen> = None;
            for s in shown.filter(|s| !s.hidden) {
                let t = Instant::now();
                if first.as_ref().is_some_and(|f| self.wgl.make_current_read(s.dc, f.dc)) {
                    unsafe {
                        blit_screen(glc, s.size);
                        SwapBuffers(s.dc);
                    }
                    s.frames += 1;
                    s.dirty = false;
                    self.u.swap += t.elapsed().as_secs_f64();
                    continue;
                }
                if !self.wgl.make_current(s.dc) {
                    continue;
                }
                canvas.set_size(s.size.0, s.size.1, 1.0);
                world.draw(canvas, glc);
                let t = Instant::now();
                canvas.flush();
                self.u.flush += t.elapsed().as_secs_f64();
                if first.is_none() {
                    first = Some(s);
                } else {
                    // the driver cannot copy between windows: each one is drawn
                    unsafe { SwapBuffers(s.dc) };
                    s.frames += 1;
                    s.dirty = false;
                }
            }
            if let Some(s) = first {
                let t = Instant::now();
                self.wgl.make_current(s.dc);
                unsafe { SwapBuffers(s.dc) };
                s.frames += 1;
                s.dirty = false;
                self.u.swap += t.elapsed().as_secs_f64();
                drew = true;
            }
        }
        if drew {
            self.u.ticks += 1;
        }
    }
}

/// start time of a process, 0 when unknown
fn started(pid: u32) -> u64 {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return 0;
        }
        let mut t: [FILETIME; 4] = zeroed();
        let [a, b, c, d] = &mut t;
        GetProcessTimes(p, a, b, c, d);
        CloseHandle(p);
        (t[0].dwHighDateTime as u64) << 32 | t[0].dwLowDateTime as u64
    }
}

/// stop wallpapers started before this one; newer ones win, so quick restarts can't kill each other
fn retire_others() {
    let me = unsafe { GetCurrentProcessId() };
    let mine = (started(me), me);
    let mut w = child(null_mut(), null_mut(), "dynb_ctl");
    while !w.is_null() {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(w, &mut pid) };
        if (started(pid), pid) < mine {
            log::write(&format!("replacing the older wallpaper (process {pid})"));
            unsafe { PostMessageW(w, WM_CLOSE, 0, 0) };
        }
        w = child(null_mut(), w, "dynb_ctl");
    }
}

/// The normal wallpaper has to be painted again where we were: set it to what it is
/// (a null path would mean the Windows default). Not when another dynb took over.
fn repaint_desktop(ctl: HWND) {
    if another(ctl) {
        return;
    }
    let mut path = [0u16; 1024];
    unsafe {
        if SystemParametersInfoW(SPI_GETDESKWALLPAPER, path.len() as u32, path.as_mut_ptr().cast(), 0) != 0 {
            SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, path.as_mut_ptr().cast(), 0);
        }
    }
}

/// is another dynb running?
fn another(ctl: HWND) -> bool {
    let first = child(null_mut(), null_mut(), "dynb_ctl");
    first != ctl || !child(null_mut(), ctl, "dynb_ctl").is_null()
}

/// Sleep until a message arrives or `timeout` passes (None = until a message), then handle
/// all messages. The high-resolution timer keeps frames on time without raising the system's rate.
fn wait(timer: HANDLE, timeout: Option<Duration>) {
    unsafe {
        let mut handles = 0;
        let mut ms = INFINITE;
        if let Some(t) = timeout {
            // negative = relative, in 100 ns
            let due = -((t.as_nanos() / 100).max(1) as i64);
            if !timer.is_null() && SetWaitableTimer(timer, &due, 0, None, null(), 0) != 0 {
                handles = 1;
            } else {
                ms = t.as_micros().div_ceil(1000) as u32;
            }
        }
        MsgWaitForMultipleObjectsEx(handles, &timer, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        let mut m: MSG = zeroed();
        while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

fn frame_timer() -> HANDLE {
    unsafe {
        let t = CreateWaitableTimerExW(null(), null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS);
        // before Windows 10 1803
        if t.is_null() { CreateWaitableTimerExW(null(), null(), 0, TIMER_ALL_ACCESS) } else { t }
    }
}

/// The wallpaper (or `--window`): runs until quit.
pub fn run(cfg: Config, start: Instant) {
    let mut ctl = null_mut();
    if !cfg.window {
        log_to_file();
        register_class("dynb_wallpaper", Some(wall_proc));
        register_class("dynb_ctl", Some(ctl_proc));
        TASKBAR_CREATED.store(unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) }, Relaxed);
        ctl = create_window("dynb_ctl", WS_EX_TOOLWINDOW, WS_POPUP, [0, 0, 0, 0]);
        unsafe {
            WTSRegisterSessionNotification(ctl, NOTIFY_FOR_THIS_SESSION);
            RegisterPowerSettingNotification(ctl, &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        }
    }
    let wgl = gl::Wgl::new(None).unwrap_or_else(|e| fatal(&e));
    let mut app = App {
        cfg: cfg.clone(),
        wgl,
        canvas: None,
        glc: None,
        screens: vec![],
        worlds: vec![],
        world_sizes: vec![],
        on_desktop: false,
        no_icons: false,
        u: report::Usage::default(),
        gpu: None,
    };
    if cfg.window {
        app.open_window();
    } else {
        app.build();
        report::write_info(&cfg, app.gpu.as_ref());
    }
    let sh = Arc::new(Shared {
        paused: AtomicBool::new(false),
        fps: AtomicU32::new(cfg.fps.round() as u32),
        screen_fps: Mutex::new(vec![]),
    });
    let tray = (!cfg.window).then(|| tray::spawn(sh.clone(), ctl));
    let timer = frame_timer();

    let fps = sh.fps.load(Relaxed).max(1);
    let period = Duration::from_secs_f32(1.0 / fps as f32);
    let sim_dt = cfg.speed / fps as f32;
    let mut paused = false;
    let mut next = Instant::now();
    let mut pub_t = Instant::now();
    let mut log_t = Instant::now();
    let mut log_frames: Vec<u32> = vec![];
    let mut checked: Option<Instant> = None;
    let mut handoff = !cfg.window;
    while !QUIT.load(Relaxed) {
        if REBUILD.swap(false, Relaxed) {
            log::repeated("monitors or desktop changed, making the windows again");
            app.build();
            checked = None;
        }
        if checked.is_none_or(|t| t.elapsed() >= CHECK) {
            // Explorer gone (its children die with it), or a desktop that was not there yet
            let lost = app.screens.iter().any(|s| unsafe { IsWindow(s.hwnd) } == 0);
            if !cfg.window && (lost || (app.no_icons && icons().is_some())) {
                log::error(if lost { "lost the desktop (Explorer restarted?), making the windows again" } else { "the desktop icons appeared" });
                app.build();
            }
            app.check();
            checked = Some(Instant::now());
        }
        let want = PAUSED.load(Relaxed);
        if want != paused {
            paused = want;
            log::write(if paused { "paused" } else { "resumed" });
            sh.paused.store(paused, Relaxed);
            if let Some(t) = &tray {
                write_state(paused);
                t.update();
            }
            next = Instant::now();
            pub_t = Instant::now();
            for s in app.screens.iter_mut() {
                s.frames = 0;
            }
            log_frames.clear();
        }
        if REPAINT.swap(false, Relaxed) {
            app.screens.iter_mut().for_each(|s| s.dirty = true);
        }
        let visible = app.visible();
        let now = Instant::now();
        if paused {
            if visible && app.screens.iter().any(|s| s.dirty && !s.hidden) {
                app.render(0.0);
            }
        } else if visible && now >= next {
            app.render(sim_dt);
            next += period;
            if next < now {
                next = now + period; // fell behind (or was hidden): don't burst
            }
        }
        if handoff && (!app.screens.is_empty() && (start.elapsed() > PUBLISH || app.screens.iter().all(|s| s.frames > 0))) {
            handoff = false;
            retire_others();
            write_state(paused); // only now: if this one died early, the old one's state stays true
        }
        // no monitor to draw on: leave the desktop to the one that works
        if handoff && start.elapsed() > PUBLISH && another(ctl) {
            log::write("stopped: no screen to draw on, leaving it to the other DynB");
            break;
        }
        let el = pub_t.elapsed();
        if !paused && el >= PUBLISH {
            let secs = el.as_secs_f32();
            if log_frames.len() != app.screens.len() {
                log_frames = vec![0; app.screens.len()];
            }
            let fps: Vec<f32> = app
                .screens
                .iter_mut()
                .enumerate()
                .map(|(i, s)| {
                    log_frames[i] += s.frames;
                    let f = s.frames as f32 / secs;
                    s.frames = 0;
                    f
                })
                .collect();
            if !cfg.window {
                let names: Vec<String> = app.screens.iter().map(|s| s.name.clone()).collect();
                report::write_usage(&mut app.worlds, &mut app.u, &fps, &names);
            }
            if let Ok(mut v) = sh.screen_fps.lock() {
                *v = fps;
            }
            pub_t = Instant::now();
        }
        if log_t.elapsed() >= Duration::from_secs(60) {
            let secs = log_t.elapsed().as_secs_f32();
            let v: Vec<String> = log_frames.iter().map(|&n| format!("{:.1}", n as f32 / secs)).collect();
            eprintln!("FPS {}", v.join(" "));
            log_frames.iter_mut().for_each(|n| *n = 0);
            log_t = Instant::now();
        }
        // paused or nothing to see: no frame timer. Paused sleeps until a message, unless
        // a covered screen still waits for its picture.
        let timeout = if !paused && app.visible() {
            Some(next.saturating_duration_since(Instant::now()))
        } else if !paused || handoff || app.screens.iter().any(|s| s.dirty) {
            Some(CHECK)
        } else {
            None
        };
        wait(timer, timeout);
    }
    if QUIT.load(Relaxed) {
        log::write("stopped: asked to quit (tray, or a new DynB took over)");
    }

    if let Some(t) = tray {
        t.close();
    }
    let restore = app.on_desktop;
    app.drop_screens();
    if restore {
        repaint_desktop(ctl);
    }
}
