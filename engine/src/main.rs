//! dynb: animated wallpaper for wlroots/Hyprland.
//! One process, one layer-shell surface per output, femtovg on EGL/GLES3.
//! Draws at the configured fps (not vsync) and skips outputs the
//! compositor is not showing (no frame callback = not visible).
//! Idle costs nothing: paused, or no output visible, the loop sleeps in poll()
//! until the compositor, the tray or a signal wakes it (no timer ticks).

#[allow(dead_code)]
mod api;
mod backgrounds;
mod report;
mod tray;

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
    Connection, Proxy, QueueHandle,
};

/// SIGUSR1 = toggle pause (ctl.sh); handled in the main loop.
static SIG_TOGGLE: AtomicBool = AtomicBool::new(false);
extern "C" fn on_usr1(_: libc::c_int) {
    SIG_TOGGLE.store(true, Relaxed);
    tray::poke();
}

fn write_state(paused: bool) {
    let d = format!("{}/dynb", std::env::var("XDG_RUNTIME_DIR").unwrap_or("/tmp".into()));
    let _ = std::fs::create_dir_all(&d);
    let _ = std::fs::write(format!("{d}/state"), if paused { "paused" } else { "running" });
}


/// GL call counters for `--shot` with DYNB_PROF=2: the femtovg loader hands out
/// counting wrappers for the calls that make up flush cost. Off otherwise.
mod glprof {
    use std::{
        ffi::c_void,
        sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed},
    };
    pub const NAMES: [&str; 8] = ["draws", "verts", "tex", "unif", "fbo", "prog", "state", "vbytes"];
    pub static CNT: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
    pub fn snap() -> [u64; 8] {
        std::array::from_fn(|i| CNT[i].load(Relaxed))
    }
    fn add(i: usize, n: u64) {
        CNT[i].fetch_add(n, Relaxed);
    }
    macro_rules! hooks {
        ($( $slot:ident $name:literal fn($($a:ident: $t:ty),*) $body:block )*) => {
            $( pub static $slot: AtomicUsize = AtomicUsize::new(0); )*
            mod w {
                #[allow(unused_imports)]
                use super::*;
                $(
                    #[allow(non_snake_case)]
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
        BIND_TEXTURE "glBindTexture" fn(_t: u32, _x: u32) { add(2, 1); }
        UNIFORM4FV "glUniform4fv" fn(_l: i32, _n: i32, _v: *const f32) { add(3, 1); }
        BIND_FB "glBindFramebuffer" fn(_t: u32, _f: u32) { add(4, 1); }
        USE_PROGRAM "glUseProgram" fn(_p: u32) { add(5, 1); }
        BUFFER_DATA "glBufferData" fn(_t: u32, n: isize, _d: *const c_void, _u: u32) { add(7, n as u64); }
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

type Egl = egl::Instance<egl::Static>;

struct Gl {
    egl: Rc<Egl>,
    display: egl::Display,
    config: egl::Config,
    context: egl::Context,
}

/// What a scene is shown on: an output's background layer, or a plain window (`--window`).
enum Surf {
    Layer(LayerSurface),
    Window(Window),
}
impl Surf {
    fn wl_surface(&self) -> &wl_surface::WlSurface {
        match self {
            Surf::Layer(l) => l.wl_surface(),
            Surf::Window(w) => w.wl_surface(),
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
    /// compositor asked for a frame (surface visible) since last draw
    frame_ok: bool,
    wl_egl: Option<wayland_egl::WlEglSurface>,
    egl_surface: Option<egl::Surface>,
    /// buffer size in pixels (w, h times scale); picks the screen's `Group`
    size: (u32, u32),
    frames: u32,
}

/// One simulated + drawn scene per distinct output size. Outputs of the same
/// size show the same frame: it is drawn once on the first of them, then blitted
/// from that surface's back buffer straight into the others' (no second
/// tessellation, flush or upload, no extra copy buffer).
struct Group {
    size: (u32, u32),
    world: api::World,
}

/// Copy the current read surface's back buffer to the current draw surface
/// (`eglMakeCurrent(draw = other output, read = drawn output)`).
unsafe fn blit_screen(g: &glow::Context, (w, h): (u32, u32)) {
    use glow::HasContext;
    let (w, h) = (w as i32, h as i32);
    unsafe {
        // femtovg may leave a scissor on; it clips blits too
        g.disable(glow::SCISSOR_TEST);
        g.bind_framebuffer(glow::FRAMEBUFFER, None);
        g.blit_framebuffer(0, 0, w, h, 0, 0, w, h, glow::COLOR_BUFFER_BIT, glow::NEAREST);
    }
}

struct App {
    registry_state: RegistryState,
    output_state: OutputState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    gl: Gl,
    screens: Vec<Screen>,
    /// one femtovg canvas (renderer, shaders, images) shared by all outputs
    canvas: Option<Canvas<OpenGl>>,
    /// raw GL for the output-to-output blits
    glc: Option<glow::Context>,
    groups: Vec<Group>,
    cfg: Config,
    exit: bool,
    /// usage readout: seconds summed over outputs since the last write
    u_step: f64,
    u_flush: f64,
    u_swap: f64,
    /// render ticks that drew at least one output
    u_ticks: u32,
    /// GL_RENDERER / GL_VERSION, read once from the first context (bench info)
    gpu: Option<(String, String)>,
}

#[derive(Clone)]
pub struct Config {
    pub preset: String,
    pub fps: f32,
    pub speed: f32,
    pub off: Vec<String>,
    /// show in a normal window instead of on the desktop (no tray, no state files)
    pub window: bool,
    /// offscreen render: (png path, seconds, width, height, saved size)
    pub shot: Option<(String, f32, u32, u32, (u32, u32))>,
}

fn parse_args() -> Config {
    let mut c = Config { preset: "morning_city".into(), fps: 30.0, speed: 1.0, off: vec![], window: false, shot: None };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--version" => {
                println!("dynb {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--preset" => c.preset = it.next().unwrap_or(c.preset),
            "--fps" => c.fps = it.next().and_then(|v| v.parse().ok()).unwrap_or(c.fps),
            "--speed" => c.speed = it.next().and_then(|v| v.parse().ok()).unwrap_or(c.speed),
            "--window" => c.window = true,
            "--off" => {
                c.off = it.next().unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(String::from).collect()
            }
            "--shot" => {
                // --shot out.png SECS WxH [SAVE_WxH]: render at WxH, save (box-downscaled) at SAVE_WxH
                let path = it.next().unwrap_or("shot.png".into());
                let secs = it.next().and_then(|v| v.parse().ok()).unwrap_or(10.0);
                let wh = |s: Option<String>| -> Option<(u32, u32)> {
                    let s = s?;
                    let (a, b) = s.split_once('x')?;
                    Some((a.parse().ok()?, b.parse().ok()?))
                };
                let (w, h) = wh(it.next()).unwrap_or((1920, 1080));
                let mut save = (w, h);
                let mut peek = it.clone();
                if let Some(sz) = wh(peek.next()) {
                    save = sz;
                    it = peek;
                }
                c.shot = Some((path, secs, w, h, save));
            }
            _ => {
                eprintln!("dynb: unknown arg {a}");
                std::process::exit(2);
            }
        }
    }
    c.fps = c.fps.clamp(30.0, 240.0);
    let id = backgrounds::resolve(&c.preset);
    if id != c.preset {
        eprintln!("dynb: background \"{}\" is not built in, using {id}", c.preset);
        c.preset = id.to_string();
    }
    c
}

fn init_gl(conn: &Connection) -> Gl {
    let egl = Rc::new(egl::Instance::new(egl::Static));
    let display = unsafe { egl.get_display(conn.backend().display_ptr() as *mut c_void) }
        .expect("eglGetDisplay");
    egl.initialize(display).expect("eglInitialize");
    egl.bind_api(egl::OPENGL_ES_API).expect("bind GLES");
    let attrs = [
        egl::RED_SIZE, 8, egl::GREEN_SIZE, 8, egl::BLUE_SIZE, 8, egl::ALPHA_SIZE, 8,
        egl::STENCIL_SIZE, 8, egl::SURFACE_TYPE, egl::WINDOW_BIT,
        egl::RENDERABLE_TYPE, egl::OPENGL_ES3_BIT, egl::NONE,
    ];
    let config = egl.choose_first_config(display, &attrs).expect("eglChooseConfig").expect("no EGL config");
    let ctx_attrs = [egl::CONTEXT_MAJOR_VERSION, 3, egl::NONE];
    let context = egl.create_context(display, config, None, &ctx_attrs).expect("eglCreateContext");
    Gl { egl, display, config, context }
}

impl App {
    fn add_output(&mut self, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        if self.cfg.window || self.screens.iter().any(|s| s.output.as_ref() == Some(&output)) {
            return;
        }
        let surface = self.compositor.create_surface(qh);
        // never take input: empty input region
        if let Ok(region) = smithay_client_toolkit::compositor::Region::new(&self.compositor) {
            surface.set_input_region(Some(region.wl_region()));
        }
        let layer = self.layer_shell.create_layer_surface(qh, surface, Layer::Background, Some("dynb"), Some(&output));
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_size(0, 0);
        layer.commit();
        self.screens.push(Screen {
            output: Some(output), layer: Surf::Layer(layer), w: 0, h: 0, scale: 1, configured: false, frame_ok: true,
            wl_egl: None, egl_surface: None, size: (0, 0), frames: 0,
        });
    }

    fn add_window(&mut self, qh: &QueueHandle<Self>, shell: &XdgShell) {
        let surface = self.compositor.create_surface(qh);
        let win = shell.create_window(surface, WindowDecorations::None, qh);
        win.set_title(format!("DynB {}", self.cfg.preset));
        win.set_app_id(format!("dynb-{}", self.cfg.preset));
        win.commit();
        self.screens.push(Screen {
            output: None, layer: Surf::Window(win), w: 0, h: 0, scale: 1, configured: false, frame_ok: true,
            wl_egl: None, egl_surface: None, size: (0, 0), frames: 0,
        });
    }

    fn drop_screen(&mut self, i: usize) {
        let s = self.screens.remove(i);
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
        if s.wl_egl.is_none() {
            let wl_egl = wayland_egl::WlEglSurface::new(s.layer.wl_surface().id(), bw, bh).expect("wl_egl_window");
            let es = unsafe {
                gl.egl.create_window_surface(gl.display, gl.config, wl_egl.ptr() as egl::NativeWindowType, None)
            }
            .expect("eglCreateWindowSurface");
            s.wl_egl = Some(wl_egl);
            s.egl_surface = Some(es);
        } else if let Some(we) = &s.wl_egl {
            we.resize(bw, bh, 0, 0);
        }
        gl.egl.make_current(gl.display, s.egl_surface, s.egl_surface, Some(gl.context)).expect("make_current");
        let _ = gl.egl.swap_interval(gl.display, 0);
        if self.canvas.is_none() {
            let load = |name: &str| gl.egl.get_proc_address(name).map_or(std::ptr::null(), |p| p as *const c_void);
            let renderer = unsafe { OpenGl::new_from_function(load) }.expect("femtovg renderer");
            self.canvas = Some(Canvas::new(renderer).expect("canvas"));
            self.glc = Some(unsafe { glow::Context::from_loader_function(load) });
            if self.gpu.is_none() {
                let g = report::gl_strings(&gl.egl);
                eprintln!("GPU {} | {}", g.0, g.1);
                self.gpu = Some(g);
                if !self.cfg.window {
                    report::write_info(&self.cfg, self.gpu.as_ref());
                }
            }
        }
        let (old, new) = (s.size, (bw as u32, bh as u32));
        s.size = new;
        if old == new || self.groups.iter().any(|g| g.size == new) {
            return;
        }
        // reuse a group nobody shows any more (its images are freed on resize), else a new one
        let used = |sz: (u32, u32)| self.screens.iter().any(|s| s.size == sz);
        match self.groups.iter_mut().find(|g| !used(g.size)) {
            Some(g) => {
                g.size = new;
                g.world.resize(bw as f32, bh as f32);
            }
            None => self.groups.push(Group {
                size: new,
                world: backgrounds::make_world(&self.cfg.preset, &self.cfg, bw as f32, bh as f32),
            }),
        }
    }

    /// Any output that can take a frame now (configured, visible: its frame callback came).
    fn any_ready(&self) -> bool {
        self.screens.iter().any(|s| s.configured && s.frame_ok && s.egl_surface.is_some())
    }

    fn render(&mut self, dt: f32, qh: &QueueHandle<Self>) {
        let gl = &self.gl;
        let (Some(canvas), Some(glc)) = (self.canvas.as_mut(), self.glc.as_ref()) else { return };
        let mut drew = false;
        for g in self.groups.iter_mut() {
            let size = g.size;
            if !self.screens.iter().any(|s| s.size == size) {
                continue; // nobody shows this size: idle
            }
            // still step when hidden, so a re-shown screen is current
            let t0 = Instant::now();
            g.world.step(dt);
            self.u_step += t0.elapsed().as_secs_f64();
            let mut ready: Vec<&mut Screen> = self
                .screens
                .iter_mut()
                .filter(|s| s.size == size && s.configured && s.frame_ok && s.egl_surface.is_some())
                .collect();
            // draw on the first output that takes the context
            let Some(k0) = ready.iter().position(|s| {
                let es = s.egl_surface.unwrap();
                gl.egl.make_current(gl.display, Some(es), Some(es), Some(gl.context)).is_ok()
            }) else {
                continue;
            };
            let src = ready[k0].egl_surface.unwrap();
            canvas.set_size(size.0, size.1, 1.0);
            g.world.draw(canvas, glc);
            let t = Instant::now();
            canvas.flush();
            self.u_flush += t.elapsed().as_secs_f64();
            // the others: blit from the drawn back buffer before it is swapped away
            for s in ready[k0 + 1..].iter_mut() {
                let es = s.egl_surface.unwrap();
                let t3 = Instant::now();
                if gl.egl.make_current(gl.display, Some(es), Some(src), Some(gl.context)).is_err() {
                    continue;
                }
                unsafe { blit_screen(glc, size) };
                s.frame_ok = false;
                let surf = s.layer.wl_surface();
                surf.frame(qh, smithay_client_toolkit::compositor::FrameCallbackData(surf.clone()));
                let _ = gl.egl.swap_buffers(gl.display, es);
                // the copy to a further output is counted as its swap (present cost)
                self.u_swap += t3.elapsed().as_secs_f64();
                s.frames += 1;
            }
            let t4 = Instant::now();
            if k0 + 1 < ready.len() {
                let _ = gl.egl.make_current(gl.display, Some(src), Some(src), Some(gl.context));
            }
            let s = &mut ready[k0];
            s.frame_ok = false;
            let surf = s.layer.wl_surface();
            surf.frame(qh, smithay_client_toolkit::compositor::FrameCallbackData(surf.clone()));
            let _ = gl.egl.swap_buffers(gl.display, src);
            self.u_swap += t4.elapsed().as_secs_f64();
            s.frames += 1;
            drew = true;
        }
        if drew {
            self.u_ticks += 1;
        }
    }
}

impl App {
    /// Live cost readout: `$XDG_RUNTIME_DIR/dynb/usage`, rewritten atomically every 3 s.
    /// Lines `<part> <ms per frame> <share % of draw>` sorted by cost, then
    /// `flush`, `step`, `swap`, `total` (ms per frame, summed over outputs) and `fps a/b`.
    fn write_usage(&mut self, fps: &[f32]) {
        let n = self.u_ticks.max(1) as f64 / 1000.0;
        let mut parts: Vec<(&'static str, f64)> = vec![];
        for g in self.groups.iter_mut() {
            for (name, v) in g.world.take_prof() {
                match parts.iter_mut().find(|(n2, _)| *n2 == name) {
                    Some(e) => e.1 += v,
                    None => parts.push((name, v)),
                }
            }
        }
        let draw: f64 = parts.iter().map(|p| p.1).sum();
        parts.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut out = String::new();
        for (name, v) in &parts {
            let share = if draw > 0.0 { v / draw * 100.0 } else { 0.0 };
            out += &format!("{name} {:.3} {:.1}\n", v / n, share);
        }
        let total = draw + self.u_flush + self.u_step + self.u_swap;
        out += &format!("flush {:.3}\nstep {:.3}\nswap {:.3}\ntotal {:.3}\n", self.u_flush / n, self.u_step / n, self.u_swap / n, total / n);
        let f: Vec<String> = fps.iter().map(|v| format!("{v:.1}")).collect();
        out += &format!("fps {}\n", f.join("/"));
        // output names in the same order as the fps values
        let names: Vec<String> = self
            .screens
            .iter()
            .map(|s| s.output.as_ref().and_then(|o| self.output_state.info(o)).and_then(|i| i.name).unwrap_or_else(|| "?".into()))
            .collect();
        out += &format!("outputs {}\n", names.join("/"));
        let d = format!("{}/dynb", std::env::var("XDG_RUNTIME_DIR").unwrap_or("/tmp".into()));
        let _ = std::fs::create_dir_all(&d);
        let tmp = format!("{d}/usage.tmp");
        if std::fs::write(&tmp, out).is_ok() {
            let _ = std::fs::rename(&tmp, format!("{d}/usage"));
        }
        self.u_step = 0.0;
        self.u_flush = 0.0;
        self.u_swap = 0.0;
        self.u_ticks = 0;
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, f: i32) {
        if let Some(i) = self.screens.iter().position(|s| s.layer.wl_surface() == surface) {
            self.screens[i].scale = f.max(1);
            surface.set_buffer_scale(f.max(1));
            if self.screens[i].configured {
                self.ensure_gl(i);
            }
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, _: u32) {
        if let Some(s) = self.screens.iter_mut().find(|s| s.layer.wl_surface() == surface) {
            s.frame_ok = true;
        }
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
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
            self.drop_screen(i);
        }
        if self.screens.is_empty() {
            self.exit = true;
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
        &mut self.registry_state
    }
    registry_handlers![OutputState];
}

delegate_registry!(App);
smithay_client_toolkit::delegate_dispatch2!(App);

/// user + system CPU seconds of the whole process
fn cpu_secs() -> f64 {
    let mut u: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) };
    let tv = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6;
    tv(u.ru_utime) + tv(u.ru_stime)
}

/// Offscreen render for checks: step SECS at 30 Hz, draw, save PNG, print timing.
fn shot(cfg: &Config) {
    let (path, secs, w, h, save) = cfg.shot.clone().unwrap();
    let conn = Connection::connect_to_env().expect("no wayland display");
    let egl = Rc::new(egl::Instance::new(egl::Static));
    let display = unsafe { egl.get_display(conn.backend().display_ptr() as *mut c_void) }.expect("display");
    egl.initialize(display).expect("init");
    egl.bind_api(egl::OPENGL_ES_API).unwrap();
    let attrs = [
        egl::RED_SIZE, 8, egl::GREEN_SIZE, 8, egl::BLUE_SIZE, 8, egl::ALPHA_SIZE, 8, egl::STENCIL_SIZE, 8,
        egl::SURFACE_TYPE, egl::PBUFFER_BIT, egl::RENDERABLE_TYPE, egl::OPENGL_ES3_BIT, egl::NONE,
    ];
    let config = egl.choose_first_config(display, &attrs).unwrap().expect("pbuffer config");
    let ctx = egl.create_context(display, config, None, &[egl::CONTEXT_MAJOR_VERSION, 3, egl::NONE]).unwrap();
    // DYNB_OUTS=N: N same-size outputs as live (draw once, copy to the rest); the PNG is the last one
    let outs: usize = std::env::var("DYNB_OUTS").ok().and_then(|v| v.parse().ok()).unwrap_or(1).max(1);
    let surfs: Vec<egl::Surface> = (0..outs)
        .map(|_| egl.create_pbuffer_surface(display, config, &[egl::WIDTH, w as i32, egl::HEIGHT, h as i32, egl::NONE]).unwrap())
        .collect();
    let surf = surfs[0];
    egl.make_current(display, Some(surf), Some(surf), Some(ctx)).unwrap();
    let e2 = egl.clone();
    let breakdown = std::env::var("DYNB_PROF").is_ok_and(|v| v == "2");
    let renderer = unsafe {
        OpenGl::new_from_function(|n| {
            let p = e2.get_proc_address(n).map_or(std::ptr::null(), |p| p as *const c_void);
            if breakdown { glprof::wrap(n, p) } else { p }
        })
    }
    .unwrap();
    let mut canvas = Canvas::new(renderer).unwrap();
    canvas.set_size(w, h, 1.0);
    let glc = unsafe { glow::Context::from_loader_function(|n| egl.get_proc_address(n).map_or(std::ptr::null(), |p| p as *const c_void)) };
    let mut present_s = 0.0;
    let mut world = backgrounds::make_world(&cfg.preset, cfg, w as f32, h as f32);
    let dt = 1.0 / 30.0;
    let steps = (secs / dt) as usize;
    let t0 = Instant::now();
    for _ in 0..steps {
        world.step(dt * cfg.speed);
    }
    let sim_ms = t0.elapsed().as_secs_f64() * 1000.0 / steps.max(1) as f64;
    let t1 = Instant::now();
    let n = 30;
    let prof = std::env::var("DYNB_PROF").is_ok();
    let n = if prof { 300 } else { n };
    let mut flush_s = 0.0;
    let mut step_s = 0.0;
    for v in world.prof.iter_mut() { *v = 0.0; }
    let cpu0 = cpu_secs();
    for _ in 0..n {
        if prof {
            let ts = Instant::now();
            world.step(dt * cfg.speed);
            step_s += ts.elapsed().as_secs_f64();
        }
        if outs > 1 {
            egl.make_current(display, Some(surf), Some(surf), Some(ctx)).unwrap();
            canvas.set_size(w, h, 1.0);
        }
        world.draw(&mut canvas, &glc);
        let tf = Instant::now();
        canvas.flush();
        flush_s += tf.elapsed().as_secs_f64();
        if outs > 1 {
            // as live: blit the drawn back buffer into the others, then swap it
            let tp = Instant::now();
            for &o in &surfs[1..] {
                egl.make_current(display, Some(o), Some(surf), Some(ctx)).unwrap();
                unsafe { blit_screen(&glc, (w, h)) };
                let _ = egl.swap_buffers(display, o);
            }
            egl.make_current(display, Some(surf), Some(surf), Some(ctx)).unwrap();
            let _ = egl.swap_buffers(display, surf);
            present_s += tp.elapsed().as_secs_f64();
        }
    }
    if prof {
        for (name, v) in world.part_names().iter().zip(world.prof.iter()) {
            eprintln!("PROF {name:10} {:.3} ms", v * 1000.0 / n as f64);
        }
        eprintln!("PROF flush      {:.3} ms", flush_s * 1000.0 / n as f64);
        eprintln!("PROF step       {:.3} ms", step_s * 1000.0 / n as f64);
        unsafe { libc::malloc_trim(0) };
        let st = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let kb = |k: &str| st.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).unwrap_or("?").to_string();
        let mi = unsafe { libc::mallinfo2() };
        eprintln!("PROF mem        rss {} kB, anon {} kB, file {} kB, heap used {} kB", kb("VmRSS:"), kb("RssAnon:"), kb("RssFile:"), mi.uordblks / 1024);
        if outs > 1 {
            eprintln!("PROF copy       {:.3} ms ({outs} outputs, copy + switch)", present_s * 1000.0 / n as f64);
        }
        // all threads (incl. Mesa's glthread and driver threads), per frame
        eprintln!("PROF cpu        {:.3} ms", (cpu_secs() - cpu0) * 1000.0 / n as f64);
        let g = report::gl_strings(&egl);
        eprintln!("GPU {} | {}", g.0, g.1);
    }
    if breakdown {
        // per part: CPU draw, flush when flushed alone, GL calls; flush after every part
        let names = world.part_names();
        let k = names.len();
        let m = 60;
        let mut fl = vec![0.0f64; k + 1];
        let mut cn = vec![[0u64; 8]; k + 1];
        for v in world.prof.iter_mut() { *v = 0.0; }
        for _ in 0..m {
            world.step(dt * cfg.speed);
            let mut last = glprof::snap();
            world.draw_with(&mut canvas, &glc, &mut |c, i| {
                let t = Instant::now();
                c.flush();
                fl[i] += t.elapsed().as_secs_f64();
                let now = glprof::snap();
                for j in 0..8 { cn[i][j] += now[j] - last[j]; }
                last = now;
            });
            let t = Instant::now();
            canvas.flush();
            fl[k] += t.elapsed().as_secs_f64();
            let now = glprof::snap();
            for j in 0..8 { cn[k][j] += now[j] - last[j]; }
        }
        eprintln!("BREAK {:10} {:>7} {:>7} {}", "part", "drawms", "flushms", glprof::NAMES.map(|n| format!("{n:>7}")).join(" "));
        for i in 0..=k {
            let (name, d) = if i < k { (names[i], world.prof[i]) } else { ("(rest)", 0.0) };
            let c: Vec<String> = cn[i].iter().map(|v| format!("{:>7.0}", *v as f64 / m as f64)).collect();
            eprintln!("BREAK {name:10} {:7.3} {:7.3} {}", d * 1000.0 / m as f64, fl[i] * 1000.0 / m as f64, c.join(" "));
        }
    }
    if outs > 1 {
        // the PNG is the last output: checks the copy
        let o = surfs[outs - 1];
        egl.make_current(display, Some(o), Some(o), Some(ctx)).unwrap();
    }
    let mut px = [0u8; 4];
    unsafe {
        let g = glow::Context::from_loader_function(|n| egl.get_proc_address(n).map_or(std::ptr::null(), |p| p as *const c_void));
        use glow::HasContext;
        g.finish();
        g.read_pixels(0, 0, 1, 1, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
    }
    let draw_ms = t1.elapsed().as_secs_f64() * 1000.0 / n as f64;
    let img = canvas.screenshot().expect("screenshot");
    let (buf, iw, ih) = img.into_contiguous_buf();
    let mut bytes = Vec::with_capacity(iw * ih * 4);
    for p in buf.iter() {
        bytes.extend_from_slice(&[p.r, p.g, p.b, 255]);
    }
    let (bytes, iw, ih, color) = report::fit(bytes, iw, ih, save);
    let f = std::fs::File::create(&path).expect("png file");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), iw as u32, ih as u32);
    enc.set_color(color);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&bytes).unwrap();
    println!("SHOT {path} simMs={sim_ms:.3} drawMs={draw_ms:.2}");
    // DYNB_SEQ=FRAMES,STEPS: then save FRAMES more frames, STEPS sim ticks apart,
    // as <path>.000.png ... (for README GIFs via ffmpeg)
    if let Some((nf, every)) = std::env::var("DYNB_SEQ").ok().and_then(|v| {
        let (a, b) = v.split_once(',')?;
        Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?))
    }) {
        for i in 0..nf {
            for _ in 0..every.max(1) {
                world.step(dt * cfg.speed);
            }
            world.draw(&mut canvas, &glc);
            canvas.flush();
            let img = canvas.screenshot().expect("screenshot");
            let (buf, iw, ih) = img.into_contiguous_buf();
            let mut bytes = Vec::with_capacity(iw * ih * 4);
            for p in buf.iter() {
                bytes.extend_from_slice(&[p.r, p.g, p.b, 255]);
            }
            let (bytes, iw, ih, color) = report::fit(bytes, iw, ih, save);
            let fp = format!("{path}.{i:03}.png");
            let f = std::fs::File::create(&fp).expect("png file");
            let mut enc = png::Encoder::new(std::io::BufWriter::new(f), iw as u32, ih as u32);
            enc.set_color(color);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&bytes).unwrap();
        }
        println!("SEQ {nf} frames");
    }
}

