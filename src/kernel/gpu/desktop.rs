//! Desktop — wallpaper gradient, taskbar with start button, clock area
//!
//! Renders the full-screen desktop when VGA graphics mode is active.
//! Falls back to VGA text mode for test compatibility.

use super::color::Color;
use super::font;
use super::theme;

const TASKBAR_H: u32 = 36;

/// Draw the complete desktop to the VGA framebuffer.
pub fn render_desktop(fb_base: usize, w: u32, h: u32, stride: u32, bpp: u32) {
    if fb_base == 0 || w == 0 || h == 0 { return; }

    // === WALLPAPER: vertical gradient deep blue → dark purple ===
    for y in 0..h {
        let t = y as u32 * 255 / h;
        let r = (10 + t * 14 / 255) as u8;
        let g = (12 + t * 6 / 255) as u8;
        let b = (28 + t * 20 / 255) as u8;
        let color = Color::rgb(r, g, b);
        for x in 0..w {
            write_pixel(fb_base, stride, bpp, x, y, color);
        }
    }

    // === DECORATIVE ELEMENTS ===
    // Subtle grid lines
    for y in (0..h).step_by(64) {
        for x in 0..w {
            write_pixel(fb_base, stride, bpp, x, y, Color::rgb(20, 22, 40));
        }
    }
    for x in (0..w).step_by(64) {
        for y in 0..(h - TASKBAR_H) {
            write_pixel(fb_base, stride, bpp, x, y, Color::rgb(20, 22, 40));
        }
    }

    // === ANKH LOGO (center of screen) ===
    let logo_text = b"ANKH";
    let logo_w = logo_text.len() as u32 * font::GLYPH_W;
    let logo_h = font::GLYPH_H * 2;
    let logo_x = (w - logo_w * 2) / 2;
    let logo_y = (h - TASKBAR_H) / 2 - logo_h;

    // Glow circle behind logo
    let cx = logo_x + logo_w;
    let cy = logo_y + logo_h;
    let radius = 80u32;
    for dy in 0..radius * 2 {
        for dx in 0..radius * 2 {
            let px = logo_x + logo_w / 2 + dx;
            let py = logo_y + logo_h / 2 + dy;
            if px >= w || py >= h - TASKBAR_H { continue; }
            let ddx = dx as i32 - radius as i32;
            let ddy = dy as i32 - radius as i32;
            let dist = ((ddx * ddx + ddy * ddy) as u32).min(radius);
            let alpha = (radius - dist) * 40 / radius;
            if alpha > 0 {
                let base = read_pixel(fb_base, stride, bpp, px, py);
                let glow = Color::rgb(
                    (base.r + alpha as u8 / 2).min(255),
                    (base.g + alpha as u8 / 2).min(255),
                    (base.b + alpha as u8).min(255),
                );
                write_pixel(fb_base, stride, bpp, px, py, glow);
            }
        }
    }

    // Draw logo text (2x scale)
    for (i, &ch) in logo_text.iter().enumerate() {
        let idx = (ch as usize) & 127;
        let glyph = &font::FONT_8X16[idx];
        for gy in 0..font::GLYPH_H {
            let bits = glyph[gy as usize];
            if bits == 0 { continue; }
            for bit in 0..8u32 {
                if bits & (0x80 >> bit) != 0 {
                    for sy in 0..3u32 {
                        for sx in 0..3u32 {
                            let px = logo_x + i as u32 * font::GLYPH_W * 2 + bit * 2 + sx;
                            let py = logo_y + gy * 2 + sy;
                            if py < h - TASKBAR_H {
                                write_pixel(fb_base, stride, bpp, px, py, theme::LOGO_COLOR);
                            }
                        }
                    }
                }
            }
        }
    }

    // Subtitle
    let sub = b"Operating System";
    let sub_x = (w - sub.len() as u32 * font::GLYPH_W) / 2;
    let sub_y = logo_y + logo_h * 2 + 20;
    for (i, &ch) in sub.iter().enumerate() {
        draw_char(fb_base, stride, bpp, sub_x + i as u32 * font::GLYPH_W, sub_y, ch, Color::rgb(120, 140, 180));
    }

    // Version text
    let ver = b"v0.1.0 - Bare Metal Rust";
    let vx = (w - ver.len() as u32 * font::GLYPH_W) / 2;
    let vy = sub_y + 24;
    for (i, &ch) in ver.iter().enumerate() {
        draw_char(fb_base, stride, bpp, vx + i as u32 * font::GLYPH_W, vy, ch, Color::rgb(80, 90, 120));
    }

    // === TASKBAR ===
    let tb_y = h - TASKBAR_H;
    // Taskbar background
    for y in tb_y..h {
        for x in 0..w {
            write_pixel(fb_base, stride, bpp, x, y, theme::TASKBAR_BG);
        }
    }
    // Taskbar top border
    for x in 0..w {
        write_pixel(fb_base, stride, bpp, x, tb_y, theme::TASKBAR_BORDER);
    }

    // Start button
    let btn_w = 80u32;
    let btn_h = TASKBAR_H - 8;
    let btn_x = 4u32;
    let btn_y = tb_y + 4;
    fill_rect(fb_base, stride, bpp, btn_x, btn_y, btn_w, btn_h, theme::START_BTN_BG);
    // "ANKH" on button
    let btn_label = b"ANKH";
    for (i, &ch) in btn_label.iter().enumerate() {
        draw_char(fb_base, stride, bpp, btn_x + 10 + i as u32 * font::GLYPH_W, btn_y + 10, ch, theme::START_BTN_TEXT);
    }

    // Separator line after start button
    let sep_x = btn_x + btn_w + 4;
    for y in (tb_y + 6)..(tb_y + TASKBAR_H - 6) {
        write_pixel(fb_base, stride, bpp, sep_x, y, theme::TASKBAR_BORDER);
    }

    // System tray area (right side placeholder — clock area)
    let tray_w = 120u32;
    let tray_x = w - tray_w;
    for y in tb_y..h {
        for x in tray_x..w {
            write_pixel(fb_base, stride, bpp, x, y, Color::rgb(12, 14, 28));
        }
    }
    // Right border
    for y in tb_y..h {
        write_pixel(fb_base, stride, bpp, tray_x, y, theme::TASKBAR_BORDER);
    }
    // "QEMU" label in tray
    let tray_label = b"QEMU VGA";
    for (i, &ch) in tray_label.iter().enumerate() {
        draw_char(fb_base, stride, bpp, tray_x + 16 + i as u32 * font::GLYPH_W, tb_y + 12, ch, theme::TASKBAR_TEXT);
    }
}

