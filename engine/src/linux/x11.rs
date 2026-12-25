//! X11 + EGL, for desktops without `wlr-layer-shell`: XFCE, Cinnamon and other X11
//! desktops, and GNOME on Wayland through XWayland. One `_NET_WM_WINDOW_TYPE_DESKTOP`
//! window per RandR monitor, which the window manager keeps under all other windows.

use std::ffi::{c_int, c_long, c_ulong, c_void, CStr, CString};

use khronos_egl as egl;
use x11_dl::{xfixes, xlib, xrandr};

use super::{App, Pane, Surf};
use crate::log;

/// A wallpaper window and the monitor it is on.
pub struct Win {
    pub id: xlib::Window,
    /// RandR monitor name
    pub name: String,
    x: i32,
    y: i32,
}

pub struct X {
    xl: xlib::Xlib,
    rr: xrandr::Xrandr,
    dpy: *mut xlib::Display,
    root: xlib::Window,
    /// event number of RandR's "screen changed"
    rr_event: c_int,
}

/// The X server went away. Xlib ends the process when this returns.
unsafe extern "C" fn lost(_: *mut xlib::Display) -> c_int {
    log::write("stopped: lost the connection to the desktop (logged out, or the X server ended)");
    0
}

/// Windows can vanish between being listed and being asked about: not an error.
unsafe extern "C" fn ignore_error(_: *mut xlib::Display, _: *mut xlib::XErrorEvent) -> c_int {
    0
}

impl X {
    /// None when there is no X server (or no libX11 / libXrandr).
    pub fn open() -> Option<X> {
        let xl = xlib::Xlib::open().ok()?;
        let rr = xrandr::Xrandr::open().ok()?;
        unsafe {
            let dpy = (xl.XOpenDisplay)(std::ptr::null());
            if dpy.is_null() {
                return None;
            }
            (xl.XSetErrorHandler)(Some(ignore_error));
            (xl.XSetIOErrorHandler)(Some(lost));
            let root = (xl.XDefaultRootWindow)(dpy);
            let (mut rr_event, mut rr_error) = (0, 0);
            (rr.XRRQueryExtension)(dpy, &mut rr_event, &mut rr_error);
            (rr.XRRSelectInput)(dpy, root, xrandr::RRScreenChangeNotifyMask);
            (xl.XSelectInput)(dpy, root, xlib::PropertyChangeMask | xlib::StructureNotifyMask);
            Some(X { xl, rr, dpy, root, rr_event })
        }
    }

    pub fn is_xwayland(&self) -> bool {
        let (mut op, mut event, mut error) = (0, 0, 0);
        unsafe { (self.xl.XQueryExtension)(self.dpy, c"XWAYLAND".as_ptr(), &mut op, &mut event, &mut error) != 0 }
    }

    pub fn native_display(&self) -> egl::NativeDisplayType {
        self.dpy as egl::NativeDisplayType
    }

    pub fn fd(&self) -> c_int {
        unsafe { (self.xl.XConnectionNumber)(self.dpy) }
    }

    fn atom(&self, name: &str) -> xlib::Atom {
        let name = CString::new(name).unwrap_or_default();
        unsafe { (self.xl.XInternAtom)(self.dpy, name.as_ptr(), xlib::False) }
    }

    /// A list of 32-bit values (atoms, window ids, numbers) of window `w`.
    fn property(&self, w: xlib::Window, name: &str) -> Vec<c_ulong> {
        let (mut kind, mut format, mut n, mut left) = (0, 0, 0, 0);
        let mut data = std::ptr::null_mut();
        unsafe {
            let r = (self.xl.XGetWindowProperty)(self.dpy, w, self.atom(name), 0, 4096, xlib::False, 0, &mut kind, &mut format, &mut n, &mut left, &mut data);
            if r != 0 || data.is_null() {
                return vec![];
            }
            // Xlib hands out format 32 as C longs
            let v = if format == 32 { std::slice::from_raw_parts(data as *const c_ulong, n as usize).to_vec() } else { vec![] };
            (self.xl.XFree)(data as *mut c_void);
            v
        }
    }

