//! Desktop — beautiful aurora gradient wallpaper, glass taskbar, modern window chrome
//!
//! Catppuccin Mocha palette, macOS-inspired window chrome, soft shadows.

use super::color::Color;
use super::font;
use super::theme;

const TASKBAR_H: u32 = 40;

/// Draw the complete desktop.
pub fn render_desktop(fb: usize, w: u32, h: u32, stride: u32, bpp: u32) {
    if fb == 0 || w == 0 { return; }
    let tb_y = h - TASKBAR_H;

    // === WALLPAPER: smooth aurora gradient ===
    for y in 0..tb_y {
        let t = y as f32 / tb_y as f32;
        // Multi-stop gradient: deep navy → purple → teal hint
        let r = lerp_f(24, 36, t);
        let g = lerp_f(24, 28, t);
        let b = lerp_f(48, 42, t);
        let row_color = Color::rgb(r, g, b);
        for x in 0..w {
            px(fb, stride, bpp, x, y, row_color);
        }
    }

    // === Aurora glow accents (decorative light blobs) ===
    draw_glow(fb, stride, bpp, w * 1 / 4, h * 1 / 3, 120, theme::WALL_ACCENT1, 25);
    draw_glow(fb, stride, bpp, w * 3 / 4, h * 2 / 5, 100, theme::WALL_ACCENT3, 20);
    draw_glow(fb, stride, bpp, w / 2, h * 1 / 2, 80, theme::WALL_ACCENT2, 15);

    // === ANKH LOGO ===
    let logo = b"ANKH";
    let gw = font::GLYPH_W;
    let gh = font::GLYPH_H;
    let logo_w = logo.len() as u32 * gw * 3; // 3x scale
    let lx = (w - logo_w) / 2;
    let ly = h / 2 - gh * 3 - 16;

    // Logo glow behind text
    let cx = lx + logo_w / 2;
    let cy = ly + gh * 3 / 2;
    draw_glow(fb, stride, bpp, cx, cy, 100, theme::WALL_ACCENT1, 30);

    for (i, &ch) in logo.iter().enumerate() {
        let glyph = &font::FONT_8X16[(ch as usize) & 127];
        for gy in 0..gh {
            let bits = glyph[gy as usize];
            for bit in 0..8u32 {
                if bits & (0x80 >> bit) != 0 {
                    for sy in 0..3u32 {
                        for sx in 0..3u32 {
                            let px_x = lx + i as u32 * gw * 3 + bit * 3 + sx;
                            let px_y = ly + gy * 3 + sy;
                            if px_y < tb_y {
                                px(fb, stride, bpp, px_x, px_y, theme::WALL_ACCENT1);
                            }
                        }
                    }
                }
            }
        }
    }

    // Subtitle
    let sub = b"O P E R A T I N G   S Y S T E M";
    let sx = (w - sub.len() as u32 * gw) / 2;
    let sy = ly + gh * 3 + 24;
    for (i, &ch) in sub.iter().enumerate() {
        draw_ch(fb, stride, bpp, sx + i as u32 * gw, sy, ch, theme::TASKBAR_DIM);
    }

    // Version
    let ver = b"v0.1.0  •  bare metal  •  rust";
    let vx = (w - ver.len() as u32 * gw) / 2;
    let vy = sy + 20;
    for (i, &ch) in ver.iter().enumerate() {
        draw_ch(fb, stride, bpp, vx + i as u32 * gw, vy, ch, Color::rgb(69, 71, 90));
    }

    // === TASKBAR (glass effect) ===
    // Background
    for y in tb_y..h {
        for x in 0..w {
            px(fb, stride, bpp, x, y, theme::TASKBAR_BG);
        }
    }
    // Top border (subtle highlight line)
    for x in 0..w {
        px(fb, stride, bpp, x, tb_y, theme::TASKBAR_BORDER_TOP);
        px(fb, stride, bpp, x, tb_y + 1, Color::rgb(40, 40, 56));
    }

    // Start button (pill shape)
    let btn_w = 72u32;
    let btn_h = TASKBAR_H - 12;
    let btn_x = 8;
    let btn_y = tb_y + 6;
    fill_rect(fb, stride, bpp, btn_x, btn_y, btn_w, btn_h, theme::START_BTN_BG);
    let label = b"ANKH";
    for (i, &ch) in label.iter().enumerate() {
        draw_ch(fb, stride, bpp, btn_x + 12 + i as u32 * gw, btn_y + 10, ch, theme::START_BTN_TEXT);
    }

    // Separator
    let sep_x = btn_x + btn_w + 8;
    for y in (tb_y + 8)..(tb_y + TASKBAR_H - 8) {
        px(fb, stride, bpp, sep_x, y, theme::GLASS_BORDER);
    }

    // System tray (right side)
    let tray_w = 140u32;
    let tray_x = w - tray_w;
    let label_text = b"QEMU VGA  640x480";
    for (i, &ch) in label_text.iter().enumerate() {
        draw_ch(fb, stride, bpp, tray_x + 12 + i as u32 * gw, tb_y + 14, ch, theme::TASKBAR_DIM);
    }
}

