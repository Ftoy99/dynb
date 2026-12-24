//! Wayland + EGL: one layer-shell surface per output (without layer-shell: `x11`), the
//! pbuffer context for offscreen runs (`bench`) and the StatusNotifierItem tray.

mod bench;
mod tray;
mod x11;

pub use bench::*;

use std::{
    ffi::c_void,
    os::fd::AsRawFd,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Arc,
    },
    time::{Duration, Instant},
};

use femtovg::{renderer::OpenGl, Canvas};
use khronos_egl as egl;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_registry,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
        xdg::{
            window::{Window, WindowConfigure, WindowDecorations, WindowHandler},
            XdgShell,
        },
        WaylandSurface,
    },
};
use wayland_client::{
    globals::registry_queue_init,
    protocol::{wl_output, wl_surface},
    Connection, EventQueue, Proxy, QueueHandle,
};

use crate::{api, backgrounds, blit_screen, log, report, tray::Shared, write_state, Config};

/// SIGUSR1 = toggle pause (ctl.sh); handled in the main loop.
static SIG_TOGGLE: AtomicBool = AtomicBool::new(false);
extern "C" fn on_usr1(_: libc::c_int) {
    SIG_TOGGLE.store(true, Relaxed);
    tray::poke();
}

/// Stop the wallpaper this one replaces (ctl.sh restart, use, update), once this one is on
/// screen: no blank frame between them, and a new one that fails to start leaves the old running.
/// start time in clock ticks since boot (field 22 of /proc/PID/stat; comm may hold spaces)
fn started(pid: &str) -> Option<u64> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    s[s.rfind(')')? + 2..].split(' ').nth(19)?.parse().ok()
}

/// run by a lock screen (swaylock-plugin hands over WAYLAND_SOCKET): not the desktop wallpaper
fn nested(pid: &str) -> bool {
    let env = std::fs::read(format!("/proc/{pid}/environ")).unwrap_or_default();
    env.split(|&b| b == 0).any(|v| v.starts_with(b"WAYLAND_SOCKET="))
}

/// stop wallpapers started before this one; newer ones win, so quick restarts can't kill each other
fn retire_others() {
    // a lock screen's dynb and the desktop's live side by side: neither retires the other
    if nested("self") {
        return;
    }
    let me = (started("self"), std::process::id() as i32);
    let Ok(dir) = std::fs::read_dir("/proc") else { return };
    for e in dir.flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) else { continue };
        if (started(&pid.to_string()), pid) >= me
            || std::fs::read_to_string(e.path().join("comm")).map_or(true, |c| c.trim() != "dynb")
            || nested(&pid.to_string())
        {
            continue;
        }
        // offscreen runs and windows are not wallpapers
        let cmd = std::fs::read(e.path().join("cmdline")).unwrap_or_default();
        if !cmd.split(|&b| b == 0).any(|a| matches!(a, b"--bench" | b"--shot" | b"--window")) {
            log::write(&format!("replacing the older wallpaper (process {pid})"));
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
    }
}

type Egl = egl::Instance<egl::Static>;

struct Gl {
    egl: Rc<Egl>,
    display: egl::Display,
    config: egl::Config,
    context: egl::Context,
}

impl Gl {
    /// X visual that windows need for `config`
    fn visual(&self) -> i32 {
        self.egl.get_config_attrib(self.display, self.config, egl::NATIVE_VISUAL_ID).expect("EGL visual")
    }
}

/// What a scene is shown on: an output's background layer, a plain window (`--window`),
/// or an X11 window (either of the two).
enum Surf {
    Layer(LayerSurface),
    Window(Window),
    X11(x11::Win),
}
impl Surf {
    fn wl_surface(&self) -> Option<&wl_surface::WlSurface> {
        match self {
            Surf::Layer(l) => Some(l.wl_surface()),
            Surf::Window(w) => Some(w.wl_surface()),
            Surf::X11(_) => None,
        }
    }
}