fn main() {
    // Mesa's glthread moves GL calls to a second thread: for our few thousand
    // small calls per frame the hand-off costs more CPU than it saves (about 10%
    // of the process). Off unless the user set it.
    if std::env::var_os("mesa_glthread").is_none() {
        // SAFETY: first thing in main, no other threads yet
        unsafe { std::env::set_var("mesa_glthread", "false") };
    }
    let cfg = parse_args();
    if cfg.shot.is_some() {
        shot(&cfg);
        return;
    }
    let conn = Connection::connect_to_env().expect("no wayland display");
    let (globals, mut queue) = registry_queue_init(&conn).expect("registry");
    let qh = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor");
    let layer_shell = LayerShell::bind(&globals, &qh).expect("wlr layer shell");
    let gl = init_gl(&conn);
    let mut app = App {
        registry_state: RegistryState::new(&globals),
        output_state: OutputState::new(&globals, &qh),
        compositor,
        layer_shell,
        gl,
        screens: vec![],
        canvas: None,
        glc: None,
        groups: vec![],
        cfg: cfg.clone(),
        exit: false,
        u_step: 0.0,
        u_flush: 0.0,
        u_swap: 0.0,
        u_ticks: 0,
        gpu: None,
    };
    // outputs known at start
    queue.roundtrip(&mut app).expect("roundtrip");
    let outs: Vec<_> = app.output_state.outputs().collect();
    for o in outs {
        app.add_output(&qh, o);
    }
    if cfg.window {
        let shell = XdgShell::bind(&globals, &qh).expect("xdg shell");
        app.add_window(&qh, &shell);
    }

    let sh = Arc::new(tray::Shared {
        paused: AtomicBool::new(false),
        fps: std::sync::atomic::AtomicU32::new(cfg.fps.round() as u32),
        quit: AtomicBool::new(false),
        screen_fps: std::sync::Mutex::new(vec![]),
        preset: std::sync::Mutex::new(cfg.preset.clone()),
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
        write_state(false);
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
    let publish = Duration::from_secs(3);
    while !app.exit && !sh.quit.load(Relaxed) {
        // pause toggle: from SIGUSR1 (ctl.sh) or the tray
        if SIG_TOGGLE.swap(false, Relaxed) {
            sh.paused.store(!sh.paused.load(Relaxed), Relaxed);
        }
        let want = sh.paused.load(Relaxed);
        if want != paused {
            paused = want;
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
        let _ = conn.flush();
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
            None => pump(&mut queue, &mut app, wake[0], false, Some(next - now)),
            Some(t) => pump(&mut queue, &mut app, wake[0], true, t),
        };
        if !ok {
            break;
        }
        if paused || Instant::now() < next {
            continue;
        }
        if !app.any_ready() {
            let left = publish.saturating_sub(pub_t.elapsed());
            if !pump(&mut queue, &mut app, wake[0], true, Some(left)) {
                break;
            }
        }
        if app.any_ready() {
            let now = Instant::now();
            app.render(sim_dt, &qh);
            next += period;
            if next < now {
                next = now + period; // fell behind (or was hidden): don't burst
            }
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
}

/// Sleep in poll() on the wake pipe and (`wl`) the Wayland socket, at most
/// `timeout` (None = until woken), then read and dispatch what came.
/// False when the connection is gone.
fn pump(queue: &mut wayland_client::EventQueue<App>, app: &mut App, wake_fd: i32, wl: bool, timeout: Option<Duration>) -> bool {
    let guard = if wl {
        match queue.prepare_read() {
            Some(g) => Some(g),
            // events already queued: dispatch them, don't sleep
            None => return queue.dispatch_pending(app).is_ok(),
        }
    } else {
        None
    };
    let mut pfd = [
        libc::pollfd { fd: wake_fd, events: libc::POLLIN, revents: 0 },
        libc::pollfd { fd: guard.as_ref().map_or(-1, |g| g.connection_fd().as_raw_fd()), events: libc::POLLIN, revents: 0 },
    ];
    // round up: a timer that fires a hair early would cost a second wakeup
    let ms = timeout.map_or(-1, |t| (t.as_micros().div_ceil(1000)).min(i32::MAX as u128) as i32);
    let r = unsafe { libc::poll(pfd.as_mut_ptr(), 2, ms) };
    if r > 0 && pfd[0].revents != 0 {
        let mut buf = [0u8; 64];
        while unsafe { libc::read(wake_fd, buf.as_mut_ptr() as *mut c_void, buf.len()) } > 0 {}
    }
    if let Some(g) = guard
        && r > 0 && pfd[1].revents & (libc::POLLIN | libc::POLLERR | libc::POLLHUP) != 0
            && let Err(wayland_client::backend::WaylandError::Io(e)) = g.read()
                && e.kind() != std::io::ErrorKind::WouldBlock {
                    return false;
                }
    queue.dispatch_pending(app).is_ok()
}
