//! The half of the wallpaper that is the same on every system: scenes, drawing, pace, live
//! stats. `linux` and `win` own the windows, the GL context and the events, and drive this.

use std::{
    ffi::c_void,
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

use femtovg::{renderer::OpenGl, Canvas};

use crate::{api, backgrounds, log, os, report, shared::get_setting, tray::Shared, write_state, Config};

/// How often the live stats are written.
pub const PUBLISH: Duration = Duration::from_secs(3);

/// A window of one system, as a place to draw on.
pub trait Pane {
    /// what draws on it: the GL context
    type Gl;
    /// Can it take a frame now? `moving` false: paused.
    fn ready(&self, moving: bool) -> bool;
    /// Make it the GL draw target; blits read from `read` (none: itself). False: not possible.
    fn bind(&self, gl: &Self::Gl, read: Option<&Self>) -> bool;
    /// Show what was drawn (it is bound).
    fn present(&mut self, gl: &Self::Gl);
}

pub struct Screen<P> {
    pub pane: P,
    /// size in pixels, (0, 0) before `Stage::fit`
    pub size: (u32, u32),
    /// its scene in `Stage::worlds`
    world: Option<usize>,
    /// frames shown since the last stats, and since the last log line
    frames: u32,
    log_frames: u32,
}

impl<P: Pane> Screen<P> {
    pub fn new(pane: P) -> Self {
        Screen { pane, size: (0, 0), world: None, frames: 0, log_frames: 0 }
    }
    fn present(&mut self, gl: &P::Gl) {
        self.pane.present(gl);
        self.frames += 1;
    }
}

pub struct Stage<P> {
    pub cfg: Config,
    pub sh: Arc<Shared>,
    pub screens: Vec<Screen<P>>,
    /// One scene per monitor, each with its own random numbers (`set_screen`). Kept when the
    /// monitor goes: the next one to appear takes it over, images and all.
    /// `--same`: one scene per size, drawn once and copied to the other monitors.
    worlds: Vec<api::World>,
    /// one femtovg canvas (renderer, shaders, images) shared by all screens, and raw GL for
    /// backgrounds with their own shaders
    canvas: Option<(Canvas<OpenGl>, glow::Context)>,
    /// GL_RENDERER / GL_VERSION (bench info)
    gpu: Option<(String, String)>,
    usage: report::Usage,
    pub paused: bool,
    /// when the next frame is due
    pub next: Instant,
    start: Instant,
    published: Instant,
    logged: Instant,
}

impl<P: Pane> Stage<P> {
    pub fn new(cfg: Config) -> Self {
        let now = Instant::now();
        let sh = Arc::new(Shared {
            paused: AtomicBool::new(false),
            #[cfg(target_os = "linux")]
            quit: AtomicBool::new(false),
            screen_fps: Mutex::new(vec![]),
        });
        Stage {
            cfg, sh, screens: vec![], worlds: vec![], canvas: None, gpu: None, usage: report::Usage::default(),
            paused: false, next: now, start: now, published: now, logged: now,
        }
    }

    /// Set up drawing, once; the GL context is current.
    pub fn init(&mut self, load: impl Fn(&str) -> *const c_void) {
        if self.canvas.is_some() {
            return;
        }
        let renderer = unsafe { OpenGl::new_from_function(&load) }.expect("femtovg renderer");
        let glc = unsafe { glow::Context::from_loader_function(&load) };
        let g = report::gl_strings(&glc);
        eprintln!("GPU {} | {}", g.0, g.1);
        log::write(&format!("GPU {}, driver {}", g.0, g.1));
        self.gpu = Some(g);
        self.canvas = Some((Canvas::new(renderer).expect("canvas"), glc));
        self.write_info();
    }

    /// What is running, for `ctl.sh bench`.
    pub fn write_info(&self) {
        if !self.cfg.window {
            report::write_info(&self.cfg, self.gpu.as_ref());
        }
    }

    /// Screen `i` is `size` now: give it a scene of that size.
    pub fn fit(&mut self, i: usize, size: (u32, u32)) {
        let same = self.cfg.same;
        self.screens[i].size = size;
        if same {
            self.screens[i].world = None; // others may still show it at the old size
            let twin = self.screens.iter().find(|s| s.size == size && s.world.is_some());
            if let Some(k) = twin.map(|s| s.world) {
                self.screens[i].world = k;
                return;
            }
        }
        let k = self.screens[i].world.unwrap_or_else(|| (0..).find(|k| self.screens.iter().all(|s| s.world != Some(*k))).unwrap());
        self.screens[i].world = Some(k);
        let (w, h) = (size.0 as f32, size.1 as f32);
        match self.worlds.get_mut(k) {
            Some(world) if world.size() == (w, h) => {}
            Some(world) => world.resize(w, h),
            None => {
                api::util::set_screen(if same { 0 } else { k as u32 });
                self.worlds.push(backgrounds::make_world(&self.cfg.preset, &self.cfg, w, h));
            }
        }
    }

    /// Draw once without showing it: caches and shaders are ready for the first frame.
    #[cfg(windows)]
    pub fn warm_up(&mut self, gl: &P::Gl) {
        let Some((canvas, glc)) = &mut self.canvas else { return };
        for s in &self.screens {
            if let Some(k) = s.world && s.pane.bind(gl, None) {
                canvas.set_size(s.size.0, s.size.1, 1.0);
                self.worlds[k].draw(canvas, glc);
                canvas.flush();
            }
        }
    }

    /// Draw the scenes on every screen that is ready. `dt` None: paused, nothing moves.
    pub fn render(&mut self, gl: &P::Gl, dt: Option<f32>) {
        let Some((canvas, glc)) = &mut self.canvas else { return };
        let u = &mut self.usage;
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
                u.step += t.elapsed().as_secs_f64();
            }
            // drawn on the first monitor, which is shown last: the others copy its back buffer
            let mut first: Option<&mut Screen<P>> = None;
            for s in shown.filter(|s| s.pane.ready(dt.is_some())) {
                let t = Instant::now();
                if first.as_deref().is_some_and(|f| s.pane.bind(gl, Some(&f.pane))) {
                    unsafe { blit_screen(glc, s.size) };
                    s.present(gl);
                    u.swap += t.elapsed().as_secs_f64();
                    continue;
                }
                if !s.pane.bind(gl, None) {
                    continue;
                }
                canvas.set_size(s.size.0, s.size.1, 1.0);
                world.draw(canvas, glc);
                let t = Instant::now();
                canvas.flush();
                u.flush += t.elapsed().as_secs_f64();
                if first.is_none() {
                    first = Some(s);
                } else {
                    s.present(gl); // the driver cannot copy between windows: each one is drawn
                }
            }
            if let Some(s) = first {
                let t = Instant::now();
                s.pane.bind(gl, None);
                s.present(gl);
                u.swap += t.elapsed().as_secs_f64();
                drew = true;
            }
        }
        if drew {
            u.ticks += 1;
        }
    }

    /// Draw the frame that is due and set when the next one is.
    pub fn tick(&mut self, gl: &P::Gl) {
        let now = Instant::now();
        self.render(gl, Some(self.cfg.speed / self.cfg.fps));
        let period = Duration::from_secs_f32(1.0 / self.cfg.fps);
        self.next += period;
        if self.next < now {
            self.next = now + period; // fell behind (or was hidden): don't burst
        }
    }

    /// Follow `Shared::paused`. True when it changed.
    pub fn pause_changed(&mut self) -> bool {
        let want = self.sh.paused.load(Relaxed);
        if want == self.paused {
            return false;
        }
        self.paused = want;
        if !self.cfg.window {
            write_state(want);
        }
        self.restart_clock();
        true
    }

    /// Take over a new frame rate from the settings; the scene goes on where it is.
    pub fn reload_fps(&mut self) {
        let Some(fps) = get_setting("FPS").and_then(|v| v.parse().ok()).map(crate::fps_limit) else { return };
        if fps != self.cfg.fps {
            log::write(&format!("frame rate changed to {fps}"));
            self.cfg.fps = fps;
            self.write_info();
            self.restart_clock();
        }
    }

    fn restart_clock(&mut self) {
        let now = Instant::now();
        (self.next, self.published, self.logged) = (now, now, now);
        for s in &mut self.screens {
            (s.frames, s.log_frames) = (0, 0);
        }
    }

    /// Every screen shows a picture (or it takes too long): time to stop the wallpaper before this one.
    pub fn on_screen(&self) -> bool {
        self.start.elapsed() > PUBLISH || self.screens.iter().all(|s| s.frames > 0)
    }

    /// Time until the next `publish` has something to do.
    #[cfg(target_os = "linux")]
    pub fn publish_in(&self) -> Duration {
        PUBLISH.saturating_sub(self.published.elapsed())
    }

    /// Live numbers for the tray, the DynB window and the benchmark, when it is time.
    pub fn publish(&mut self, name: impl Fn(&P) -> String) {
        let secs = self.published.elapsed().as_secs_f32();
        if secs >= PUBLISH.as_secs_f32() {
            let fps: Vec<f32> = self.screens.iter_mut().map(|s| {
                s.log_frames += s.frames;
                std::mem::take(&mut s.frames) as f32 / secs
            }).collect();
            if !self.cfg.window {
                let names: Vec<String> = self.screens.iter().map(|s| name(&s.pane)).collect();
                report::write_usage(&mut self.worlds, &mut self.usage, &fps, &names);
            }
            // what the start needed (shader compiles, cache painting)
            if self.start.elapsed() < 3 * PUBLISH {
                os::trim_memory();
            }
            if let Ok(mut v) = self.sh.screen_fps.lock() {
                *v = fps;
            }
            self.published = Instant::now();
        }
        let secs = self.logged.elapsed().as_secs_f32();
        if secs >= 60.0 {
            let v: Vec<String> = self.screens.iter_mut().map(|s| format!("{:.1}", std::mem::take(&mut s.log_frames) as f32 / secs)).collect();
            eprintln!("FPS {}", v.join(" "));
            os::trim_memory();
            self.logged = Instant::now();
        }
    }
}