/// Draw a taskbar tab for an active window.
pub fn draw_taskbar_tab(fb: usize, stride: u32, bpp: u32, w: u32, h: u32, label: &str, active: bool) {
    let tb_y = h - TASKBAR_H;
    let tab_x = 96u32;
    let tab_w = 160u32;
    let tab_h = TASKBAR_H - 10;
    let tab_y = tb_y + 5;
    let bg = if active { theme::TASKBAR_ACTIVE_BG } else { theme::TASKBAR_HOVER_BG };
    fill_rect(fb, stride, bpp, tab_x, tab_y, tab_w, tab_h, bg);

    // Active indicator line at bottom
    if active {
        fill_rect(fb, stride, bpp, tab_x + 8, tab_y + tab_h - 2, tab_w - 16, 2, theme::WIN_TITLE_ACTIVE);
    }

    let bytes = label.as_bytes();
    let text_x = tab_x + 12;
    let text_y = tab_y + (tab_h - font::GLYPH_H) / 2;
    for (i, &ch) in bytes.iter().enumerate() {
        if i as u32 * font::GLYPH_W + 16 >= tab_w { break; }
        draw_ch(fb, stride, bpp, text_x + i as u32 * font::GLYPH_W, text_y, ch, theme::TASKBAR_TEXT);
    }
}

/// Draw a window frame. Returns content area bounds (x, y, w, h).
pub fn draw_window_frame(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, w: u32, h: u32, title: &str, focused: bool) -> (u32, u32, u32, u32) {
    let title_h = 32u32;

    // === SHADOW (3px offset, bottom-right) ===
    fill_rect(fb, stride, bpp, x + 3, y + 3, w, h, Color::rgb(10, 10, 18));

    // === WINDOW BORDER ===
    let border_c = if focused { theme::WIN_BORDER_ACTIVE } else { theme::WIN_BORDER };
    // 1px border all around
    fill_rect(fb, stride, bpp, x, y, w, 1, border_c);
    fill_rect(fb, stride, bpp, x, y + h - 1, w, 1, border_c);
    fill_rect(fb, stride, bpp, x, y, 1, h, border_c);
    fill_rect(fb, stride, bpp, x + w - 1, y, 1, h, border_c);

    // === TITLE BAR ===
    fill_rect(fb, stride, bpp, x + 1, y + 1, w - 2, title_h, theme::WIN_TITLE_BG);

    // Accent line at top of title bar
    if focused {
        fill_rect(fb, stride, bpp, x + 1, y + 1, w - 2, 2, theme::WIN_TITLE_ACTIVE);
    }

    // Title text (vertically centered)
    let gw = font::GLYPH_W;
    let title_y = y + 1 + (title_h - font::GLYPH_H) / 2 + 1;
    let title_bytes = title.as_bytes();
    for (i, &ch) in title_bytes.iter().enumerate() {
        if i as u32 * gw + 16 >= w - 60 { break; }
        draw_ch(fb, stride, bpp, x + 14 + i as u32 * gw, title_y, ch, theme::WIN_TITLE_FG);
    }

    // === WINDOW BUTTONS (colored circles) ===
    let btn_size = 12u32;
    let btn_y = y + (title_h - btn_size) / 2 + 1;

    // Close (red)
    let close_x = x + w - btn_size - 8;
    draw_circle(fb, stride, bpp, close_x + btn_size / 2, btn_y + btn_size / 2, btn_size / 2, theme::WIN_CLOSE_BG);
    draw_ch(fb, stride, bpp, close_x + 4, btn_y + 2, b'x', theme::WIN_BG);

    // Maximize (yellow)
    let max_x = close_x - btn_size - 6;
    draw_circle(fb, stride, bpp, max_x + btn_size / 2, btn_y + btn_size / 2, btn_size / 2, theme::WIN_MAX_BG);
    draw_ch(fb, stride, bpp, max_x + 4, btn_y + 2, b'=', theme::WIN_BG);

    // Minimize (green)
    let min_x = max_x - btn_size - 6;
    draw_circle(fb, stride, bpp, min_x + btn_size / 2, btn_y + btn_size / 2, btn_size / 2, theme::WIN_MIN_BG);
    draw_ch(fb, stride, bpp, min_x + 4, btn_y + 2, b'-', theme::WIN_BG);

    // === CONTENT AREA ===
    let cy = y + 1 + title_h;
    let ch_h = h - title_h - 2;
    fill_rect(fb, stride, bpp, x + 1, cy, w - 2, ch_h, theme::WIN_BG);

    (x + 1, cy, w - 2, ch_h)
}

