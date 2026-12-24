//! Shared helpers for scene parts: RNG (same mulberry32 as sim.js), colours,
//! cached layers.

use femtovg::{renderer::OpenGl, Canvas, Color, ImageFlags, ImageId, Paint, Path, PixelFormat, RenderTarget};

pub type Cv = Canvas<OpenGl>;

/// mulberry32, bit-identical to `makeRng` in sim.js. `next()` = r() in JS.
/// Same seed, same numbers, but each monitor gets its own variation.
#[derive(Clone)]
pub struct Rng(u32);
thread_local!(pub(super) static SCREEN: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
/// Which monitor the scene made next is for (0 = the first: seeds as written).
pub fn set_screen(n: u32) {
    SCREEN.set(n);
}
impl Default for Rng {
    fn default() -> Self {
        Rng::new(1)
    }
}
impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng((seed ^ SCREEN.get().wrapping_mul(0x9E37_79B9)).max(1))
    }
    /// uniform in [0, 1). The largest f64 values round up to 1.0 as f32, which would put
    /// `(next() * len) as usize` one past the end.
    pub fn next(&mut self) -> f32 {
        (self.next_f64() as f32).min(1.0 - f32::EPSILON / 2.0)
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
/// filled rounded rect (femtovg shrinks `r` to what fits)
pub fn rrect(c: &mut Cv, x: f32, y: f32, w: f32, h: f32, r: f32, col: Color) {
    let mut p = Path::new();
    p.rounded_rect(x, y, w, h, r);
    c.fill_path(&p, &Paint::color(col));
}
/// straight line, one GL draw (no stencil pass: a single segment never overlaps itself)
pub fn line(c: &mut Cv, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, col: Color) {
    let mut p = Path::new();
    p.move_to(x0, y0);
    p.line_to(x1, y1);
    c.stroke_path(&p, &Paint::color(col).with_line_width(width).with_stencil_strokes(false));
}
thread_local! {
    /// (image, its paint handle) of this frame, see `paint_into`
    static TARGETS: std::cell::RefCell<Vec<(ImageId, ImageId)>> = const { std::cell::RefCell::new(Vec::new()) };
}
/// Run `paint` with image `id` as the render target, then go back to the screen.
/// femtovg gives every target a stencil buffer and keeps it as long as the image, which
/// doubles the memory of a baked sprite. So paint through a second handle to the same
/// texture, dropped after the frame: that frees the stencil, not the pixels.
/// For an image repainted all the time, `set_render_target` is cheaper.
pub fn paint_into(c: &mut Cv, id: ImageId, paint: impl FnOnce(&mut Cv)) {
    let known = TARGETS.with_borrow(|t| t.iter().find(|t| t.0 == id).map(|t| t.1));
    let target = known.unwrap_or_else(|| {
        let info = c.image_info(id).expect("image info");
        let tex = c.get_native_texture(id).expect("image texture");
        let target = c.create_image_from_native_texture(tex, info).expect("paint target");
        TARGETS.with_borrow_mut(|t| t.push((id, target)));
        target
    });
    c.set_render_target(RenderTarget::Image(target));
    if known.is_none() {
        clear_stencil(c, target);
    }
    paint(c);
    c.set_render_target(RenderTarget::Screen);
}
/// A new target's stencil holds whatever was in that memory, and femtovg clears it only with
/// the colour: strokes and fills lost bits. An invisible fill of the whole image zeroes it.
fn clear_stencil(c: &mut Cv, target: ImageId) {
    let (w, h) = c.image_size(target).expect("paint target");
    let (w, h) = (w as f32, h as f32);
    let mut p = Path::new();
    // two pieces: not convex, so femtovg goes through the stencil and leaves it zeroed
    p.rect(0.0, 0.0, w, h / 2.0);
    p.rect(0.0, h / 2.0, w, h / 2.0);
    c.save();
    c.reset_transform();
    c.reset_scissor();
    c.fill_path(&p, &Paint::color(Color::rgbaf(0.0, 0.0, 0.0, 0.0)).with_anti_alias(false));
    c.restore();
}
/// Frame drawn: drop the handles of `paint_into` (femtovg does it at the next flush).
pub(super) fn drop_targets(c: &mut Cv) {
    TARGETS.with_borrow_mut(|t| t.drain(..).for_each(|t| c.delete_image(t.1)));
}
/// New transparent `w` x `h` image with `paint` run on it once (see [`paint_into`]).
pub fn bake_image(c: &mut Cv, w: u32, h: u32, paint: impl FnOnce(&mut Cv)) -> ImageId {
    let id = c
        .create_image_empty(w as usize, h as usize, PixelFormat::Rgba8, ImageFlags::FLIP_Y | ImageFlags::PREMULTIPLIED)
        .expect("baked image");
    paint_into(c, id, |c| {
        c.clear_rect(0, 0, w, h, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
        paint(c);
    });
    id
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
            self.img = Some(bake_image(c, w, h, paint));
            self.size = (w, h);
            self.stale = false;
        }
        let id = self.img.unwrap();
        let (w, h) = (w as f32, h as f32);
        let mut p = Path::new();
        p.rect(0.0, 0.0, w, h);
        // full-target rect on whole pixels: no edge to smooth, so no fringe draw
        let mut paint = Paint::image(id, 0.0, 0.0, w, h, 0.0, 1.0);
        paint.set_anti_alias(false);
        c.fill_path(&p, &paint);
    }
}

