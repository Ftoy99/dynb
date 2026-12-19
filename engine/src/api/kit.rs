//! Speed kit: the tools that make a background cost next to nothing.
//!
//! The GPU cost of a frame is mostly the number of femtovg draws (every
//! `fill_path` / `stroke_path` is at least one, gradients and big concave paths
//! cost more). The pattern that keeps a part under ~0.05 ms:
//!
//! 1. Static scenery: paint it once into a [`Cache`](super::util::Cache) (whole
//!    screen) or a [`BoxCache`] (just its bounding box); one blit per frame.
//! 2. Things that move or blink: paint each shape once into an [`Atlas`] cell,
//!    then draw ALL of them per frame as quads in ONE call ([`Atlas::draw`]).
//!    Per-item fade: bake the shape at N alpha levels ([`Atlas::alloc_levels`] +
//!    [`Spr::level`]) and pick the cell with [`level`].
//! 3. Soft round things (glow, smoke, steam): bake with [`paint_puff`] into level
//!    cells instead of a radial gradient per frame.
//!
//! ```ignore
//! // resize: self.atlas_dirty = true;
//! // draw:
//! if self.atlas_dirty {
//!     self.atlas.begin(512);
//!     self.dot = self.atlas.alloc_levels(16.0, 16.0, 16); // 16 alpha levels
//!     self.atlas.create(c);
//!     for k in 0..16 {
//!         let a = (k + 1) as f32 / 16.0;
//!         self.atlas.paint(c, self.dot.level(k), false, |c| paint_puff(c, 16.0, &[(0.0, 1.0), (1.0, 0.0)], a));
//!     }
//!     self.atlas_dirty = false;
//! }
//! let mut q = Vec::with_capacity(self.items.len());
//! for it in &self.items {
//!     if let Some(k) = level(it.alpha, 1.0, 16) {
//!         q.push(self.atlas.at(self.dot.level(k), it.x - 8.0, it.y - 8.0));
//!     }
//! }
//! self.atlas.draw(c, q, false, Color::hex("#ffd27a")); // one draw for all items
//! ```
//!
//! Measure with `DYNB_PROF=1 dynb --preset <id> --shot out.png 40 2560x1440`.

use super::util::Cv;
use femtovg::{Color, DrawCommand, GlyphDrawCommands, ImageFlags, ImageId, Paint, Path, PixelFormat, Quad, RenderTarget};

