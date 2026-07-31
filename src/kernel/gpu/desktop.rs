//! Desktop — Ratatui-inspired bordered panels and clean layout
use super::color::Color;
use super::font;
use super::theme;

const GW: u32 = font::GLYPH_W;
const GH: u32 = font::GLYPH_H;

/// Render a bordered block with title
pub fn draw_block(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, w: u32, h: u32, title: &str, focused: bool) -> (u32, u32) {
    let bc = if focused { theme::BORDER_FOCUS } else { theme::BORDER };

    // Fill background
    fill(fb, stride, bpp, x, y, w, h, theme::BG);

    // Border — top
    fill(fb, stride, bpp, x, y, w, 1, bc);
    // Border — bottom
    fill(fb, stride, bpp, x, y + h - 1, w, 1, bc);
    // Border — left
    fill(fb, stride, bpp, x, y, 1, h, bc);
    // Border — right
    fill(fb, stride, bpp, x + w - 1, y, 1, h, bc);

    // Title on top border
    if !title.is_empty() {
        let title_y = y;
        let title_x = x + 2;
        // Background for title
        let title_text_w = title.len() as u32 * GW + 2;
        fill(fb, stride, bpp, title_x - 1, title_y, title_text_w + 2, 1, theme::BG);
        for (i, &ch) in title.as_bytes().iter().enumerate() {
            draw_ch(fb, stride, bpp, title_x + 1 + i as u32 * GW, title_y, ch, if focused { theme::BORDER_FOCUS } else { theme::FG });
        }
    }

    // Content area starts inside borders
    (x + 2, y + 1)
}

/// Render a horizontal line separator
pub fn draw_hline(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, w: u32) {
    for dx in 0..w {
        px(fb, stride, bpp, x + dx, y, theme::BORDER);
    }
}

/// Draw text in a block at position
pub fn draw_text(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, text: &str, color: Color) {
    for (i, &ch) in text.as_bytes().iter().enumerate() {
        draw_ch(fb, stride, bpp, x + i as u32 * GW, y, ch, color);
    }
}

/// Draw centered text
pub fn draw_centered(fb: usize, stride: u32, bpp: u32, y: u32, w: u32, text: &str, color: Color) {
    let text_w = text.len() as u32 * GW;
    let x = (w - text_w) / 2;
    draw_text(fb, stride, bpp, x, y, text, color);
}

/// Fill the full screen with background
pub fn clear(fb: usize, stride: u32, bpp: u32, w: u32, h: u32) {
    fill(fb, stride, bpp, 0, 0, w, h, theme::BG);
}

pub fn fill(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, w: u32, h: u32, c: Color) {
    let fb_w = unsafe { super::display::FB_WIDTH };
    let fb_h = unsafe { super::display::FB_HEIGHT };
    let fb_size = fb_h as usize * stride as usize;
    for dy in 0..h {
        let py = y + dy;
        if py >= fb_h { continue; }
        for dx in 0..w {
            let px = x + dx;
            if px >= fb_w { continue; }
            let off = py as usize * stride as usize + px as usize * bpp as usize;
            if off + bpp as usize > fb_size { continue; }
            unsafe {
                core::ptr::write_volatile((fb + off) as *mut u8, c.b);
                core::ptr::write_volatile((fb + off + 1) as *mut u8, c.g);
                core::ptr::write_volatile((fb + off + 2) as *mut u8, c.r);
                if bpp >= 4 { core::ptr::write_volatile((fb + off + 3) as *mut u8, 0xFF); }
            }
        }
    }
}

pub fn draw_ch(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, ch: u8, c: Color) {
    let glyph = &font::FONT_8X16[(ch as usize) & 127];
    for row in 0..GH {
        let bits = glyph[row as usize];
        if bits == 0 { continue; }
        for bit in 0..8u32 {
            if bits & (0x80 >> bit) != 0 {
                px(fb, stride, bpp, x + bit, y + row, c);
            }
        }
    }
}

pub fn px(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, c: Color) {
    let fb_w = unsafe { super::display::FB_WIDTH };
    let fb_h = unsafe { super::display::FB_HEIGHT };
    if x >= fb_w || y >= fb_h { return; }
    let off = y as usize * stride as usize + x as usize * bpp as usize;
    let fb_size = fb_h as usize * stride as usize;
    if off + bpp as usize > fb_size { return; }
    unsafe {
        core::ptr::write_volatile((fb + off) as *mut u8, c.b);
        core::ptr::write_volatile((fb + off + 1) as *mut u8, c.g);
        core::ptr::write_volatile((fb + off + 2) as *mut u8, c.r);
        if bpp >= 4 { core::ptr::write_volatile((fb + off + 3) as *mut u8, 0xFF); }
    }
}

/// Draw text with custom glyph dimensions (for zoom)
pub fn draw_text_scaled(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, text: &str, color: Color, gw: u32, gh: u32) {
    for (i, &ch) in text.as_bytes().iter().enumerate() {
        draw_ch_scaled(fb, stride, bpp, x + i as u32 * gw, y, ch, color, gw, gh);
    }
}

/// Draw a single character scaled to gw x gh (from 8x16 source)
pub fn draw_ch_scaled(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, ch: u8, c: Color, gw: u32, gh: u32) {
    let glyph = &font::FONT_8X16[(ch as usize) & 127];
    let fb_w = unsafe { super::display::FB_WIDTH };
    let fb_h = unsafe { super::display::FB_HEIGHT };
    let fb_size = fb_h as usize * stride as usize;
    for row in 0..gh {
        let src_row = ((row as u32 * 16 / gh) as usize).min(15);
        let bits = glyph[src_row];
        if bits == 0 { continue; }
        for col in 0..gw {
            let src_bit = (col * 8 / gw) as u32;
            if bits & (0x80 >> src_bit) != 0 {
                let px = x + col;
                let py = y + row;
                if px < fb_w && py < fb_h {
                    let off = py as usize * stride as usize + px as usize * bpp as usize;
                    if off + bpp as usize <= fb_size {
                        unsafe {
                            core::ptr::write_volatile((fb + off) as *mut u8, c.b);
                            core::ptr::write_volatile((fb + off + 1) as *mut u8, c.g);
                            core::ptr::write_volatile((fb + off + 2) as *mut u8, c.r);
                            if bpp >= 4 { core::ptr::write_volatile((fb + off + 3) as *mut u8, 0xFF); }
                        }
                    }
                }
            }
        }
    }
}

pub fn draw_taskbar_tab(_fb: usize, _stride: u32, _bpp: u32, _w: u32, _h: u32, _label: &str, _active: bool) {}

pub fn draw_window_frame(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, w: u32, h: u32, title: &str, focused: bool) -> (u32, u32, u32, u32) {
    let (cx, cy) = draw_block(fb, stride, bpp, x, y, w, h, title, focused);
    (cx, cy, w - 4, h - 2)
}
