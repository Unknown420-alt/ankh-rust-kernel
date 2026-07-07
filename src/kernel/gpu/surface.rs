//! Surface — clip-aware, offset-aware drawing surface
//!
//! Wraps a `Framebuffer` with an optional clip rectangle and origin
//! translation so that widgets and UI elements can draw in local
//! coordinates without manual bounds checking. All pixel operations
//! are automatically clipped and translated.
//!
//! # Example
//! ```ignore
//! let mut surf = Surface::new(&mut fb);
//! surf.fill_rect(10, 10, 100, 50, Color::ANKH_BLUE);
//! // Create sub-surfaces directly from the framebuffer:
//! let mut child = Surface::with_clip_and_origin(&mut fb, Rect::new(10.0, 10.0, 80.0, 30.0), 10, 10);
//! child.fill_rect(0, 0, 80, 30, Color::RED); // draws at fb (20,20, 80,30)
//! ```

use super::color::Color;
use super::draw::Rect;
use super::framebuffer::Framebuffer;

/// A clip- and offset-aware drawing surface backed by a framebuffer.
pub struct Surface<'a> {
    fb: &'a mut Framebuffer,
    /// Clip rectangle in framebuffer-absolute coordinates.
    clip_x: u32,
    clip_y: u32,
    clip_w: u32,
    clip_h: u32,
    /// Origin offset: local coordinates are translated by (ox, oy) before
    /// being mapped to the framebuffer.
    ox: i32,
    oy: i32,
}

impl<'a> Surface<'a> {
    /// Create a new surface wrapping the full framebuffer with no offset.
    /// Clip is set to the full framebuffer dimensions.
    pub fn new(fb: &'a mut Framebuffer) -> Self {
        let clip_w = fb.width;
        let clip_h = fb.height;
        Surface {
            fb,
            clip_x: 0,
            clip_y: 0,
            clip_w,
            clip_h,
            ox: 0,
            oy: 0,
        }
    }

    /// Create a surface with explicit clip rect and origin.
    pub fn with_clip_and_origin(
        fb: &'a mut Framebuffer,
        clip: Rect,
        origin_x: i32,
        origin_y: i32,
    ) -> Self {
        Surface {
            fb,
            clip_x: clip.x as u32,
            clip_y: clip.y as u32,
            clip_w: clip.w as u32,
            clip_h: clip.h as u32,
            ox: origin_x,
            oy: origin_y,
        }
    }

    // ── Accessors ──────────────────────────────────────────────────

    pub fn width(&self) -> u32 {
        self.clip_w
    }

    pub fn height(&self) -> u32 {
        self.clip_h
    }

    pub fn clip_rect(&self) -> Rect {
        Rect::new(self.clip_x as f32, self.clip_y as f32, self.clip_w as f32, self.clip_h as f32)
    }

    pub fn origin(&self) -> (i32, i32) {
        (self.ox, self.oy)
    }

    /// Borrow the inner framebuffer (bypasses clip/origin).
    /// Use sparingly — prefer Surface methods for normal drawing.
    pub fn framebuffer(&mut self) -> &mut Framebuffer {
        self.fb
    }

    // ── Clip management ────────────────────────────────────────────

    /// Set the clip rectangle in framebuffer-absolute coordinates.
    /// This can be used to restrict drawing to a sub-region.
    pub fn set_clip(&mut self, x: u32, y: u32, w: u32, h: u32) {
        // Intersect with current clip + fb bounds
        let max_x = (self.clip_x + self.clip_w).min(self.fb.width);
        let max_y = (self.clip_y + self.clip_h).min(self.fb.height);
        let nx = self.clip_x.max(x);
        let ny = self.clip_y.max(y);
        self.clip_x = nx;
        self.clip_y = ny;
        self.clip_w = (max_x - nx).min(w);
        self.clip_h = (max_y - ny).min(h);
    }

    /// Reset clip to full framebuffer (minus origin offset bounds).
    pub fn reset_clip(&mut self) {
        self.clip_x = 0;
        self.clip_y = 0;
        self.clip_w = self.fb.width;
        self.clip_h = self.fb.height;
    }

