//! Double buffering — front/back buffer pair with dirty-rect present

use super::framebuffer::Framebuffer;
use super::dirty::DirtyTracker;
use super::draw::Rect;

/// Static back buffer (8MB — enough for 1920x1080x4 = 8,294,400 bytes)
static mut BACK_BUF: [u8; 8 * 1024 * 1024] = [0u8; 8 * 1024 * 1024];

/// A double-buffered display surface.
pub struct DoubleBuffer {
    front_base: *mut u8,
    width: u32,
    height: u32,
    stride: u32,
    bpp: u32,
    dirty: DirtyTracker,
}

impl DoubleBuffer {
    /// # Safety
    /// `front_base` must point to mapped framebuffer memory.
    pub unsafe fn new(front_base: *mut u8, width: u32, height: u32, stride: u32, bpp: u32) -> Self {
        let needed = (height * stride) as usize;
        let clear_len = needed.min(BACK_BUF.len());
        core::ptr::write_bytes(BACK_BUF.as_mut_ptr(), 0, clear_len);
        DoubleBuffer { front_base, width, height, stride, bpp, dirty: DirtyTracker::new() }
    }

    /// Get a back-buffer Framebuffer for rendering into.
    pub fn back_buffer(&mut self) -> Framebuffer {
        unsafe {
            Framebuffer::new(BACK_BUF.as_mut_ptr(), self.width, self.height, self.stride,
                super::framebuffer::PixelFormat::Bgra8888)
        }
    }

    /// Mark a region as changed.
    pub fn mark_dirty(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.dirty.mark(x, y, w, h);
    }

    pub fn mark_full(&mut self) {
        self.dirty.mark(0, 0, self.width as i32, self.height as i32);
    }

    /// Copy dirty regions from back buffer to front buffer.
    pub fn present(&mut self) -> usize {
        if self.dirty.is_empty() { return 0; }
        let mut regions = [Rect::new(0.0, 0.0, 0.0, 0.0); 256];
        let count = self.dirty.drain(&mut regions);

        for i in 0..count {
            let r = &regions[i];
            let x2 = (r.x as u32).min(self.width);
            let y2 = (r.y as u32).min(self.height);
            let w = (r.w as u32).min(self.width - x2);
            let h = (r.h as u32).min(self.height - y2);
            if w == 0 || h == 0 { continue; }

            for row in 0..h {
                let off = ((y2 + row) * self.stride + x2 * self.bpp) as usize;
                let bytes = (w * self.bpp) as usize;
                unsafe {
                    core::ptr::copy_nonoverlapping(
                        BACK_BUF.as_ptr().add(off),
                        self.front_base.add(off),
                        bytes,
                    );
                }
            }
        }
        count
    }

    pub fn clear(&mut self, color: u32) {
        unsafe {
            let n = (self.height * self.stride / 4) as usize;
            let p = BACK_BUF.as_mut_ptr() as *mut u32;
            for i in 0..n {
                core::ptr::write_volatile(p.add(i), color);
            }
        }
    }
}