/// Bake a radial gradient (unit circle, alpha already in the stops, drawn at full
/// strength) into a `size`x`size` image once; draw it later with `blit_baked`.
pub fn bake_radial(c: &mut Cv, size: u32, stops: &[(f32, Color)]) -> ImageId {
    bake_image(c, size, size, |c| {
        let r = size as f32 / 2.0;
        let mut p = Path::new();
        p.rect(0.0, 0.0, size as f32, size as f32);
        let g = Paint::radial_gradient_stops(r, r, 0.0, r, stops.iter().copied());
        c.fill_path(&p, &g);
    })
}

/// Draw a baked soft image centred at (x, y) with radii (rx, ry) and global alpha.
pub fn blit_baked(c: &mut Cv, id: ImageId, x: f32, y: f32, rx: f32, ry: f32, alpha: f32) {
    let mut p = Path::new();
    p.rect(x - rx, y - ry, 2.0 * rx, 2.0 * ry);
    let mut paint = Paint::image(id, x - rx, y - ry, 2.0 * rx, 2.0 * ry, 0.0, alpha);
    paint.set_anti_alias(false);
    c.fill_path(&p, &paint);
}

/// 2D affine [a, b, c, d, e, f]: x' = a x + c y + e, y' = b x + d y + f (femtovg order).
#[derive(Clone, Copy)]
pub struct Xf(pub [f32; 6]);
impl Xf {
    pub fn translate(x: f32, y: f32) -> Self {
        Xf([1.0, 0.0, 0.0, 1.0, x, y])
    }
    /// self then `o` applied in local space (like canvas.translate/rotate/scale calls)
    pub fn then(self, o: Xf) -> Self {
        let [a, b, c, d, e, f] = self.0;
        let [oa, ob, oc, od, oe, of] = o.0;
        Xf([a * oa + c * ob, b * oa + d * ob, a * oc + c * od, b * oc + d * od, a * oe + c * of + e, b * oe + d * of + f])
    }
    pub fn rotate(self, rad: f32) -> Self {
        let (s, c) = rad.sin_cos();
        self.then(Xf([c, s, -s, c, 0.0, 0.0]))
    }
    pub fn scale(self, sx: f32, sy: f32) -> Self {
        self.then(Xf([sx, 0.0, 0.0, sy, 0.0, 0.0]))
    }
    pub fn tr(self, x: f32, y: f32) -> Self {
        self.then(Xf::translate(x, y))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn next_stays_below_one() {
        let v = super::Rng::new(52078625).next(); // the draw that used to round up to 1.0
        assert!(v > 0.9999 && v < 1.0);
    }
}