struct Screen {
    /// None for a window
    output: Option<wl_output::WlOutput>,
    layer: Surf,
    w: u32,
    h: u32,
    scale: i32,
    configured: bool,
    /// compositor asked for a frame (surface visible) since last draw; X11: not covered
    frame_ok: bool,
    /// X11: part of the window was uncovered and has nothing in it
    exposed: bool,
    wl_egl: Option<wayland_egl::WlEglSurface>,
    egl_surface: Option<egl::Surface>,
    /// buffer size in pixels (w, h times scale)
    size: (u32, u32),
    /// its scene in `App::worlds`
    world: Option<usize>,
    frames: u32,
}

impl Screen {
    fn new(output: Option<wl_output::WlOutput>, layer: Surf) -> Self {
        Screen {
            output, layer, w: 0, h: 0, scale: 1, configured: false, frame_ok: true, exposed: false,
            wl_egl: None, egl_surface: None, size: (0, 0), world: None, frames: 0,
        }
    }

    /// ask for the next frame callback and show the drawn buffer (`es` must be current)
    fn present(&mut self, gl: &Gl, es: egl::Surface, qh: Option<&QueueHandle<App>>) {
        if let (Some(surf), Some(qh)) = (self.layer.wl_surface(), qh) {
            self.frame_ok = false;
            surf.frame(qh, smithay_client_toolkit::compositor::FrameCallbackData(surf.clone()));
        }
        let _ = gl.egl.swap_buffers(gl.display, es);
        self.frames += 1;
    }
}

/// The Wayland globals; None on X11, where none of the handlers below ever runs.
struct Wl {
    registry_state: RegistryState,
    output_state: OutputState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    qh: QueueHandle<App>,
}

struct App {
    wl: Option<Wl>,
    gl: Gl,
    screens: Vec<Screen>,
    /// one femtovg canvas (renderer, shaders, images) shared by all outputs
    canvas: Option<Canvas<OpenGl>>,
    /// raw GL for backgrounds with their own shaders
    glc: Option<glow::Context>,
    /// One scene per monitor, each with its own random numbers (`set_screen`). Kept when the
    /// monitor goes: the next one to appear takes it over, images and all.
    /// `--same`: one scene per size, drawn once and copied to the other monitors.
    worlds: Vec<api::World>,
    cfg: Config,
    exit: bool,
    u: report::Usage,
    /// GL_RENDERER / GL_VERSION, read once from the first context (bench info)
    gpu: Option<(String, String)>,
}

/// `alpha`: 8 on Wayland; 0 on X11, where alpha would pick a see-through window.
fn init_gl(native: egl::NativeDisplayType, alpha: i32) -> Gl {
    let egl = Rc::new(egl::Instance::new(egl::Static));
    let display = unsafe { egl.get_display(native) }.expect("eglGetDisplay");
    egl.initialize(display).expect("eglInitialize");
    egl.bind_api(egl::OPENGL_ES_API).expect("bind GLES");
    let attrs = [
        egl::RED_SIZE, 8, egl::GREEN_SIZE, 8, egl::BLUE_SIZE, 8, egl::ALPHA_SIZE, alpha,
        egl::STENCIL_SIZE, 8, egl::SURFACE_TYPE, egl::WINDOW_BIT,
        egl::RENDERABLE_TYPE, egl::OPENGL_ES3_BIT, egl::NONE,
    ];
    let config = egl.choose_first_config(display, &attrs).expect("eglChooseConfig").expect("no EGL config");
    let ctx_attrs = [egl::CONTEXT_MAJOR_VERSION, 3, egl::NONE];
    let context = egl.create_context(display, config, None, &ctx_attrs).expect("eglCreateContext");
    Gl { egl, display, config, context }
}

impl App {
    fn new(cfg: Config, gl: Gl, wl: Option<Wl>) -> Self {
        App { wl, gl, screens: vec![], canvas: None, glc: None, worlds: vec![], cfg, exit: false, u: report::Usage::default(), gpu: None }
    }

    /// only reachable from Wayland events
    fn wl(&mut self) -> &mut Wl {
        self.wl.as_mut().expect("wayland")
    }