/// Copy the current read surface's back buffer to the current draw surface.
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

#[cfg(test)]
mod tests {
    use super::*;

    struct NoPane;
    impl Pane for NoPane {
        type Gl = ();
        fn ready(&self, _: bool) -> bool {
            false
        }
        fn bind(&self, _: &(), _: Option<&Self>) -> bool {
            false
        }
        fn present(&mut self, _: &()) {}
    }

    fn stage(same: bool, sizes: &[(u32, u32)]) -> Stage<NoPane> {
        let cfg = Config { preset: backgrounds::DEFAULT.into(), fps: 30.0, speed: 1.0, hour: None, off: vec![], same, window: true, shot: None, bench: None };
        let mut s = Stage::new(cfg);
        for (i, size) in sizes.iter().enumerate() {
            s.screens.push(Screen::new(NoPane));
            s.fit(i, *size);
        }
        s
    }
    fn scenes(s: &Stage<NoPane>) -> Vec<usize> {
        s.screens.iter().map(|s| s.world.unwrap()).collect()
    }
    const A: (u32, u32) = (320, 180);
    const B: (u32, u32) = (160, 90);

    #[test]
    fn a_new_monitor_takes_over_the_scene_of_a_gone_one() {
        let mut s = stage(false, &[A, A]);
        assert_eq!(scenes(&s), [0, 1]);
        s.screens.remove(0);
        s.screens.push(Screen::new(NoPane));
        s.fit(1, B);
        assert_eq!((scenes(&s), s.worlds.len()), (vec![1, 0], 2));
        assert_eq!(s.worlds[0].size(), (160.0, 90.0));
    }

    #[test]
    fn same_shares_one_scene_per_size() {
        let mut s = stage(true, &[A, A, B]);
        assert_eq!(scenes(&s), [0, 0, 1]);
        // one of the twins changes: the other keeps the scene and its size
        s.fit(0, B);
        assert_eq!((scenes(&s), s.worlds[0].size()), (vec![1, 0, 1], (320.0, 180.0)));
    }
}
