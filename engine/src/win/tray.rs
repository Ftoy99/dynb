//! Tray icon (Shell_NotifyIconW) on its own thread, with its own hidden window, so an
//! open menu does not stop the animation. Talks to the wallpaper through its `dynb_ctl` window.

use std::{
    cell::RefCell,
    mem::zeroed,
    process::Command,
    ptr::{null, null_mut},
    sync::{Arc, atomic::Ordering::Relaxed, mpsc},
    thread::JoinHandle,
    time::Instant,
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    Graphics::Gdi::{CreateBitmap, DeleteObject},
    UI::{Shell::*, WindowsAndMessaging::*},
};

use super::{CTL_PAUSE, TASKBAR_CREATED, create_window, memory, message_box, proc_us, register_class, wide};
use crate::{
    log,
    shared::*,
    icon::pixmap,
    tray::{self, REFRESH, Shared},
};

const RELEASES: &str = "https://github.com/Ftoy99/dynb/releases/latest";
/// mouse events on the icon
const WM_ICON: u32 = WM_APP;
/// the render loop changed the pause state
const WM_REFRESH: u32 = WM_APP + 2;
const TIMER: usize = 1;

struct State {
    sh: Arc<Shared>,
    ctl: HWND,
    /// CPU sample for the tooltip: (process CPU us, when)
    cpu_prev: (f64, Instant),
    cpu_pct: f32,
    stats: String,
    update: Update,
    /// running, paused
    icons: [HICON; 2],
}

thread_local!(static STATE: RefCell<Option<State>> = const { RefCell::new(None) });

fn icon(paused: bool) -> HICON {
    let n = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    // A,R,G,B -> the B,G,R,A of a 32-bit icon bitmap
    let mut data = pixmap(n, paused);
    data.chunks_exact_mut(4).for_each(|p| p.reverse());
    let mask = vec![0u8; (n * n) as usize];
    unsafe {
        let color = CreateBitmap(n, n, 1, 32, data.as_ptr().cast());
        let mono = CreateBitmap(n, n, 1, 1, mask.as_ptr().cast());
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mono, hbmColor: color };
        let icon = CreateIconIndirect(&info);
        DeleteObject(color);
        DeleteObject(mono);
        icon
    }
}

/// copy `s` into a fixed, nul-terminated UTF-16 field, cut to fit
fn put(dst: &mut [u16], s: &str) {
    let n = dst.len() - 1;
    dst.fill(0);
    dst[..n].iter_mut().zip(s.encode_utf16()).for_each(|(d, c)| *d = c);
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut d: NOTIFYICONDATAW = unsafe { zeroed() };
    d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = hwnd;
    d.uID = 1;
    d
}

/// icon and tooltip as they should be now
fn notify(hwnd: HWND, s: &State) -> NOTIFYICONDATAW {
    let paused = s.sh.paused.load(Relaxed);
    let mut d = data(hwnd);
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = WM_ICON;
    d.hIcon = s.icons[paused as usize];
    let title = if paused { "DynB (paused)" } else { "DynB" };
    put(&mut d.szTip, &format!("{title}\n{}\nclick: pause/resume, right-click: menu", s.stats));
    d
}

/// Re-read stats and update state; tick every `REFRESH` while drawing, never while paused.
fn refresh(hwnd: HWND) {
    let d = STATE.with_borrow_mut(|s| {
        let s = s.as_mut()?;
        let now = Instant::now();
        let secs = now.duration_since(s.cpu_prev.1).as_secs_f64();
        // a menu opened right after a refresh keeps the last figure (too short a window)
        if secs >= 1.0 {
            let t = proc_us();
            s.cpu_pct = ((t - s.cpu_prev.0) / 1e6 / secs * 100.0) as f32;
            s.cpu_prev = (t, now);
        }
        s.stats = tray::stats(&s.sh, s.cpu_pct, memory()[0] / 1024);
        s.update = read_update();
        unsafe {
            if s.sh.paused.load(Relaxed) {
                KillTimer(hwnd, TIMER);
            } else {
                SetTimer(hwnd, TIMER, REFRESH.as_millis() as u32, None);
            }
        }
        Some(notify(hwnd, s))
    });
    // outside the borrow: the call can deliver messages to us while it waits for Explorer
    if let Some(d) = d {
        unsafe {
            // not there yet, or lost: add it
            if Shell_NotifyIconW(NIM_MODIFY, &d) == 0 && Shell_NotifyIconW(NIM_ADD, &d) == 0 {
                log::error("tray unavailable: Windows did not take the icon");
            }
        }
    }
}