    fn add_output(&mut self, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        if self.cfg.window || self.screens.iter().any(|s| s.output.as_ref() == Some(&output)) {
            return;
        }
        let wl = self.wl.as_ref().expect("wayland");
        let surface = wl.compositor.create_surface(qh);
        // never take input: empty input region
        if let Ok(region) = smithay_client_toolkit::compositor::Region::new(&wl.compositor) {
            surface.set_input_region(Some(region.wl_region()));
        }
        let layer = wl.layer_shell.create_layer_surface(qh, surface, Layer::Background, Some("dynb"), Some(&output));
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_size(0, 0);
        layer.commit();
        self.screens.push(Screen::new(Some(output), Surf::Layer(layer)));
    }

    fn add_window(&mut self, qh: &QueueHandle<Self>, shell: &XdgShell) {
        let surface = self.wl().compositor.create_surface(qh);
        let win = shell.create_window(surface, WindowDecorations::None, qh);
        win.set_title(format!("DynB {}", self.cfg.preset));
        win.set_app_id(format!("dynb-{}", self.cfg.preset));
        win.commit();
        self.screens.push(Screen::new(None, Surf::Window(win)));
    }

    fn screen_name(&self, s: &Screen) -> String {
        match (&s.layer, &s.output) {
            (Surf::X11(w), _) => w.name.clone(),
            (_, Some(o)) => self.wl.as_ref().and_then(|w| w.output_state.info(o)).and_then(|i| i.name).unwrap_or_else(|| "?".into()),
            (_, None) => "window".into(),
        }
    }

    fn drop_screen(&mut self, i: usize) {
        let s = self.screens.remove(i);
        log::repeated(&format!("screen {} removed", self.screen_name(&s)));
        if let Some(es) = s.egl_surface {
            let _ = self.gl.egl.make_current(self.gl.display, None, None, Some(self.gl.context));
            let _ = self.gl.egl.destroy_surface(self.gl.display, es);
        }
    }

    fn ensure_gl(&mut self, i: usize) {
        let gl = &self.gl;
        let s = &mut self.screens[i];
        let (bw, bh) = ((s.w as i32) * s.scale, (s.h as i32) * s.scale);
        if bw <= 0 || bh <= 0 {
            return;
        }
        if s.egl_surface.is_none() {
            let native = match &s.layer {
                Surf::X11(w) => w.id as egl::NativeWindowType,
                wayland => {
                    let surf = wayland.wl_surface().expect("wayland");
                    s.wl_egl.insert(wayland_egl::WlEglSurface::new(surf.id(), bw, bh).expect("wl_egl_window")).ptr() as egl::NativeWindowType
                }
            };
            let es = unsafe { gl.egl.create_window_surface(gl.display, gl.config, native, None) }.expect("eglCreateWindowSurface");
            s.egl_surface = Some(es);
        } else if let Some(we) = &s.wl_egl {
            we.resize(bw, bh, 0, 0); // an X11 window's surface follows by itself
        }
        gl.egl.make_current(gl.display, s.egl_surface, s.egl_surface, Some(gl.context)).expect("make_current");
        let _ = gl.egl.swap_interval(gl.display, 0);
        if self.canvas.is_none() {
            let load = |name: &str| gl.egl.get_proc_address(name).map_or(std::ptr::null(), |p| p as *const c_void);
            let renderer = unsafe { OpenGl::new_from_function(load) }.expect("femtovg renderer");
            self.canvas = Some(Canvas::new(renderer).expect("canvas"));
            self.glc = Some(unsafe { glow::Context::from_loader_function(load) });
            if self.gpu.is_none() {
                let g = report::gl_strings(self.glc.as_ref().unwrap());
                eprintln!("GPU {} | {}", g.0, g.1);
                log::write(&format!("GPU {}, driver {}", g.0, g.1));
                self.gpu = Some(g);
                if !self.cfg.window {
                    report::write_info(&self.cfg, self.gpu.as_ref());
                }
            }
        }
        let (old, new) = (s.size, (bw as u32, bh as u32));
        s.size = new;
        if old == new {
            return;
        }
        if self.cfg.same {
            s.world = None; // others may still show it at the old size
        }
        let what = if old == (0, 0) { "added" } else { "resized" };
        let shown = &self.screens[i];
        log::repeated(&format!("screen {} {what}: {}x{} pixels, scale {}", self.screen_name(shown), new.0, new.1, shown.scale));
        let twin = self.screens.iter().find(|s| self.cfg.same && s.size == new && s.world.is_some());
        if let Some(k) = twin.map(|s| s.world) {
            self.screens[i].world = k;
            return;
        }
        let k = self.screens[i].world.unwrap_or_else(|| (0..).find(|k| self.screens.iter().all(|s| s.world != Some(*k))).unwrap());
        self.screens[i].world = Some(k);
        match self.worlds.get_mut(k) {
            Some(w) => w.resize(bw as f32, bh as f32),
            None => {
                api::util::set_screen(if self.cfg.same { 0 } else { k as u32 });
                self.worlds.push(backgrounds::make_world(&self.cfg.preset, &self.cfg, bw as f32, bh as f32));
            }
        }
    }