    fn set_atoms(&self, w: xlib::Window, name: &str, values: &[c_long]) {
        // CARDINAL for the desktop number, ATOM for the rest
        let kind = if name == "_NET_WM_DESKTOP" { xlib::XA_CARDINAL } else { xlib::XA_ATOM };
        unsafe { (self.xl.XChangeProperty)(self.dpy, w, self.atom(name), kind, 32, xlib::PropModeReplace, values.as_ptr() as *const u8, values.len() as c_int) };
    }

    /// Active monitors as (name, x, y, width, height).
    fn monitors(&self) -> Vec<(String, i32, i32, u32, u32)> {
        let mut n = 0;
        unsafe {
            let list = (self.rr.XRRGetMonitors)(self.dpy, self.root, xlib::True, &mut n);
            if list.is_null() {
                return vec![];
            }
            let v = std::slice::from_raw_parts(list, n.max(0) as usize)
                .iter()
                .map(|m| {
                    let p = (self.xl.XGetAtomName)(self.dpy, m.name);
                    let name = if p.is_null() { "?".into() } else { CStr::from_ptr(p).to_string_lossy().into_owned() };
                    if !p.is_null() {
                        (self.xl.XFree)(p as *mut c_void);
                    }
                    (name, m.x, m.y, m.width.max(1) as u32, m.height.max(1) as u32)
                })
                .collect();
            (self.rr.XRRFreeMonitors)(list);
            v
        }
    }

    /// Is `w` one of DynB's own windows? Nothing else is ever changed: other programs'
    /// windows are only listened to (an event selection is private to this connection).
    fn ours(app: &App, w: xlib::Window) -> bool {
        app.stage.screens.iter().any(|s| matches!(&s.pane.layer, Surf::X11(win) if win.id == w))
    }

    /// Never take input: with an empty input shape clicks reach what is underneath.
    fn click_through(&self, w: xlib::Window) {
        let Ok(fx) = xfixes::Xlib::open() else { return };
        unsafe {
            let (mut major, mut minor) = (5, 0);
            (fx.XFixesQueryVersion)(self.dpy, &mut major, &mut minor);
            let none = (fx.XFixesCreateRegion)(self.dpy, std::ptr::null_mut(), 0);
            (fx.XFixesSetWindowShapeRegion)(self.dpy, w, 2 /* ShapeInput */, 0, 0, none);
            (fx.XFixesDestroyRegion)(self.dpy, none);
        }
    }

    /// A mapped window: the wallpaper of one monitor (`desktop`), or `--window`.
    fn create_window(&self, visual: c_int, title: &str, desktop: bool, (x, y, w, h): (i32, i32, u32, u32)) -> xlib::Window {
        let xl = &self.xl;
        let d = self.dpy;
        unsafe {
            let mut want: xlib::XVisualInfo = std::mem::zeroed();
            want.visualid = visual as xlib::VisualID;
            let mut n = 0;
            let vi = (xl.XGetVisualInfo)(d, xlib::VisualIDMask, &mut want, &mut n);
            assert!(!vi.is_null(), "no X visual for the EGL config");
            let mut at: xlib::XSetWindowAttributes = std::mem::zeroed();
            at.colormap = (xl.XCreateColormap)(d, self.root, (*vi).visual, xlib::AllocNone);
            at.event_mask = xlib::StructureNotifyMask | xlib::ExposureMask;
            let mask = xlib::CWColormap | xlib::CWBorderPixel | xlib::CWEventMask;
            let win = (xl.XCreateWindow)(d, self.root, x, y, w, h, 0, (*vi).depth, xlib::InputOutput as u32, (*vi).visual, mask, &mut at);
            (xl.XFree)(vi as *mut c_void);

            let title = CString::new(title).unwrap_or_default();
            (xl.XStoreName)(d, win, title.as_ptr());
            let mut class = xlib::XClassHint { res_name: c"dynb".as_ptr() as *mut _, res_class: c"dynb".as_ptr() as *mut _ };
            (xl.XSetClassHint)(d, win, &mut class);
            if desktop {
                let a = |n| self.atom(n) as c_long;
                self.set_atoms(win, "_NET_WM_WINDOW_TYPE", &[a("_NET_WM_WINDOW_TYPE_DESKTOP")]);
                self.set_atoms(win, "_NET_WM_STATE", &[a("_NET_WM_STATE_BELOW"), a("_NET_WM_STATE_STICKY"), a("_NET_WM_STATE_SKIP_TASKBAR"), a("_NET_WM_STATE_SKIP_PAGER")]);
                self.set_atoms(win, "_NET_WM_DESKTOP", &[0xFFFF_FFFF]); // every workspace
                let mut hints: xlib::XSizeHints = std::mem::zeroed();
                hints.flags = xlib::USPosition | xlib::USSize;
                (xl.XSetWMNormalHints)(d, win, &mut hints);
                self.click_through(win);
            } else {
                let mut close = self.atom("WM_DELETE_WINDOW");
                (xl.XSetWMProtocols)(d, win, &mut close, 1);
            }
            (xl.XMapWindow)(d, win);
            if desktop {
                (xl.XMoveResizeWindow)(d, win, x, y, w, h);
            }
            win
        }
    }