/// Open the DynB window: backgrounds, settings, performance (separate process, own RAM).
fn launch_store() {
    let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("dynb-store.exe")));
    if exe.and_then(|p| Command::new(p).spawn().ok()).is_none() {
        log::error("dynb-store.exe could not be started");
        message_box("dynb-store.exe could not be started. It belongs next to dynb.exe.");
    }
}

/// Only the essentials: every option is in the DynB window.
fn menu(hwnd: HWND) {
    refresh(hwnd);
    // no borrow is held while the menu is open: it runs its own message loop
    let Some((ctl, paused, update)) = STATE.with_borrow(|s| {
        s.as_ref().map(|s| (s.ctl, s.sh.paused.load(Relaxed), (s.update.ahead > 0).then(|| s.update.latest.clone())))
    }) else {
        return;
    };
    unsafe {
        let m = CreatePopupMenu();
        let item = |id: usize, label: &str| AppendMenuW(m, MF_STRING, id, wide(label).as_ptr());
        item(1, "Open DynB…");
        item(2, if paused { "Resume" } else { "Pause" });
        if let Some(tag) = update {
            item(3, &format!("Update available ({tag})"));
        }
        item(4, "Quit");
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        // else the menu does not close on a click elsewhere
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, hwnd, null());
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(m);
        match id {
            1 => launch_store(),
            2 => {
                PostMessageW(ctl, CTL_PAUSE, 2, 0);
            }
            3 => {
                ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(RELEASES).as_ptr(), null(), null(), SW_SHOWNORMAL);
            }
            4 => {
                PostMessageW(ctl, WM_CLOSE, 0, 0);
            }
            _ => {}
        }
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ICON => match lp as u32 {
            WM_LBUTTONUP => {
                if let Some(ctl) = STATE.with_borrow(|s| s.as_ref().map(|s| s.ctl)) {
                    unsafe { PostMessageW(ctl, CTL_PAUSE, 2, 0) };
                }
            }
            WM_RBUTTONUP => menu(hwnd),
            // hovering: fresh stats, also while paused
            WM_MOUSEMOVE if STATE.with_borrow(|s| s.as_ref().is_some_and(|s| s.cpu_prev.1.elapsed() >= REFRESH)) => refresh(hwnd),
            _ => {}
        },
        WM_REFRESH | WM_TIMER => refresh(hwnd),
        WM_CLOSE => unsafe {
            DestroyWindow(hwnd);
        },
        WM_DESTROY => unsafe {
            Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
            PostQuitMessage(0);
        },
        // Explorer restarted: the icon is gone
        _ if msg == TASKBAR_CREATED.load(Relaxed) => refresh(hwnd),
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    0
}

pub struct Tray {
    hwnd: usize,
    thread: JoinHandle<()>,
}
impl Tray {
    /// pause changed: icon and stats now
    pub fn update(&self) {
        unsafe { PostMessageW(self.hwnd as HWND, WM_REFRESH, 0, 0) };
    }
    pub fn close(self) {
        unsafe { PostMessageW(self.hwnd as HWND, WM_CLOSE, 0, 0) };
        let _ = self.thread.join();
    }
}

pub fn spawn(sh: Arc<Shared>, ctl: HWND) -> Tray {
    let ctl = ctl as usize;
    let (tx, rx) = mpsc::channel();
    let thread = std::thread::spawn(move || {
        register_class("dynb_tray", Some(proc));
        // top-level (not message-only), or TaskbarCreated would not arrive
        let hwnd = create_window("dynb_tray", WS_EX_TOOLWINDOW, WS_POPUP, [0, 0, 0, 0]);
        STATE.set(Some(State {
            sh,
            ctl: ctl as HWND,
            cpu_prev: (proc_us(), Instant::now()),
            cpu_pct: 0.0,
            stats: "DynB: starting...".into(),
            update: read_update(),
            icons: [icon(false), icon(true)],
        }));
        refresh(hwnd);
        let _ = tx.send(hwnd as usize);
        unsafe {
            let mut m: MSG = zeroed();
            while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&m);
            }
        }
    });
    Tray { hwnd: rx.recv().unwrap_or(0), thread }
}