    /// Any output that can take a frame now (configured, visible: its frame callback came).
    fn any_ready(&self) -> bool {
        self.screens.iter().any(|s| s.configured && (s.frame_ok || s.exposed) && s.egl_surface.is_some())
    }

    /// `dt` None: paused, redraw only the exposed screens, without moving anything.
    fn render(&mut self, dt: Option<f32>) {
        let gl = &self.gl;
        let qh = self.wl.as_ref().map(|w| &w.qh);
        let (Some(canvas), Some(glc)) = (self.canvas.as_mut(), self.glc.as_ref()) else { return };
        let mut drew = false;
        for (k, world) in self.worlds.iter_mut().enumerate() {
            let mut shown = self.screens.iter_mut().filter(|s| s.world == Some(k)).peekable();
            if shown.peek().is_none() {
                continue; // its monitor is gone
            }
            // still step when hidden, so a re-shown screen is current
            if let Some(dt) = dt {
                let t = Instant::now();
                world.step(dt);
                self.u.step += t.elapsed().as_secs_f64();
            }
            // drawn on the first monitor, which is shown last: the others copy its back buffer
            let mut first: Option<(&mut Screen, egl::Surface)> = None;
            for s in shown.filter(|s| s.configured && (s.exposed || (dt.is_some() && s.frame_ok))) {
                s.exposed = false;
                let Some(es) = s.egl_surface else { continue };
                let t = Instant::now();
                let read = first.as_ref().map_or(es, |f| f.1);
                if let Err(e) = gl.egl.make_current(gl.display, Some(es), Some(read), Some(gl.context)) {
                    log::error(&format!("cannot draw on a screen: {e}"));
                    continue;
                }
                if first.is_some() {
                    unsafe { blit_screen(glc, s.size) };
                    s.present(gl, es, qh);
                    self.u.swap += t.elapsed().as_secs_f64();
                    continue;
                }
                canvas.set_size(s.size.0, s.size.1, 1.0);
                world.draw(canvas, glc);
                let t = Instant::now();
                canvas.flush();
                self.u.flush += t.elapsed().as_secs_f64();
                first = Some((s, es));
            }
            if let Some((s, es)) = first {
                let t = Instant::now();
                let _ = gl.egl.make_current(gl.display, Some(es), Some(es), Some(gl.context));
                s.present(gl, es, qh);
                self.u.swap += t.elapsed().as_secs_f64();
                drew = true;
            }
        }
        if drew {
            self.u.ticks += 1;
        }
    }
}

impl App {
    fn write_usage(&mut self, fps: &[f32]) {
        // output names in the same order as the fps values
        let names: Vec<String> = self
            .screens
            .iter()
            .map(|s| self.screen_name(s))
            .collect();
        report::write_usage(&mut self.worlds, &mut self.u, fps, &names);
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, f: i32) {
        if let Some(i) = self.screens.iter().position(|s| s.layer.wl_surface() == Some(surface)) {
            self.screens[i].scale = f.max(1);
            surface.set_buffer_scale(f.max(1));
            if self.screens[i].configured {
                self.ensure_gl(i);
            }
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, _: u32) {
        if let Some(s) = self.screens.iter_mut().find(|s| s.layer.wl_surface() == Some(surface)) {
            s.frame_ok = true;
        }
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.wl().output_state
    }
    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.add_output(qh, output);
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        if let Some(i) = self.screens.iter().position(|s| s.output.as_ref() == Some(&output)) {
            self.drop_screen(i);
        }
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        if let Some(i) = self.screens.iter().position(|s| matches!(&s.layer, Surf::Layer(l) if l == layer)) {
            self.drop_screen(i); // the last one gone: wait for a monitor to come back
        }
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface, cfg: LayerSurfaceConfigure, _: u32) {
        let Some(i) = self.screens.iter().position(|s| matches!(&s.layer, Surf::Layer(l) if l == layer)) else { return };
        let s = &mut self.screens[i];
        s.w = cfg.new_size.0.max(1);
        s.h = cfg.new_size.1.max(1);
        s.configured = true;
        s.frame_ok = true;
        self.ensure_gl(i);
    }
}