    /// Make one screen per monitor: new ones appear, gone ones go, moved ones follow.
    pub fn sync_monitors(&self, app: &mut App) {
        if app.stage.cfg.window {
            return;
        }
        let monitors = self.monitors();
        for i in (0..app.stage.screens.len()).rev() {
            let Surf::X11(w) = &app.stage.screens[i].pane.layer else { continue };
            let id = w.id;
            if !monitors.iter().any(|m| m.0 == w.name) {
                app.drop_screen(i);
                unsafe { (self.xl.XDestroyWindow)(self.dpy, id) };
            }
        }
        for (name, x, y, w, h) in monitors {
            let found = app.stage.screens.iter().position(|s| matches!(&s.pane.layer, Surf::X11(win) if win.name == name));
            let i = found.unwrap_or_else(|| {
                let id = self.create_window(app.gl.visual(), "DynB", true, (x, y, w, h));
                app.stage.screens.push(Pane::screen(None, Surf::X11(Win { id, name, x, y })));
                app.stage.screens.len() - 1
            });
            let s = &mut app.stage.screens[i].pane;
            let Surf::X11(win) = &mut s.layer else { continue };
            if (win.x, win.y, s.w, s.h) != (x, y, w, h) && found.is_some() {
                unsafe { (self.xl.XMoveResizeWindow)(self.dpy, win.id, x, y, w, h) };
            }
            (win.x, win.y, s.w, s.h, s.configured) = (x, y, w, h, true);
            app.ensure_gl(i);
        }
        self.check_covered(app);
    }

    /// `--window`: one normal window.
    pub fn add_window(&self, app: &mut App) {
        let title = format!("DynB {}", app.stage.cfg.preset);
        let id = self.create_window(app.gl.visual(), &title, false, (0, 0, 960, 540));
        app.stage.screens.push(Pane::screen(None, Surf::X11(Win { id, name: "window".into(), x: 0, y: 0 })));
        let p = &mut app.stage.screens[0].pane;
        (p.w, p.h, p.configured) = (960, 540, true);
        app.ensure_gl(0);
    }