    // ── Coordinate helpers ─────────────────────────────────────────

    /// Convert local (x, y) to framebuffer-absolute coordinates.
    /// Returns `None` if the point is outside the clip rect.
    #[inline]
    fn to_abs(&self, local_x: i32, local_y: i32) -> Option<(u32, u32)> {
        let abs_x = local_x + self.ox;
        let abs_y = local_y + self.oy;
        if abs_x < self.clip_x as i32
            || abs_y < self.clip_y as i32
            || abs_x >= (self.clip_x + self.clip_w) as i32
            || abs_y >= (self.clip_y + self.clip_h) as i32
        {
            return None;
        }
        Some((abs_x as u32, abs_y as u32))
    }

    /// Clip a rectangle (local coords) to the clip rect, returning the
    /// clamped absolute rect, or None if entirely outside.
    fn clip_region(&self, local_x: i32, local_y: i32, local_w: i32, local_h: i32) -> Option<(i32, i32, i32, i32)> {
        let abs_x = local_x + self.ox;
        let abs_y = local_y + self.oy;
        let abs_x2 = (local_x + local_w) + self.ox;
        let abs_y2 = (local_y + local_h) + self.oy;

        let c_x = self.clip_x as i32;
        let c_y = self.clip_y as i32;
        let c_x2 = (self.clip_x + self.clip_w) as i32;
        let c_y2 = (self.clip_y + self.clip_h) as i32;

        let r_x = abs_x.max(c_x);
        let r_y = abs_y.max(c_y);
        let r_x2 = abs_x2.min(c_x2);
        let r_y2 = abs_y2.min(c_y2);

        if r_x >= r_x2 || r_y >= r_y2 {
            return None;
        }
        Some((r_x, r_y, r_x2 - r_x, r_y2 - r_y))
    }

    // ── Pixel operations ───────────────────────────────────────────

    /// Set a pixel at local (x, y).
    #[inline]
    pub fn set_pixel(&mut self, x: i32, y: i32, color: Color) {
        if let Some((ax, ay)) = self.to_abs(x, y) {
            unsafe { self.fb.set_pixel(ax, ay, color); }
        }
    }

    /// Get the pixel at local (x, y).
    #[inline]
    pub fn get_pixel(&self, x: i32, y: i32) -> Color {
        if let Some((ax, ay)) = self.to_abs(x, y) {
            unsafe { self.fb.get_pixel(ax, ay) }
        } else {
            Color::TRANSPARENT
        }
    }

    // ── Rectangle operations ───────────────────────────────────────

