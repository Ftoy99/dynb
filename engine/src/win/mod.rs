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
    sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    time::{Duration, Instant},
};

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

use crate::{
    Config, covered, log, shared,
    stage::{self, PUBLISH, Stage},
    write_state,
};

/// `dynb_ctl` message: wParam 0 = resume, 1 = pause, 2 = toggle
const CTL_PAUSE: u32 = WM_APP + 1;
/// FPS changed in the settings
const CTL_FPS: u32 = WM_APP + 3;
/// how often to look for covered monitors and a lost desktop
const CHECK: Duration = Duration::from_millis(500);

/// set by the window procedures, read by the render loop
static PAUSED: AtomicBool = AtomicBool::new(false);
static NEW_FPS: AtomicBool = AtomicBool::new(false);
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
        CTL_FPS => NEW_FPS.store(true, Relaxed),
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

/// The window on one monitor (or `--window`).
struct Pane {
    hwnd: HWND,
    dc: HDC,
    /// null for `--window`
    monitor: HMONITOR,
    name: String,
    /// nothing to see: covered by a window, or minimised
    hidden: bool,
    /// nothing drawn yet, or Windows asked for a repaint (matters while paused)
    dirty: bool,
}

impl stage::Pane for Pane {
    type Gl = gl::Wgl;
    fn ready(&self, _: bool) -> bool {
        !self.hidden
    }
    fn bind(&self, wgl: &gl::Wgl, read: Option<&Self>) -> bool {
        match read {
            Some(r) => wgl.make_current_read(self.dc, r.dc),
            None => wgl.make_current(self.dc),
        }
    }
    fn present(&mut self, _: &gl::Wgl) {
        unsafe { SwapBuffers(self.dc) };
        self.dirty = false;
    }
}

struct App {
    wgl: gl::Wgl,
    stage: Stage<Pane>,
    /// the windows are children of the desktop (else bottom-most popups)
    on_desktop: bool,
    /// Explorer had no icons view when the windows were made: look again
    no_icons: bool,
}

impl App {
    fn drop_screens(&mut self) {
        self.wgl.make_home_current();
        for s in self.stage.screens.drain(..) {
            unsafe {
                ReleaseDC(s.pane.hwnd, s.pane.dc);
                DestroyWindow(s.pane.hwnd);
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
        self.stage.init(|n| self.wgl.load(n));
        let scale = unsafe { GetDpiForWindow(hwnd) } * 100 / 96;
        log::repeated(&format!("screen {name}: {}x{} pixels, scale {scale}%", size.0, size.1));
        self.stage.screens.push(stage::Screen::new(Pane { hwnd, dc, monitor, name, hidden: false, dirty: true }));
        self.stage.fit(self.stage.screens.len() - 1, size);
    }

    /// The `--window` window.
    fn open_window(&mut self) {
        register_class("dynb_window", Some(window_proc));
        let mut r = RECT { left: 0, top: 0, right: 960, bottom: 540 };
        unsafe { AdjustWindowRectEx(&mut r, WS_OVERLAPPEDWINDOW, 0, 0) };
        let hwnd = create_window("dynb_window", 0, WS_OVERLAPPEDWINDOW, [CW_USEDEFAULT, CW_USEDEFAULT, r.right - r.left, r.bottom - r.top]);
        unsafe { SetWindowTextW(hwnd, wide(&format!("DynB {}", self.stage.cfg.preset)).as_ptr()) };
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
        log::repeated(&format!("{} screen(s) {desktop}", self.stage.screens.len()));
        // warm up off screen (caches, shaders): the windows cover the old wallpaper once shown
        self.stage.warm_up(&self.wgl);
        // shown without taking focus; the popups go to the bottom (`wall_proc`)
        for s in &self.stage.screens {
            unsafe { ShowWindow(s.pane.hwnd, SW_SHOWNA) };
        }
    }

    /// Look for covered monitors (`--window`: minimised or resized).
    fn check(&mut self) {
        if self.stage.cfg.window {
            let Some(s) = self.stage.screens.first_mut() else { return };
            let mut r: RECT = unsafe { zeroed() };
            unsafe { GetClientRect(s.pane.hwnd, &mut r) };
            let size = (r.right as u32, r.bottom as u32);
            s.pane.hidden = unsafe { IsIconic(s.pane.hwnd) } != 0 || size.0 == 0 || size.1 == 0;
            if !s.pane.hidden && size != s.size {
                s.pane.dirty = true;
                self.stage.fit(0, size);
            }
            return;
        }
        let windows = windows_on_screen();
        for s in self.stage.screens.iter_mut() {
            let r = monitor_info(s.pane.monitor).monitorInfo.rcWork;
            s.pane.hidden = covered([r.left, r.top, r.right, r.bottom], &windows);
        }
    }

    fn visible(&self) -> bool {
        !LOCKED.load(Relaxed) && !DISPLAY_OFF.load(Relaxed) && self.stage.screens.iter().any(|s| !s.pane.hidden)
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

/// Give freed memory back to the OS: Windows does it by itself.
pub fn trim_memory() {}

/// The wallpaper (or `--window`): runs until quit.
pub fn run(cfg: Config) {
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
    let mut app = App { wgl, stage: Stage::new(cfg.clone()), on_desktop: false, no_icons: false };
    if cfg.window {
        app.open_window();
    } else {
        app.build();
        app.stage.write_info();
    }
    let sh = app.stage.sh.clone();
    let tray = (!cfg.window).then(|| tray::spawn(sh.clone(), ctl));
    let timer = frame_timer();

    let start = Instant::now();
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
            let lost = app.stage.screens.iter().any(|s| unsafe { IsWindow(s.pane.hwnd) } == 0);
            if !cfg.window && (lost || (app.no_icons && icons().is_some())) {
                log::error(if lost { "lost the desktop (Explorer restarted?), making the windows again" } else { "the desktop icons appeared" });
                app.build();
            }
            app.check();
            checked = Some(Instant::now());
        }
        sh.paused.store(PAUSED.load(Relaxed), Relaxed);
        if app.stage.pause_changed() {
            log::write(if app.stage.paused { "paused" } else { "resumed" });
            if let Some(t) = &tray {
                t.update();
            }
        }
        if NEW_FPS.swap(false, Relaxed) {
            app.stage.reload_fps();
        }
        if REPAINT.swap(false, Relaxed) {
            app.stage.screens.iter_mut().for_each(|s| s.pane.dirty = true);
        }
        let paused = app.stage.paused;
        let visible = app.visible();
        if paused {
            if visible && app.stage.screens.iter().any(|s| s.pane.dirty && !s.pane.hidden) {
                app.stage.render(&app.wgl, None);
            }
        } else if visible && Instant::now() >= app.stage.next {
            app.stage.tick(&app.wgl);
        }
        if handoff && !app.stage.screens.is_empty() && app.stage.on_screen() {
            handoff = false;
            retire_others();
            write_state(paused); // only now: if this one died early, the old one's state stays true
        }
        // no monitor to draw on: leave the desktop to the one that works
        if handoff && start.elapsed() > PUBLISH && another(ctl) {
            log::write("stopped: no screen to draw on, leaving it to the other DynB");
            break;
        }
        if !paused {
            app.stage.publish(|p| p.name.clone());
        }
        // paused or nothing to see: no frame timer. Paused sleeps until a message, unless
        // a covered screen still waits for its picture.
        let timeout = if !paused && app.visible() {
            Some(app.stage.next.saturating_duration_since(Instant::now()))
        } else if !paused || handoff || app.stage.screens.iter().any(|s| s.pane.dirty) {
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