impl WindowHandler for App {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) {
        self.exit = true;
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window, cfg: WindowConfigure, _: u32) {
        let Some(s) = self.screens.first_mut() else { return };
        s.w = cfg.new_size.0.map_or(960, |v| v.get());
        s.h = cfg.new_size.1.map_or(540, |v| v.get());
        s.configured = true;
        s.frame_ok = true;
        self.ensure_gl(0);
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.wl().registry_state
    }
    registry_handlers![OutputState];
}

delegate_registry!(App);
smithay_client_toolkit::delegate_dispatch2!(App);

/// Where windows come from and events arrive.
enum Desktop {
    Wayland(Connection, EventQueue<App>),
    X11(Box<x11::X>),
}

/// A Wayland desktop with layer-shell, with its windows made. Err(None): there is a
/// compositor, without layer-shell. Err(Some): no compositor could be reached.
fn wayland(cfg: &Config) -> Result<(Desktop, App), Option<String>> {
    let conn = Connection::connect_to_env().map_err(|e| Some(e.to_string()))?;
    let (globals, mut queue) = registry_queue_init::<App>(&conn).map_err(|e| Some(e.to_string()))?;
    let qh = queue.handle();
    let layer_shell = LayerShell::bind(&globals, &qh).map_err(|_| None)?;
    let wl = Wl {
        registry_state: RegistryState::new(&globals),
        output_state: OutputState::new(&globals, &qh),
        compositor: CompositorState::bind(&globals, &qh).expect("wl_compositor"),
        layer_shell,
        qh: qh.clone(),
    };
    let gl = init_gl(conn.backend().display_ptr() as egl::NativeDisplayType, 8);
    let mut app = App::new(cfg.clone(), gl, Some(wl));
    // outputs known at start
    queue.roundtrip(&mut app).expect("roundtrip");
    let outs: Vec<_> = app.wl().output_state.outputs().collect();
    for o in outs {
        app.add_output(&qh, o);
    }
    if cfg.window {
        let shell = XdgShell::bind(&globals, &qh).expect("xdg shell");
        app.add_window(&qh, &shell);
    }
    Ok((Desktop::Wayland(conn, queue), app))
}

/// X11 for a compositor without layer-shell (GNOME), or in a session that is not Wayland.
/// A Wayland session whose compositor cannot be reached is an error: an XWayland window
/// would not be a wallpaper there, and would still take over from the one that works.
fn x11(cfg: &Config, no_wayland: Option<String>) -> Result<(Desktop, App), String> {
    let x = x11::X::open();
    let why = match no_wayland {
        None => "no wlr-layer-shell here".to_string(),
        Some(e) => {
            let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
            // the session type may be unset (startx, ssh): the X server itself tells
            if session == "wayland" || x.as_ref().is_some_and(|x| x.is_xwayland()) {
                return Err(format!("cannot reach the Wayland compositor ({e}); is WAYLAND_DISPLAY set?"));
            }
            "no Wayland session".to_string()
        }
    };
    let x = x.ok_or_else(|| format!("{why}, no X server"))?;
    log::write(&format!("drawing through X11: {why}"));
    let mut app = App::new(cfg.clone(), init_gl(x.native_display(), 0), None);
    if cfg.window {
        x.add_window(&mut app);
    } else {
        x.sync_monitors(&mut app);
    }
    Ok((Desktop::X11(Box::new(x)), app))
}