/// A rect inside an [`Atlas`], in atlas pixels.
#[derive(Clone, Copy, Default)]
pub struct Spr {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Spr {
    /// level cell `k` of a row of `n` cells allocated by [`Atlas::alloc_levels`]
    pub fn level(self, k: usize) -> Spr {
        Spr { x: self.x + k as f32 * (self.w + 2.0), ..self }
    }
}

/// Shelf-packed sprite sheet (one offscreen image) with a 1 px transparent border
/// around every cell. Layout: `begin` -> `alloc`/`alloc_levels` -> `create`, then
/// `paint` each cell once. Per frame: collect quads (`at`/`quad`) and `draw` them
/// in one call. Rebuild the layout on resize.
#[derive(Default)]
pub struct Atlas {
    img: Option<ImageId>,
    size: (u32, u32),
    maxw: u32,
    cx: u32,
    cy: u32,
    row: u32,
}
impl Atlas {
    /// start a new layout `maxw` pixels wide (call `create` after the allocations)
    pub fn begin(&mut self, maxw: u32) {
        self.maxw = maxw.max(64);
        self.cx = 0;
        self.cy = 0;
        self.row = 0;
    }
    /// reserve a `w` x `h` cell
    pub fn alloc(&mut self, w: f32, h: f32) -> Spr {
        let (aw, ah) = (w.ceil().max(1.0) as u32 + 2, h.ceil().max(1.0) as u32 + 2);
        if self.cx + aw > self.maxw && self.cx > 0 {
            self.cx = 0;
            self.cy += self.row;
            self.row = 0;
        }
        let cell = Spr { x: self.cx as f32 + 1.0, y: self.cy as f32 + 1.0, w: (aw - 2) as f32, h: (ah - 2) as f32 };
        self.cx += aw;
        self.row = self.row.max(ah);
        cell
    }
    /// `n` cells of the same size in one row (see `Spr::level`)
    pub fn alloc_levels(&mut self, w: f32, h: f32, n: usize) -> Spr {
        let aw = w.ceil().max(1.0) as u32 + 2;
        let first = self.alloc(w, h);
        // the rest of the row: reserve it as one block right after the first cell
        if n > 1 {
            let rest = aw * (n as u32 - 1);
            if self.cx + rest > self.maxw {
                // does not fit: restart on a new shelf with all n cells
                self.cx = 0;
                self.cy += self.row;
                self.row = 0;
                let first = self.alloc(w, h);
                self.cx += rest;
                return first;
            }
            self.cx += rest;
        }
        first
    }
    /// create (or recreate) the image for the current layout, fully transparent
    pub fn create(&mut self, c: &mut Cv) {
        if let Some(id) = self.img.take() {
            c.delete_image(id);
        }
        let (w, h) = (self.maxw, (self.cy + self.row).max(1));
        let id = c
            .create_image_empty(w as usize, h as usize, PixelFormat::Rgba8, ImageFlags::FLIP_Y | ImageFlags::PREMULTIPLIED)
            .expect("atlas image");
        c.set_render_target(RenderTarget::Image(id));
        c.clear_rect(0, 0, w, h, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
        c.set_render_target(RenderTarget::Screen);
        self.img = Some(id);
        self.size = (w, h);
    }
    /// paint into `cell` (local coordinates: cell top-left = 0, 0); `clear` wipes it first
    pub fn paint(&self, c: &mut Cv, cell: Spr, clear: bool, f: impl FnOnce(&mut Cv)) {
        let Some(id) = self.img else { return };
        c.set_render_target(RenderTarget::Image(id));
        if clear {
            c.clear_rect(cell.x as u32 - 1, cell.y as u32 - 1, cell.w as u32 + 2, cell.h as u32 + 2, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
        }
        c.save();
        c.reset_transform();
        c.reset_scissor();
        c.translate(cell.x, cell.y);
        f(c);
        c.restore();
        c.set_render_target(RenderTarget::Screen);
    }
    /// screen rect (x0, y0)-(x1, y1) showing `cell` (x1 < x0 mirrors)
    pub fn quad(&self, cell: Spr, x0: f32, y0: f32, x1: f32, y1: f32) -> Quad {
        let (iw, ih) = (self.size.0 as f32, self.size.1 as f32);
        let (mut s0, mut s1) = (cell.x / iw, (cell.x + cell.w) / iw);
        let (mut x0, mut x1) = (x0, x1);
        // keep the winding (back faces are culled): mirror through the texture coords
        if x1 < x0 {
            std::mem::swap(&mut x0, &mut x1);
            std::mem::swap(&mut s0, &mut s1);
        }
        // render-target images are stored bottom-up
        Quad { x0, y0, x1, y1, s0, t0: 1.0 - cell.y / ih, s1, t1: 1.0 - (cell.y + cell.h) / ih }
    }
    /// `cell` 1:1 with its top-left at (x, y) (use whole pixels for a crisp copy)
    pub fn at(&self, cell: Spr, x: f32, y: f32) -> Quad {
        self.quad(cell, x, y, x + cell.w, y + cell.h)
    }
    /// One draw for all `quads` (femtovg `draw_glyph_commands`): `color` = cells keep
    /// their colours, drawn with `col`'s alpha; otherwise cells are alpha masks
    /// tinted with `col`. One call per distinct tint.
    pub fn draw(&self, c: &mut Cv, quads: Vec<Quad>, color: bool, col: Color) {
        let Some(id) = self.img else { return };
        if quads.is_empty() {
            return;
        }
        let cmd = vec![DrawCommand { image_id: id, quads }];
        let gc = if color {
            GlyphDrawCommands { alpha_glyphs: vec![], color_glyphs: cmd }
        } else {
            GlyphDrawCommands { alpha_glyphs: cmd, color_glyphs: vec![] }
        };
        c.draw_glyph_commands(gc, &Paint::color(col));
    }
}

/// Level index for `a` in 0..=amax with `n` levels (cell k holds alpha amax*(k+1)/n);
/// None when it rounds to nothing (skip the item).
pub fn level(a: f32, amax: f32, n: usize) -> Option<usize> {
    let k = (a / amax * n as f32).round() as isize;
    if k <= 0 {
        None
    } else {
        Some((k as usize).min(n) - 1)
    }
}

/// Like [`Cache`](super::util::Cache) but sized to a bounding box instead of the
/// whole screen (less memory, cheaper blit). Paint in screen coordinates.
#[derive(Default)]
pub struct BoxCache {
    img: Option<ImageId>,
    rect: (i32, i32, u32, u32),
    stale: bool,
}
impl BoxCache {
    /// repaint on the next `draw` (call on resize)
    pub fn invalidate(&mut self) {
        self.stale = true;
    }
    /// `(x0, y0, x1, y1)` screen box (rounded out to whole pixels); `paint` runs only when stale
    pub fn draw(&mut self, c: &mut Cv, bx: (f32, f32, f32, f32), paint: impl FnOnce(&mut Cv)) {
        let (cw, ch) = (c.width() as i32, c.height() as i32);
        let x0 = (bx.0.floor() as i32).clamp(0, cw);
        let y0 = (bx.1.floor() as i32).clamp(0, ch);
        let x1 = (bx.2.ceil() as i32).clamp(0, cw);
        let y1 = (bx.3.ceil() as i32).clamp(0, ch);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let rect = (x0, y0, (x1 - x0) as u32, (y1 - y0) as u32);
        if self.img.is_none() || self.rect != rect || self.stale {
            if let Some(id) = self.img.take() {
                c.delete_image(id);
            }
            let id = c
                .create_image_empty(rect.2 as usize, rect.3 as usize, PixelFormat::Rgba8, ImageFlags::FLIP_Y | ImageFlags::PREMULTIPLIED)
                .expect("box cache image");
            c.set_render_target(RenderTarget::Image(id));
            c.clear_rect(0, 0, rect.2, rect.3, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
            c.save();
            c.reset_transform();
            c.reset_scissor();
            c.translate(-x0 as f32, -y0 as f32);
            paint(c);
            c.restore();
            c.set_render_target(RenderTarget::Screen);
            self.img = Some(id);
            self.rect = rect;
            self.stale = false;
        }
        let id = self.img.unwrap();
        let (x, y, w, h) = (x0 as f32, y0 as f32, rect.2 as f32, rect.3 as f32);
        let mut p = Path::new();
        p.rect(x, y, w, h);
        let mut pt = Paint::image(id, x, y, w, h, 0.0, 1.0);
        pt.set_anti_alias(false);
        c.fill_path(&p, &pt);
    }
}

/// White soft round puff filling a `d` x `d` cell: radial stops `(offset, alpha)`,
/// alpha scaled by `k`. Bake into level cells, draw tinted with `Atlas::draw`.
pub fn paint_puff(c: &mut Cv, d: f32, stops: &[(f32, f32)], k: f32) {
    let r = d / 2.0;
    let mut p = Path::new();
    p.rect(0.0, 0.0, d, d);
    let st: Vec<(f32, Color)> = stops.iter().map(|&(o, a)| (o, Color::rgbaf(1.0, 1.0, 1.0, a * k))).collect();
    c.fill_path(&p, &Paint::radial_gradient_stops(r, r, 0.0, r, st));
}
