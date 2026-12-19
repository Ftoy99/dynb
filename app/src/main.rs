//! dynb: animated wallpaper for wlroots/Hyprland.
//! One process, one layer-shell surface per output, femtovg on EGL/GLES3.
//! Draws at the configured fps (not vsync) and skips outputs the
//! compositor is not showing (no frame callback = not visible).

mod scene;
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
}

fn write_state(paused: bool) {
    let d = format!("{}/dynb", std::env::var("XDG_RUNTIME_DIR").unwrap_or("/tmp".into()));
    let _ = std::fs::create_dir_all(&d);
    let _ = std::fs::write(format!("{d}/state"), if paused { "paused" } else { "running" });
}

type Egl = egl::Instance<egl::Static>;

struct Gl {
    egl: Rc<Egl>,
    display: egl::Display,
    config: egl::Config,
    context: egl::Context,
}

struct Screen {
    output: wl_output::WlOutput,
    layer: LayerSurface,
    w: u32,
    h: u32,
    scale: i32,
    configured: bool,
    /// compositor asked for a frame (surface visible) since last draw
    frame_ok: bool,
    wl_egl: Option<wayland_egl::WlEglSurface>,
    egl_surface: Option<egl::Surface>,
    canvas: Option<Canvas<OpenGl>>,
    world: Option<scene::World>,
    frames: u32,
}

struct App {
    registry_state: RegistryState,
    output_state: OutputState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    gl: Gl,
    screens: Vec<Screen>,
    cfg: Config,
    exit: bool,
    /// usage readout: seconds summed over outputs since the last write
    u_step: f64,
    u_flush: f64,
    u_swap: f64,
    /// render ticks that drew at least one output
    u_ticks: u32,
}

#[derive(Clone)]
pub struct Config {
    pub preset: String,
    pub fps: f32,
    pub speed: f32,
    pub off: Vec<String>,
    /// offscreen render: (png path, seconds, width, height)
    pub shot: Option<(String, f32, u32, u32)>,
}