/// The wallpaper (or `--window`): runs until quit.
pub fn run(cfg: Config, start: Instant) {
    // exiting here is before the take-over below: a wallpaper that runs stays
    let (mut desktop, mut app) = match wayland(&cfg).or_else(|e| x11(&cfg, e)) {
        Ok(found) => found,
        Err(why) => {
            log::write(&format!("stopped: no desktop to draw on: {why}"));
            eprintln!("dynb: no desktop to draw on: {why}. It needs a Wayland desktop with wlr-layer-shell (Hyprland, KDE Plasma, Sway, labwc, Wayfire, river, niri, COSMIC) or X11 / XWayland (GNOME, Cinnamon, XFCE).");
            std::process::exit(1);
        }
    };

    let sh = Arc::new(Shared {
        paused: AtomicBool::new(false),
        fps: std::sync::atomic::AtomicU32::new(cfg.fps.round() as u32),
        quit: AtomicBool::new(false),
        screen_fps: std::sync::Mutex::new(vec![]),
    });
    // wake pipe: the tray and SIGUSR1 write a byte, the loop polls the read end
    let mut wake = [-1i32; 2];
    if unsafe { libc::pipe2(wake.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) } == 0 {
        tray::WAKE_FD.store(wake[1], Relaxed);
    }
    unsafe {
        libc::signal(libc::SIGUSR1, on_usr1 as extern "C" fn(libc::c_int) as libc::sighandler_t);
    }
    if !cfg.window {
        report::write_info(&cfg, None);
    }
    let tray_thread = (!cfg.window).then(|| tray::spawn(sh.clone()));

    let mut cur_fps = sh.fps.load(Relaxed).max(1);
    let mut period = Duration::from_secs_f32(1.0 / cur_fps as f32);
    let mut paused = false;
    let mut next = Instant::now();
    let mut pub_t = Instant::now();
    let mut log_t = Instant::now();
    let mut log_frames: Vec<u32> = vec![];
    let mut trims = 0;
    let mut handoff = !cfg.window;
    let publish = Duration::from_secs(3);
    while !app.exit && !sh.quit.load(Relaxed) {
        // pause toggle: from SIGUSR1 (ctl.sh) or the tray
        let signal = SIG_TOGGLE.swap(false, Relaxed);
        if signal {
            sh.paused.store(!sh.paused.load(Relaxed), Relaxed);
        }
        let want = sh.paused.load(Relaxed);
        if want != paused {
            paused = want;
            let what = if paused { "paused" } else { "resumed" };
            log::write(&format!("{what} ({})", if signal { "ctl.sh or the DynB window" } else { "tray" }));
            if let Some(t) = &tray_thread {
                write_state(paused);
                t.unpark(); // icon + stats now
            }
            next = Instant::now();
            pub_t = Instant::now();
            for s in app.screens.iter_mut() {
                s.frames = 0;
            }
            log_frames.clear();
        }
        let f = sh.fps.load(Relaxed).max(1);
        if f != cur_fps {
            cur_fps = f;
            period = Duration::from_secs_f32(1.0 / f as f32);
            next = Instant::now();
        }
        let sim_dt = cfg.speed / cur_fps as f32;
        desktop.flush();
        let now = Instant::now();
        // One wakeup per drawn frame: before the tick only the wake pipe is
        // watched (compositor events wait at most one frame); at the tick the
        // socket is read without blocking; nothing to draw on (paused, or every
        // output hidden: no frame callback) = sleep on socket + pipe, no timer
        // (hidden: one wake per usage publish).
        let wait = if paused {
            Some(None)
        } else if now < next {
            None
        } else {
            Some(Some(Duration::ZERO))
        };
        let ok = match wait {
            None => desktop.pump(&mut app, wake[0], false, Some(next - now)),
            Some(t) => desktop.pump(&mut app, wake[0], true, t),
        };
        if !ok {
            break;
        }
        if paused && app.any_ready() && app.screens.iter().any(|s| s.exposed) {
            app.render(None);
        }
        if paused || Instant::now() < next {
            continue;
        }
        if !app.any_ready() {
            let left = publish.saturating_sub(pub_t.elapsed());
            if !desktop.pump(&mut app, wake[0], true, Some(left)) {
                break;
            }
        }
        if app.any_ready() {
            let now = Instant::now();
            app.render(Some(sim_dt));
            next += period;
            if next < now {
                next = now + period; // fell behind (or was hidden): don't burst
            }
        }
        if handoff && (start.elapsed() > publish || app.screens.iter().all(|s| s.frames > 0)) {
            handoff = false;
            retire_others();
            write_state(paused); // only now: if this one died early, the old one's state stays true
        }
        let el = pub_t.elapsed();
        if el >= publish {
            let secs = el.as_secs_f32();
            if log_frames.len() != app.screens.len() {
                log_frames = vec![0; app.screens.len()];
            }
            let fps: Vec<f32> = app.screens.iter_mut().enumerate().map(|(i, s)| {
                log_frames[i] += s.frames;
                let f = s.frames as f32 / secs;
                s.frames = 0;
                f
            }).collect();
            if !cfg.window {
                app.write_usage(&fps);
            }
            // give freed startup memory (shader compiles, cache painting) back to the OS
            if trims < 2 {
                trims += 1;
                unsafe { libc::malloc_trim(0) };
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
            unsafe { libc::malloc_trim(0) };
            log_t = Instant::now();
        }
    }
    log::write(if sh.quit.load(Relaxed) {
        "stopped: quit from the tray"
    } else if app.exit {
        "stopped: window closed"
    } else {
        "stopped: lost the connection to the desktop (logged out, or the compositor ended)"
    });
}

/// Sleep in poll() on the wake pipe and `fd` (-1 = none), at most `timeout`
/// (None = until woken). True when `fd` has something to read.
fn sleep(wake_fd: i32, fd: i32, timeout: Option<Duration>) -> bool {
    let mut pfd = [
        libc::pollfd { fd: wake_fd, events: libc::POLLIN, revents: 0 },
        libc::pollfd { fd, events: libc::POLLIN, revents: 0 },
    ];
    // round up: a timer that fires a hair early would cost a second wakeup
    let ms = timeout.map_or(-1, |t| (t.as_micros().div_ceil(1000)).min(i32::MAX as u128) as i32);
    let r = unsafe { libc::poll(pfd.as_mut_ptr(), 2, ms) };
    if r > 0 && pfd[0].revents != 0 {
        let mut buf = [0u8; 64];
        while unsafe { libc::read(wake_fd, buf.as_mut_ptr() as *mut c_void, buf.len()) } > 0 {}
    }
    r > 0 && pfd[1].revents & (libc::POLLIN | libc::POLLERR | libc::POLLHUP) != 0
}

impl Desktop {
    fn flush(&self) {
        if let Desktop::Wayland(conn, _) = self {
            let _ = conn.flush();
        } // X11: `pending` flushes
    }

    /// Sleep on the wake pipe and (`listen`) the desktop's socket, at most `timeout`,
    /// then handle what came. False when the connection is gone.
    fn pump(&mut self, app: &mut App, wake_fd: i32, listen: bool, timeout: Option<Duration>) -> bool {
        match self {
            Desktop::Wayland(_, queue) => {
                let guard = if listen {
                    match queue.prepare_read() {
                        Some(g) => Some(g),
                        // events already queued: dispatch them, don't sleep
                        None => return queue.dispatch_pending(app).is_ok(),
                    }
                } else {
                    None
                };
                let fd = guard.as_ref().map_or(-1, |g| g.connection_fd().as_raw_fd());
                if sleep(wake_fd, fd, timeout)
                    && let Some(g) = guard
                        && let Err(wayland_client::backend::WaylandError::Io(e)) = g.read()
                            && e.kind() != std::io::ErrorKind::WouldBlock {
                                return false;
                            }
                queue.dispatch_pending(app).is_ok()
            }
            // a lost X connection ends the process inside Xlib
            Desktop::X11(x) => {
                if !listen {
                    sleep(wake_fd, -1, timeout);
                } else if !x.pending() {
                    sleep(wake_fd, x.fd(), timeout);
                }
                // after every sleep: X has no frame callbacks that would make the loop listen,
                // so on a computer that keeps up, events would never be read
                x.dispatch(app);
                true
            }
        }
    }
}