/// Draw an active window indicator tab in the taskbar
pub fn draw_taskbar_tab(fb_base: usize, stride: u32, bpp: u32, w: u32, h: u32, label: &str, active: bool) {
    let tb_y = h - TASKBAR_H;
    let tab_x = 90u32;
    let tab_w = 140u32;
    let tab_h = TASKBAR_H - 8;
    let tab_y = tb_y + 4;
    let bg = if active { theme::TASKBAR_ACTIVE } else { theme::TASKBAR_HOVER };
    fill_rect(fb_base, stride, bpp, tab_x, tab_y, tab_w, tab_h, bg);
    let bytes = label.as_bytes();
    let text_x = tab_x + 8;
    for (i, &ch) in bytes.iter().enumerate() {
        if i as u32 * font::GLYPH_W + 8 >= tab_w { break; }
        draw_char(fb_base, stride, bpp, text_x + i as u32 * font::GLYPH_W, tab_y + 10, ch, Color::WHITE);
    }
}

/// Draw a window frame (title bar, border, close button) and return the content area bounds.
pub fn draw_window_frame(fb_base: usize, stride: u32, bpp: u32, x: u32, y: u32, w: u32, h: u32, title: &str, focused: bool) -> (u32, u32, u32, u32) {
    let title_h = 28u32;
    let border = if focused { theme::WIN_BORDER_ACTIVE } else { theme::WIN_BORDER };

    // Outer border
    fill_rect(fb_base, stride, bpp, x, y, w, 1, border);                    // top
    fill_rect(fb_base, stride, bpp, x, y + h - 1, w, 1, border);            // bottom
    fill_rect(fb_base, stride, bpp, x, y, 1, h, border);                     // left
    fill_rect(fb_base, stride, bpp, x + w - 1, y, 1, h, border);            // right

    // Title bar background
    let tb_bg = if focused { theme::WIN_TITLE_ACTIVE } else { theme::WIN_TITLE_BG };
    fill_rect(fb_base, stride, bpp, x + 1, y + 1, w - 2, title_h, tb_bg);

    // Title text
    let title_bytes = title.as_bytes();
    let title_text_h = font::GLYPH_H;
    let title_y = y + 1 + (title_h - title_text_h) / 2;
    for (i, &ch) in title_bytes.iter().enumerate() {
        if i as u32 * font::GLYPH_W + 12 >= w - 40 { break; }
        draw_char(fb_base, stride, bpp, x + 12 + i as u32 * font::GLYPH_W, title_y, ch, theme::WIN_TITLE_FG);
    }

    // Close button (X) — top right
    let close_size = 18u32;
    let close_x = x + w - close_size - 6;
    let close_y = y + (title_h - close_size) / 2 + 1;
    fill_rect(fb_base, stride, bpp, close_x, close_y, close_size, close_size, theme::WIN_CLOSE_BG);
    // Draw X
    let x_label = b"X";
    draw_char(fb_base, stride, bpp, close_x + 5, close_y + 1, x_label[0], theme::WIN_CLOSE_FG);

    // Minimize button (_)
    let min_x = close_x - close_size - 4;
    fill_rect(fb_base, stride, bpp, min_x, close_y, close_size, close_size, theme::WIN_MIN_BG);
    draw_char(fb_base, stride, bpp, min_x + 5, close_y + 1, b'_', theme::TASKBAR_TEXT);

    // Maximize button ([])
    let max_x = min_x - close_size - 4;
    fill_rect(fb_base, stride, bpp, max_x, close_y, close_size, close_size, theme::WIN_MAX_BG);

    // Content area background
    let content_y = y + 1 + title_h;
    let content_h = h - title_h - 2;
    fill_rect(fb_base, stride, bpp, x + 1, content_y, w - 2, content_h, theme::WIN_BG);

    (x + 1, content_y, w - 2, content_h)
}