fn parse_args() -> Config {
    let mut c = Config { preset: "morning_city".into(), fps: 30.0, speed: 1.0, off: vec![], shot: None };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--preset" => c.preset = it.next().unwrap_or(c.preset),
            "--fps" => c.fps = it.next().and_then(|v| v.parse().ok()).unwrap_or(c.fps),
            "--speed" => c.speed = it.next().and_then(|v| v.parse().ok()).unwrap_or(c.speed),
            "--off" => {
                c.off = it.next().unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(String::from).collect()
            }
            "--shot" => {
                // --shot out.png SECS WxH
                let path = it.next().unwrap_or("shot.png".into());
                let secs = it.next().and_then(|v| v.parse().ok()).unwrap_or(10.0);
                let wh = it.next().unwrap_or("1920x1080".into());
                let (w, h) = wh.split_once('x').map(|(a, b)| (a.parse().unwrap_or(1920), b.parse().unwrap_or(1080))).unwrap_or((1920, 1080));
                c.shot = Some((path, secs, w, h));
            }
            _ => eprintln!("dynb: unknown arg {a}"),
        }
    }
    c.fps = c.fps.clamp(30.0, 240.0);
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
        if self.screens.iter().any(|s| s.output == output) {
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
            output, layer, w: 0, h: 0, scale: 1, configured: false, frame_ok: true,
            wl_egl: None, egl_surface: None, canvas: None, world: None, frames: 0,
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
        if s.canvas.is_none() {
            let egl = gl.egl.clone();
            let renderer = unsafe {
                OpenGl::new_from_function(|name| {
                    egl.get_proc_address(name).map_or(std::ptr::null(), |p| p as *const c_void)
                })
            }
            .expect("femtovg renderer");
            s.canvas = Some(Canvas::new(renderer).expect("canvas"));
        }
        let c = s.canvas.as_mut().unwrap();
        c.set_size(bw as u32, bh as u32, 1.0);
        match &mut s.world {
            Some(w) => w.resize(bw as f32, bh as f32),
            None => s.world = Some(scene::World::new(&self.cfg, bw as f32, bh as f32)),
        }
    }

    fn render(&mut self, dt: f32, qh: &QueueHandle<Self>) {
        let gl = &self.gl;
        let mut drew = false;
        for s in self.screens.iter_mut() {
            if !s.configured || !s.frame_ok {
                // still step the sim so a re-shown screen is current
                if let Some(w) = &mut s.world {
                    w.step(dt);
                }
                continue;
            }
            let (Some(es), Some(canvas), Some(world)) = (s.egl_surface, s.canvas.as_mut(), s.world.as_mut()) else {
                continue;
            };
            let t0 = Instant::now();
            world.step(dt);
            let t1 = Instant::now();
            if gl.egl.make_current(gl.display, Some(es), Some(es), Some(gl.context)).is_err() {
                continue;
            }
            world.draw(canvas);
            let t3 = Instant::now();
            canvas.flush();
            let t4 = Instant::now();
            s.frame_ok = false;
            let surf = s.layer.wl_surface();
            surf.frame(qh, smithay_client_toolkit::compositor::FrameCallbackData(surf.clone()));
            let _ = gl.egl.swap_buffers(gl.display, es);
            let t5 = Instant::now();
            s.frames += 1;
            self.u_step += (t1 - t0).as_secs_f64();
            self.u_flush += (t4 - t3).as_secs_f64();
            self.u_swap += (t5 - t4).as_secs_f64();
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
        for s in self.screens.iter_mut() {
            let Some(w) = s.world.as_mut() else { continue };
            for (name, v) in w.take_prof() {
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
        if let Some(i) = self.screens.iter().position(|s| s.output == output) {
            self.drop_screen(i);
        }
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        if let Some(i) = self.screens.iter().position(|s| &s.layer == layer) {
            self.drop_screen(i);
        }
        if self.screens.is_empty() {
            self.exit = true;
        }
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface, cfg: LayerSurfaceConfigure, _: u32) {
        let Some(i) = self.screens.iter().position(|s| &s.layer == layer) else { return };
        let s = &mut self.screens[i];
        s.w = cfg.new_size.0.max(1);
        s.h = cfg.new_size.1.max(1);
        s.configured = true;
        s.frame_ok = true;
        self.ensure_gl(i);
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

/// Offscreen render for checks: step SECS at 30 Hz, draw, save PNG, print timing.
fn shot(cfg: &Config) {
    let (path, secs, w, h) = cfg.shot.clone().unwrap();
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
    let surf = egl.create_pbuffer_surface(display, config, &[egl::WIDTH, w as i32, egl::HEIGHT, h as i32, egl::NONE]).unwrap();
    egl.make_current(display, Some(surf), Some(surf), Some(ctx)).unwrap();
    let e2 = egl.clone();
    let renderer = unsafe {
        OpenGl::new_from_function(|n| e2.get_proc_address(n).map_or(std::ptr::null(), |p| p as *const c_void))
    }
    .unwrap();
    let mut canvas = Canvas::new(renderer).unwrap();
    canvas.set_size(w, h, 1.0);
    let mut world = scene::World::new(cfg, w as f32, h as f32);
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
    for v in world.prof.iter_mut() { *v = 0.0; }
    for _ in 0..n {
        if prof { world.step(dt * cfg.speed); }
        world.draw(&mut canvas);
        let tf = Instant::now();
        canvas.flush();
        flush_s += tf.elapsed().as_secs_f64();
    }
    if prof {
        for (name, v) in world.part_names().iter().zip(world.prof.iter()) {
            eprintln!("PROF {name:10} {:.3} ms", v * 1000.0 / n as f64);
        }
        eprintln!("PROF flush      {:.3} ms", flush_s * 1000.0 / n as f64);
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
    let f = std::fs::File::create(&path).expect("png file");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), iw as u32, ih as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&bytes).unwrap();
    println!("SHOT {path} simMs={sim_ms:.3} drawMs={draw_ms:.2}");
}

fn main() {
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
        cfg: cfg.clone(),
        exit: false,
        u_step: 0.0,
        u_flush: 0.0,
        u_swap: 0.0,
        u_ticks: 0,
    };
    // outputs known at start
    queue.roundtrip(&mut app).expect("roundtrip");
    let outs: Vec<_> = app.output_state.outputs().collect();
    for o in outs {
        app.add_output(&qh, o);
    }

    let sh = Arc::new(tray::Shared {
        paused: AtomicBool::new(false),
        fps: std::sync::atomic::AtomicU32::new(cfg.fps.round() as u32),
        quit: AtomicBool::new(false),
        screen_fps: std::sync::Mutex::new(vec![]),
        preset: std::sync::Mutex::new(cfg.preset.clone()),
    });
    unsafe {
        libc::signal(libc::SIGUSR1, on_usr1 as extern "C" fn(libc::c_int) as libc::sighandler_t);
    }
    write_state(false);
    tray::spawn(sh.clone());

    let mut cur_fps = sh.fps.load(Relaxed).max(1);
    let mut period = Duration::from_secs_f32(1.0 / cur_fps as f32);
    let mut paused = false;
    let mut next = Instant::now();
    let mut pub_t = Instant::now();
    let mut log_t = Instant::now();
    let mut log_frames: Vec<u32> = vec![];
    let mut trims = 0;
    while !app.exit && !sh.quit.load(Relaxed) {
        // pause toggle: from SIGUSR1 (ctl.sh) or the tray
        if SIG_TOGGLE.swap(false, Relaxed) {
            sh.paused.store(!sh.paused.load(Relaxed), Relaxed);
        }
        let want = sh.paused.load(Relaxed);
        if want != paused {
            paused = want;
            write_state(paused);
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
        // paused: no rendering, long poll (tray/signal wake within 250 ms)
        let wait = if paused { Duration::from_millis(250) } else { next.saturating_duration_since(now) };
        if let Some(guard) = queue.prepare_read() {
            let fd = guard.connection_fd().as_raw_fd();
            let mut pfd = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
            let ms = wait.as_millis().min(1000) as i32;
            let r = unsafe { libc::poll(&mut pfd, 1, ms) };
            if r > 0 {
                let _ = guard.read();
            }
        }
        if queue.dispatch_pending(&mut app).is_err() {
            break;
        }
        if paused {
            continue;
        }
        let now = Instant::now();
        if now >= next {
            app.render(sim_dt, &qh);
            next += period;
            if now > next + period * 4 {
                next = now + period; // fell behind: don't burst
            }
        }
        let el = pub_t.elapsed();
        if el >= Duration::from_secs(3) {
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
            app.write_usage(&fps);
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
