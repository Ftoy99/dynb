//! Shared helpers for scene parts: RNG (same mulberry32 as sim.js), colours,
//! soft puffs, cached layers.

use femtovg::{renderer::OpenGl, Canvas, Color, ImageFlags, ImageId, Paint, Path, PixelFormat, RenderTarget};

pub type Cv = Canvas<OpenGl>;

/// mulberry32, bit-identical to `makeRng` in sim.js. `next()` = r() in JS.
#[derive(Clone)]
pub struct Rng(u32);
impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(if seed == 0 { 1 } else { seed })
    }
    pub fn next(&mut self) -> f32 {
        self.next_f64() as f32
    }
    pub fn next_f64(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B79F5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64) / 4294967296.0
    }
    /// uniform in [a, b)
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.next() < p
    }
    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[((self.next() * v.len() as f32) as usize).min(v.len() - 1)]
    }
}

pub fn clamp(v: f32, a: f32, b: f32) -> f32 {
    v.max(a).min(b)
}
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// ease in-out sine on 0..1
pub fn ease(t: f32) -> f32 {
    0.5 - 0.5 * (std::f32::consts::PI * clamp(t, 0.0, 1.0)).cos()
}

/// "#rrggbb" with alpha 0..1
pub fn hexa(hex: &str, a: f32) -> Color {
    let mut c = Color::hex(hex);
    c.a = clamp(a, 0.0, 1.0);
    c
}
pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::rgbaf(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, clamp(a, 0.0, 1.0))
}
/// Qt.hsla equivalent (all 0..1)
pub fn hsla(h: f32, s: f32, l: f32, a: f32) -> Color {
    Color::hsla(h.rem_euclid(1.0), s, l, clamp(a, 0.0, 1.0))
}

pub fn fill_rect(c: &mut Cv, x: f32, y: f32, w: f32, h: f32, col: Color) {
    let mut p = Path::new();
    p.rect(x, y, w, h);
    c.fill_path(&p, &Paint::color(col));
}
pub fn fill_circle(c: &mut Cv, x: f32, y: f32, r: f32, col: Color) {
    let mut p = Path::new();
    p.circle(x, y, r);
    c.fill_path(&p, &Paint::color(col));
}
pub fn line(c: &mut Cv, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, col: Color) {
    let mut p = Path::new();
    p.move_to(x0, y0);
    p.line_to(x1, y1);
    c.stroke_path(&p, &Paint::color(col).with_line_width(width));
}
/// soft round puff (smoke, steam, glow): radial gradient to transparent
pub fn puff(c: &mut Cv, x: f32, y: f32, r: f32, col: Color) {
    if r <= 0.0 || col.a <= 0.001 {
        return;
    }
    let mut edge = col;
    edge.a = 0.0;
    let mut p = Path::new();
    p.circle(x, y, r);
    c.fill_path(&p, &Paint::radial_gradient(x, y, 0.0, r, col, edge));
}

/// A layer painted once into an offscreen image and then blitted each frame.
/// Call `invalidate()` on resize; `draw()` repaints via `paint` only when stale.
#[derive(Default)]
pub struct Cache {
    img: Option<ImageId>,
    size: (u32, u32),
    stale: bool,
}
impl Cache {
    pub fn invalidate(&mut self) {
        self.stale = true;
    }
    pub fn draw(&mut self, c: &mut Cv, paint: impl FnOnce(&mut Cv)) {
        let (w, h) = (c.width(), c.height());
        if self.img.is_none() || self.size != (w, h) || self.stale {
            if let Some(id) = self.img.take() {
                c.delete_image(id);
            }
            let id = c
                .create_image_empty(w as usize, h as usize, PixelFormat::Rgba8, ImageFlags::FLIP_Y | ImageFlags::PREMULTIPLIED)
                .expect("cache image");
            c.set_render_target(RenderTarget::Image(id));
            c.clear_rect(0, 0, w, h, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
            paint(c);
            c.set_render_target(RenderTarget::Screen);
            self.img = Some(id);
            self.size = (w, h);
            self.stale = false;
        }
        let id = self.img.unwrap();
        let (w, h) = (w as f32, h as f32);
        let mut p = Path::new();
        p.rect(0.0, 0.0, w, h);
        c.fill_path(&p, &Paint::image(id, 0.0, 0.0, w, h, 0.0, 1.0));
    }
}

/// Bake a radial gradient (unit circle, alpha already in the stops, drawn at full
/// strength) into a `size`x`size` image once; draw it later with `blit_baked`.
pub fn bake_radial(c: &mut Cv, size: u32, stops: &[(f32, Color)]) -> ImageId {
    let id = c
        .create_image_empty(size as usize, size as usize, PixelFormat::Rgba8, ImageFlags::FLIP_Y | ImageFlags::PREMULTIPLIED)
        .expect("baked image");
    c.set_render_target(RenderTarget::Image(id));
    c.clear_rect(0, 0, size, size, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
    let r = size as f32 / 2.0;
    let mut p = Path::new();
    p.rect(0.0, 0.0, size as f32, size as f32);
    let g = Paint::radial_gradient_stops(r, r, 0.0, r, stops.iter().copied());
    c.fill_path(&p, &g);
    c.set_render_target(RenderTarget::Screen);
    id
}

/// Draw a baked soft image centred at (x, y) with radii (rx, ry) and global alpha.
pub fn blit_baked(c: &mut Cv, id: ImageId, x: f32, y: f32, rx: f32, ry: f32, alpha: f32) {
    let mut p = Path::new();
    p.rect(x - rx, y - ry, 2.0 * rx, 2.0 * ry);
    let mut paint = Paint::image(id, x - rx, y - ry, 2.0 * rx, 2.0 * ry, 0.0, alpha);
    paint.set_anti_alias(false);
    c.fill_path(&p, &paint);
}