// === Helper functions ===

fn write_pixel(fb_base: usize, stride: u32, bpp: u32, x: u32, y: u32, color: Color) {
    let off = (y as usize * stride as usize + x as usize * bpp as usize) as usize;
    unsafe {
        core::ptr::write_volatile((fb_base + off) as *mut u8, color.b);
        core::ptr::write_volatile((fb_base + off + 1) as *mut u8, color.g);
        core::ptr::write_volatile((fb_base + off + 2) as *mut u8, color.r);
        if bpp >= 4 {
            core::ptr::write_volatile((fb_base + off + 3) as *mut u8, 0xFF);
        }
    }
}

fn read_pixel(fb_base: usize, stride: u32, bpp: u32, x: u32, y: u32) -> Color {
    let off = (y as usize * stride as usize + x as usize * bpp as usize) as usize;
    unsafe {
        let b = core::ptr::read_volatile((fb_base + off) as *const u8);
        let g = core::ptr::read_volatile((fb_base + off + 1) as *const u8);
        let r = core::ptr::read_volatile((fb_base + off + 2) as *const u8);
        Color::rgb(r, g, b)
    }
}

fn draw_char(fb_base: usize, stride: u32, bpp: u32, x: u32, y: u32, ch: u8, color: Color) {
    let idx = (ch as usize) & 127;
    let glyph = &font::FONT_8X16[idx];
    for row in 0..font::GLYPH_H {
        let bits = glyph[row as usize];
        if bits == 0 { continue; }
        for bit in 0..8u32 {
            if bits & (0x80 >> bit) != 0 {
                write_pixel(fb_base, stride, bpp, x + bit, y + row, color);
            }
        }
    }
}

fn fill_rect(fb_base: usize, stride: u32, bpp: u32, x: u32, y: u32, w: u32, h: u32, color: Color) {
    for dy in 0..h {
        let py = y + dy;
        for dx in 0..w {
            write_pixel(fb_base, stride, bpp, x + dx, py, color);
        }
    }
}
