//! Linear framebuffer abstraction
//!
//! Wraps a raw framebuffer pointer with width/height/stride/format
//! and provides safe pixel-level access. Works with any linear
//! framebuffer — UEFI GOP, QEMU VGA, or pre-mapped memory.

use super::color::Color;

/// Pixel format of the framebuffer
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    Rgb888,    // 3 bytes: R G B
    Bgr888,    // 3 bytes: B G R
    Rgba8888,  // 4 bytes: R G B A
    Bgra8888,  // 4 bytes: B G R A
}

/// A linear framebuffer backed by mapped memory.
pub struct Framebuffer {
    /// Raw pointer to the pixel data
    pub base: *mut u8,
    /// Width in pixels
    pub width: u32,
    /// Height in pixels
    pub height: u32,
    /// Bytes per scanline (may be wider than width*bpp due to alignment)
    pub stride: u32,
    /// Bytes per pixel (3 or 4)
    pub bpp: u32,
    /// Pixel format
    pub format: PixelFormat,
}

impl Framebuffer {
    /// Create a framebuffer from a raw pointer and mode info.
    ///
    /// # Safety
    /// `base` must point to valid memory of at least `height * stride` bytes.
    pub unsafe fn new(
        base: *mut u8,
        width: u32,
        height: u32,
        stride: u32,
        format: PixelFormat,
    ) -> Self {
        let bpp = match format {
            PixelFormat::Rgb888 | PixelFormat::Bgr888 => 3,
            PixelFormat::Rgba8888 | PixelFormat::Bgra8888 => 4,
        };
        Framebuffer { base, width, height, stride, bpp, format }
    }

    /// Write a single pixel at (x, y).
    #[inline]
    pub unsafe fn set_pixel(&mut self, x: u32, y: u32, color: Color) {
        if x >= self.width || y >= self.height { return; }
        let offset = (y * self.stride + x * self.bpp) as usize;
        match self.format {
            PixelFormat::Bgra8888 => {
                let p = self.base.add(offset) as *mut u32;
                core::ptr::write_volatile(p, color.to_bgra());
            }
            PixelFormat::Rgb888 => {
                let p = self.base.add(offset);
                core::ptr::write_volatile(p, color.r);
                core::ptr::write_volatile(p.add(1), color.g);
                core::ptr::write_volatile(p.add(2), color.b);
            }
            PixelFormat::Rgba8888 => {
                let p = self.base.add(offset) as *mut u32;
                core::ptr::write_volatile(p, color.to_rgba());
            }
            PixelFormat::Bgra8888 => {
                let p = self.base.add(offset) as *mut u32;
                core::ptr::write_volatile(p, color.to_bgra());
            }
            PixelFormat::Bgr888 => {
                let p = self.base.add(offset);
                core::ptr::write_volatile(p, color.b);
                core::ptr::write_volatile(p.add(1), color.g);
                core::ptr::write_volatile(p.add(2), color.r);
            }
        }
    }

    /// Read a pixel at (x, y).
    #[inline]
    pub unsafe fn get_pixel(&self, x: u32, y: u32) -> Color {
        if x >= self.width || y >= self.height { return Color::TRANSPARENT; }
        let offset = (y * self.stride + x * self.bpp) as usize;
        match self.format {
            PixelFormat::Bgra8888 => {
                Color::from_u32(core::ptr::read_volatile(self.base.add(offset) as *const u32))
            }
            PixelFormat::Rgb888 => {
                let r = core::ptr::read_volatile(self.base.add(offset));
                let g = core::ptr::read_volatile(self.base.add(offset + 1));
                let b = core::ptr::read_volatile(self.base.add(offset + 2));
                Color::rgb(r, g, b)
            }
            _ => Color::TRANSPARENT,
        }
    }

    /// Fill the entire framebuffer with a solid color.
    pub fn fill(&mut self, color: Color) {
        let pixel = match self.format {
            PixelFormat::Bgra8888 => color.to_bgra(),
            PixelFormat::Rgb888 | PixelFormat::Bgr888 => 0, // handled per-pixel
            PixelFormat::Rgba8888 => color.to_rgba(),
        };

        for y in 0..self.height {
            let row_offset = (y * self.stride) as usize;
            unsafe {
                match self.format {
                    PixelFormat::Rgb888 | PixelFormat::Bgr888 => {
                        for x in 0..self.width {
                            self.set_pixel(x, y, color);
                        }
                    }
                    _ => {
                        // Fast path: write 4 bytes at a time
                        let row = self.base.add(row_offset) as *mut u32;
                        let pixels = self.width as usize;
                        for x in 0..pixels {
                            core::ptr::write_volatile(row.add(x), pixel);
                        }
                    }
                }
            }
        }
    }

    /// Fill a rectangular region.
    pub fn fill_rect(&mut self, x: u32, y: u32, w: u32, h: u32, color: Color) {
        let x2 = x.min(self.width);
        let y2 = y.min(self.height);
        let w = w.min(self.width - x2);
        let h = h.min(self.height - y2);

        match self.format {
            PixelFormat::Bgra8888 => {
                let pixel = color.to_bgra();
                for row in y2..y2 + h {
                    let base = unsafe { self.base.add((row * self.stride + x2 * self.bpp) as usize) as *mut u32 };
                    for col in 0..w {
                        unsafe { core::ptr::write_volatile(base.add(col as usize), pixel); }
                    }
                }
            }
            _ => {
                for row in y2..y2 + h {
                    for col in x2..x2 + w {
                        unsafe { self.set_pixel(col, row, color); }
                    }
                }
            }
        }
    }

    /// Alpha-blend a rectangle from `src` onto this framebuffer.
    pub fn blend_rect(&mut self, x: u32, y: u32, w: u32, h: u32, src: &[Color]) {
        let x2 = x.min(self.width);
        let y2 = y.min(self.height);
        let w = w.min(self.width - x2);
        let h = h.min(self.height - y2);

        for row in 0..h {
            for col in 0..w {
                let src_px = src[(row * w + col) as usize];
                if src_px.a == 0 { continue; } // skip fully transparent
                let dst_px = unsafe { self.get_pixel(x2 + col, y2 + row) };
                let blended = Color::blend(dst_px, src_px);
                unsafe { self.set_pixel(x2 + col, y2 + row, blended); }
            }
        }
    }

    /// Copy a rectangular region from this framebuffer to another.
    pub fn blit_to(&self, dst: &mut Framebuffer, sx: u32, sy: u32, dw: u32, dh: u32, dx: u32, dy: u32) {
        for row in 0..dh {
            let src_off = ((sy + row) * self.stride + sx * self.bpp) as usize;
            let dst_off = ((dy + row) * dst.stride + dx * dst.bpp) as usize;
            let bytes = (dw * self.bpp) as usize;
            unsafe {
                core::ptr::copy_nonoverlapping(
                    self.base.add(src_off),
                    dst.base.add(dst_off),
                    bytes,
                );
            }
        }
    }

    /// Clear the entire framebuffer to black.
    pub fn clear(&mut self) {
        self.fill(Color::BLACK);
    }
}
