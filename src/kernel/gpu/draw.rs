//! Drawing primitives — rect, line, text placeholder

use super::color::Color;
use super::framebuffer::Framebuffer;

/// Axis-aligned rectangle
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }

    pub fn intersects(&self, other: &Rect) -> bool {
        self.x < other.x + other.w && self.x + self.w > other.x &&
        self.y < other.y + other.h && self.y + self.h > other.y
    }
}

/// Draw a filled rectangle with optional rounded corners (radius=0 for sharp).
pub fn fill_rounded_rect(fb: &mut Framebuffer, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
    if radius <= 0.0 {
        fb.fill_rect(x as u32, y as u32, w as u32, h as u32, color);
        return;
    }

    let r2 = radius * radius;
    for py in y as u32..(y + h) as u32 {
        for px in x as u32..(x + w) as u32 {
            let px_f = px as f32;
            let py_f = py as f32;
            let dx = if px_f <= x + radius {
                x + radius - px_f
            } else if px_f >= x + w - radius {
                px_f - (x + w - radius)
            } else {
                0.0
            };
            let dy = if py_f <= y + radius {
                y + radius - py_f
            } else if py_f >= y + h - radius {
                py_f - (y + h - radius)
            } else {
                0.0
            };

            if dx == 0.0 && dy == 0.0 {
                // Inside rect, outside all corners — always fill
                unsafe { fb.set_pixel(px, py, color); }
            } else if dx * dx + dy * dy <= r2 {
                // Inside corner radius — fill
                unsafe { fb.set_pixel(px, py, color); }
            }
        }
    }
}

/// Draw a 1-pixel outline rectangle.
pub fn stroke_rect(fb: &mut Framebuffer, x: f32, y: f32, w: f32, h: f32, color: Color) {
    let x0 = x as u32;
    let y0 = y as u32;
    let x1 = (x + w - 1.0) as u32;
    let y1 = (y + h - 1.0) as u32;
    for px in x0..=x1 {
        unsafe { fb.set_pixel(px, y0, color); }
        unsafe { fb.set_pixel(px, y1, color); }
    }
    for py in y0 + 1..y1 {
        unsafe { fb.set_pixel(x0, py, color); }
        unsafe { fb.set_pixel(x1, py, color); }
    }
}

/// Draw a horizontal line.
pub fn hline(fb: &mut Framebuffer, x: f32, y: f32, w: f32, color: Color) {
    for px in x as u32..(x + w) as u32 {
        unsafe { fb.set_pixel(px, y as u32, color); }
    }
}

/// Draw a vertical line.
pub fn vline(fb: &mut Framebuffer, x: f32, y: f32, h: f32, color: Color) {
    for py in y as u32..(y + h) as u32 {
        unsafe { fb.set_pixel(x as u32, py, color); }
    }
}

/// Simple 1-bit bitmap blit. Each byte in `bitmap` represents 8 pixels (MSB first).
pub fn blit_bitmap(fb: &mut Framebuffer, x: u32, y: u32, bitmap: &[u8], w: u32, color: Color) {
    for (row_idx, row) in bitmap.iter().enumerate() {
        for bit in 0..8u32 {
            if row & (0x80 >> bit) != 0 {
                let px = x + bit;
                let py = y + row_idx as u32;
                if px < fb.width && py < fb.height {
                    unsafe { fb.set_pixel(px, py, color); }
                }
            }
        }
    }
}