    /// Fill a rectangle at (x, y) with size (w, h) in local coordinates.
    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color) {
        if let Some((rx, ry, rw, rh)) = self.clip_region(x, y, w, h) {
            self.fb.fill_rect(rx as u32, ry as u32, rw as u32, rh as u32, color);
        }
    }

    /// Fill a rounded rectangle.
    pub fn fill_rounded_rect(&mut self, x: i32, y: i32, w: i32, h: i32, radius: f32, color: Color) {
        // We draw the rounded rect in local coords, clipped by our clip rect.
        // Delegate to the draw function on a sub-framebuffer if needed,
        // but for correctness with clipping we iterate per-pixel and call through our clip.
        if radius <= 0.0 {
            return self.fill_rect(x, y, w, h, color);
        }
        let r2 = radius * radius;
        let x_end = x + w;
        let y_end = y + h;
        for py in y..y_end {
            for px in x..x_end {
                let dx = if px as f32 <= x as f32 + radius {
                    x as f32 + radius - px as f32
                } else if px as f32 >= x as f32 + w as f32 - radius {
                    px as f32 - (x as f32 + w as f32 - radius)
                } else {
                    0.0
                };
                let dy = if py as f32 <= y as f32 + radius {
                    y as f32 + radius - py as f32
                } else if py as f32 >= y as f32 + h as f32 - radius {
                    py as f32 - (y as f32 + h as f32 - radius)
                } else {
                    0.0
                };
                if dx == 0.0 && dy == 0.0 || dx * dx + dy * dy <= r2 {
                    self.set_pixel(px, py, color);
                }
            }
        }
    }

    /// Stroke (outline) a rectangle with 1-pixel border.
    pub fn stroke_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color) {
        if w <= 0 || h <= 0 { return; }
        // Top edge
        self.hline(x, y, w, color);
        // Bottom edge
        if h > 1 {
            self.hline(x, y + h - 1, w, color);
        }
        // Left edge
        self.vline(x, y, h, color);
        // Right edge
        if w > 1 {
            self.vline(x + w - 1, y, h, color);
        }
    }

    // ── Line operations ────────────────────────────────────────────

    /// Draw a horizontal line at (x, y) for `len` pixels.
    pub fn hline(&mut self, x: i32, y: i32, len: i32, color: Color) {
        if len <= 0 { return; }
        let abs_y = y + self.oy;
        if abs_y < self.clip_y as i32 || abs_y >= (self.clip_y + self.clip_h) as i32 {
            return;
        }
        let abs_x0 = x + self.ox;
        let abs_x1 = abs_x0 + len;
        let c_x = self.clip_x as i32;
        let c_x2 = (self.clip_x + self.clip_w) as i32;
        let start = abs_x0.max(c_x) as u32;
        let end = abs_x1.min(c_x2) as u32;
        for px in start..end {
            unsafe { self.fb.set_pixel(px, abs_y as u32, color); }
        }
    }

    /// Draw a vertical line at (x, y) for `len` pixels.
    pub fn vline(&mut self, x: i32, y: i32, len: i32, color: Color) {
        if len <= 0 { return; }
        let abs_x = x + self.ox;
        if abs_x < self.clip_x as i32 || abs_x >= (self.clip_x + self.clip_w) as i32 {
            return;
        }
        let abs_y0 = y + self.oy;
        let abs_y1 = abs_y0 + len;
        let c_y = self.clip_y as i32;
        let c_y2 = (self.clip_y + self.clip_h) as i32;
        let start = abs_y0.max(c_y) as u32;
        let end = abs_y1.min(c_y2) as u32;
        for py in start..end {
            unsafe { self.fb.set_pixel(abs_x as u32, py, color); }
        }
    }

    // ── Blending / blit ────────────────────────────────────────────

    /// Alpha-blend a rectangle from a color buffer.
    pub fn blend_rect(&mut self, x: i32, y: i32, w: i32, h: i32, src: &[Color]) {
        if let Some((rx, ry, rw, rh)) = self.clip_region(x, y, w, h) {
            let src_w = w as u32;
            let src_off_x = (rx as u32).saturating_sub((x + self.ox) as u32);
            let src_off_y = (ry as u32).saturating_sub((y + self.oy) as u32);
            let mut adjusted = [Color::TRANSPARENT; 2048];
            let count = (rw * rh) as usize;
            if count > adjusted.len() { return; }
            for row in 0..rh as u32 {
                for col in 0..rw as u32 {
                    let si = ((src_off_y + row) * src_w + (src_off_x + col)) as usize;
                    adjusted[(row * rw as u32 + col) as usize] = if si < src.len() { src[si] } else { Color::TRANSPARENT };
                }
            }
            self.fb.blend_rect(rx as u32, ry as u32, rw as u32, rh as u32, &adjusted[..count]);
        }
    }

    /// Copy pixels from another surface's framebuffer region.
    /// Uses the source surface's absolute coordinates, clipped to this surface.
    pub fn blit_from(&mut self, src: &Framebuffer, sx: u32, sy: u32, w: u32, h: u32, dx: i32, dy: i32) {
        if let Some((rdx, rdy, rw, rh)) = self.clip_region(dx, dy, w as i32, h as i32) {
            let src_off_x = (rdx - (dx + self.ox)) as u32;
            let src_off_y = (rdy - (dy + self.oy)) as u32;
            src.blit_to(self.fb, sx + src_off_x, sy + src_off_y, rw as u32, rh as u32, rdx as u32, rdy as u32);
        }
    }

    // ── Clear ──────────────────────────────────────────────────────

    /// Fill the entire surface area with a color.
    pub fn clear(&mut self, color: Color) {
        self.fb.fill_rect(self.clip_x, self.clip_y, self.clip_w, self.clip_h, color);
    }
}
