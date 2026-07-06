//! Desktop — clean minimal dark interface, no clutter
use super::color::Color;
use super::font;
use super::theme;

pub fn render_desktop(fb: usize, w: u32, h: u32, stride: u32, bpp: u32) {
    if fb == 0 || w == 0 { return; }

    // Solid dark background
    fill(fb, stride, bpp, 0, 0, w, h, theme::BG);

    // Subtle thin lines top and bottom
    fill(fb, stride, bpp, 0, 0, w, 1, theme::LINE);
    fill(fb, stride, bpp, 0, h - 1, w, 1, theme::LINE);
}

pub fn draw_taskbar_tab(_fb: usize, _stride: u32, _bpp: u32, _w: u32, _h: u32, _label: &str, _active: bool) {}

pub fn draw_window_frame(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, w: u32, h: u32, _title: &str, _focused: bool) -> (u32, u32, u32, u32) {
    // Minimal: just a 1px border and dark fill
    fill(fb, stride, bpp, x, y, w, h, theme::INPUT_BG);
    fill(fb, stride, bpp, x, y, w, 1, theme::LINE);
    fill(fb, stride, bpp, x, y + h - 1, w, 1, theme::LINE);
    fill(fb, stride, bpp, x, y, 1, h, theme::LINE);
    fill(fb, stride, bpp, x + w - 1, y, 1, h, theme::LINE);
    (x + 1, y + 1, w - 2, h - 2)
}

pub fn fill(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, w: u32, h: u32, c: Color) {
    for dy in 0..h {
        for dx in 0..w {
            let off = ((y + dy) as usize * stride as usize + (x + dx) as usize * bpp as usize) as usize;
            unsafe {
                core::ptr::write_volatile((fb + off) as *mut u8, c.b);
                core::ptr::write_volatile((fb + off + 1) as *mut u8, c.g);
                core::ptr::write_volatile((fb + off + 2) as *mut u8, c.r);
                if bpp >= 4 { core::ptr::write_volatile((fb + off + 3) as *mut u8, 0xFF); }
            }
        }
    }
}