    /// X has no frame callbacks: stop drawing a monitor that has a fullscreen or maximized
    /// window on the current workspace. (Under XWayland only X11 programs are listed.)
    fn check_covered(&self, app: &mut App) {
        if app.stage.cfg.window {
            return;
        }
        let current = self.property(self.root, "_NET_CURRENT_DESKTOP").first().copied();
        let [hidden, full, max_v, max_h] = ["HIDDEN", "FULLSCREEN", "MAXIMIZED_VERT", "MAXIMIZED_HORZ"].map(|n| self.atom(&format!("_NET_WM_STATE_{n}")));
        let mut covering = vec![];
        for w in self.property(self.root, "_NET_CLIENT_LIST") {
            if Self::ours(app, w) {
                continue; // keeps the events chosen when it was made
            }
            // told when it is maximized, moved or changes workspace
            unsafe { (self.xl.XSelectInput)(self.dpy, w, xlib::PropertyChangeMask | xlib::StructureNotifyMask) };
            let state = self.property(w, "_NET_WM_STATE");
            let big = state.contains(&full) || (state.contains(&max_v) && state.contains(&max_h));
            let desktop = self.property(w, "_NET_WM_DESKTOP").first().copied();
            // some XWayland sessions give no current-desktop number: then only "hidden" tells
            let elsewhere = desktop.zip(current).is_some_and(|(d, c)| d != 0xFFFF_FFFF && d != c);
            if !big || elsewhere || state.contains(&hidden) {
                continue;
            }
            // its middle, in screen coordinates
            unsafe {
                let mut a: xlib::XWindowAttributes = std::mem::zeroed();
                let (mut x, mut y, mut child) = (0, 0, 0);
                if (self.xl.XGetWindowAttributes)(self.dpy, w, &mut a) != 0 && a.map_state == xlib::IsViewable {
                    (self.xl.XTranslateCoordinates)(self.dpy, w, self.root, a.width / 2, a.height / 2, &mut x, &mut y, &mut child);
                    covering.push((x, y));
                }
            }
        }
        for s in &mut app.stage.screens {
            let Surf::X11(m) = &s.pane.layer else { continue };
            let inside = |&(x, y): &(i32, i32)| x >= m.x && y >= m.y && x < m.x + s.pane.w as i32 && y < m.y + s.pane.h as i32;
            s.pane.frame_ok = !covering.iter().any(inside);
        }
    }

    pub fn pending(&self) -> bool {
        // also sends what is queued
        unsafe { (self.xl.XPending)(self.dpy) > 0 }
    }

    /// Handle all events that are there.
    pub fn dispatch(&self, app: &mut App) {
        let (mut monitors, mut windows) = (false, false);
        while self.pending() {
            unsafe {
                let mut e: xlib::XEvent = std::mem::zeroed();
                (self.xl.XNextEvent)(self.dpy, &mut e);
                match e.get_type() {
                    t if t == self.rr_event => {
                        (self.rr.XRRUpdateConfiguration)(&mut e);
                        monitors = true;
                    }
                    // a window moved off it (no compositor): draw one frame, paused or covered too
                    xlib::Expose if e.expose.count == 0 => {
                        let w = e.expose.window;
                        if let Some(s) = app.stage.screens.iter_mut().find(|s| matches!(&s.pane.layer, Surf::X11(win) if win.id == w)) {
                            s.pane.exposed = true;
                        }
                    }
                    xlib::PropertyNotify => {
                        let a = e.property.atom;
                        windows |= ["_NET_CLIENT_LIST", "_NET_CURRENT_DESKTOP", "_NET_WM_STATE", "_NET_WM_DESKTOP"].iter().any(|n| self.atom(n) == a);
                    }
                    // xfwm4 puts a frame around even desktop windows: it must not catch clicks either
                    xlib::ReparentNotify if !app.stage.cfg.window && e.reparent.parent != self.root && Self::ours(app, e.reparent.window) => {
                        self.click_through(e.reparent.parent)
                    }
                    // its own size, not the root's
                    xlib::ConfigureNotify if app.stage.cfg.window && Self::ours(app, e.configure.window) => {
                        let c = e.configure;
                        if let Some(s) = app.stage.screens.first_mut() {
                            (s.pane.w, s.pane.h) = (c.width.max(1) as u32, c.height.max(1) as u32);
                            app.ensure_gl(0);
                        }
                    }
                    xlib::ConfigureNotify if e.configure.window == self.root => monitors = true,
                    xlib::ConfigureNotify | xlib::UnmapNotify => windows = true,
                    xlib::ClientMessage if app.stage.cfg.window => app.exit = true,
                    _ => {}
                }
            }
        }
        if monitors {
            self.sync_monitors(app);
        } else if windows {
            self.check_covered(app);
        }
    }
}