// === Helpers ===

fn px(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, c: Color) {
    if x >= 0xFFFF || y >= 0xFFFF { return; }
    let off = (y as usize * stride as usize + x as usize * bpp as usize) as usize;
    unsafe {
        core::ptr::write_volatile((fb + off) as *mut u8, c.b);
        core::ptr::write_volatile((fb + off + 1) as *mut u8, c.g);
        core::ptr::write_volatile((fb + off + 2) as *mut u8, c.r);
        if bpp >= 4 { core::ptr::write_volatile((fb + off + 3) as *mut u8, 0xFF); }
    }
}

fn draw_ch(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, ch: u8, c: Color) {
    let glyph = &font::FONT_8X16[(ch as usize) & 127];
    for row in 0..font::GLYPH_H {
        let bits = glyph[row as usize];
        if bits == 0 { continue; }
        for bit in 0..8u32 {
            if bits & (0x80 >> bit) != 0 {
                px(fb, stride, bpp, x + bit, y + row, c);
            }
        }
    }
}

fn fill_rect(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, w: u32, h: u32, c: Color) {
    for dy in 0..h {
        for dx in 0..w {
            px(fb, stride, bpp, x + dx, y + dy, c);
        }
    }
}

fn draw_circle(fb: usize, stride: u32, bpp: u32, cx: u32, cy: u32, radius: u32, c: Color) {
    let r = radius as i32;
    for dy in -r..=r {
        for dx in -r..=r {
            let dist_sq = (dx * dx + dy * dy) as u32;
            let r_sq = (radius * radius) as u32;
            // Filled circle with edge softening
            if dist_sq <= r_sq {
                let px_x = cx as i32 + dx;
                let px_y = cy as i32 + dy;
                if px_x >= 0 && px_y >= 0 {
                    let edge_dist = r_sq - dist_sq;
                    let edge_threshold = radius * 4; // soft edge
                    if edge_dist > edge_threshold || dist_sq <= r_sq - radius * 2 {
                        px(fb, stride, bpp, px_x as u32, px_y as u32, c);
                    } else {
                        // Anti-aliased edge
                        let base = read_px(fb, stride, bpp, px_x as u32, px_y as u32);
                        let blend_amt = (edge_dist * 256 / edge_threshold).min(255) as u8;
                        let blended = Color::rgb(
                            blend(base.r, c.r, blend_amt),
                            blend(base.g, c.g, blend_amt),
                            blend(base.b, c.b, blend_amt),
                        );
                        px(fb, stride, bpp, px_x as u32, px_y as u32, blended);
                    }
                }
            }
        }
    }
}

fn draw_glow(fb: usize, stride: u32, bpp: u32, cx: u32, cy: u32, radius: u32, color: Color, intensity: u8) {
    let r2 = radius as i32;
    for dy in -(r2)..=r2 {
        for dx in -(r2)..=r2 {
            let dist_sq = (dx * dx + dy * dy) as u32;
            if dist_sq > (radius * radius) { continue; }
            let px_x = cx as i32 + dx;
            let px_y = cy as i32 + dy;
            if px_x < 0 || px_y < 0 { continue; }
            // Linear falloff instead of sqrt
            let r_sq = (radius * radius) as i32;
            let fade_raw = ((r_sq - dist_sq as i32) * intensity as i32 / r_sq) as u8;
            if fade_raw == 0 { continue; }
            let base = read_px(fb, stride, bpp, px_x as u32, px_y as u32);
            let blended = Color::rgb(
                blend(base.r, color.r, fade_raw),
                blend(base.g, color.g, fade_raw),
                blend(base.b, color.b, fade_raw),
            );
            px(fb, stride, bpp, px_x as u32, px_y as u32, blended);
        }
    }
}

fn read_px(fb: usize, stride: u32, bpp: u32, x: u32, y: u32) -> Color {
    let off = (y as usize * stride as usize + x as usize * bpp as usize) as usize;
    unsafe {
        Color::rgb(
            core::ptr::read_volatile((fb + off + 2) as *const u8),
            core::ptr::read_volatile((fb + off + 1) as *const u8),
            core::ptr::read_volatile((fb + off) as *const u8),
        )
    }
}

fn blend(a: u8, b: u8, amount: u8) -> u8 {
    let a16 = a as u16;
    let b16 = b as u16;
    let amt = amount as u16;
    let result = (a16 * (256 - amt) + b16 * amt) / 256;
    result.min(255) as u8
}

fn lerp_f(a: u8, b: u8, t: f32) -> u8 {
    let a_f = a as f32;
    let b_f = b as f32;
    (a_f + (b_f - a_f) * t).min(255.0).max(0.0) as u8
}
