//! Desktop — MiMo Code inspired minimalist launcher screen
//!
//! Dark background, centered branding, sparkle stars, glass input box.

use super::color::Color;
use super::font;
use super::theme;

/// Draw the complete desktop — dark launcher screen.
pub fn render_desktop(fb: usize, w: u32, h: u32, stride: u32, bpp: u32) {
    if fb == 0 || w == 0 { return; }

    // === SOLID DARK BACKGROUND ===
    fill_rect(fb, stride, bpp, 0, 0, w, h, theme::BG);

    // === SPARKLE STARS (scattered decorative dots) ===
    draw_sparkle(fb, stride, bpp, w * 1 / 12, h * 1 / 8, false);
    draw_sparkle(fb, stride, bpp, w * 11 / 12, h * 1 / 6, true);
    draw_sparkle(fb, stride, bpp, w * 2 / 10, h * 3 / 4, true);
    draw_sparkle(fb, stride, bpp, w * 8 / 10, h * 7 / 8, false);
    draw_sparkle(fb, stride, bpp, w / 2, h * 1 / 12, false);
    draw_sparkle(fb, stride, bpp, w * 1 / 8, h * 2 / 3, true);
    draw_sparkle(fb, stride, bpp, w * 7 / 8, h * 2 / 5, false);
    draw_sparkle(fb, stride, bpp, w * 3 / 10, h * 1 / 4, false);
    draw_sparkle(fb, stride, bpp, w * 7 / 10, h * 3 / 5, true);
    draw_sparkle(fb, stride, bpp, w * 1 / 5, h * 5 / 6, false);
    draw_sparkle(fb, stride, bpp, w * 4 / 5, h * 1 / 3, true);
    draw_sparkle(fb, stride, bpp, w * 1 / 3, h * 1 / 2, false);
    draw_sparkle(fb, stride, bpp, w * 2 / 3, h * 2 / 3, false);

    // === SUBTITLE "Xiaomi" → "ANKH Kernel" ===
    let sub = b"A N K H   K E R N E L";
    let gw = font::GLYPH_W;
    let sub_x = (w - sub.len() as u32 * gw) / 2;
    let brand_y = h * 1 / 3 - font::GLYPH_H;
    for (i, &ch) in sub.iter().enumerate() {
        draw_ch(fb, stride, bpp, sub_x + i as u32 * gw, brand_y, ch, theme::BRAND_DIM);
    }

    // === LARGE "ANKH" LOGO (MiMo Code style, orange accent) ===
    let logo = b"ANKH";
    let logo_char_w = 5; // 5 columns per character in pixel art
    let logo_scale = 6; // 6x scale
    let block = logo_scale as u32;
    let logo_total_w = logo.len() as u32 * (logo_char_w as u32 * block + block * 2);
    let lx = (w - logo_total_w) / 2;
    let ly = brand_y + 12;

    for (i, &ch) in logo.iter().enumerate() {
        let glyph = &font::FONT_8X16[(ch as usize) & 127];
        let char_offset = i as u32 * (logo_char_w as u32 * block + block * 2);
        for gy in 0..font::GLYPH_H {
            let bits = glyph[gy as usize];
            for bit in 0..8u32 {
                if bits & (0x80 >> bit) != 0 {
                    for sy in 0..block {
                        for sx in 0..block {
                            let px_x = lx + char_offset + (bit as u32 + 2) * block + sx;
                            let px_y = ly + gy as u32 * block + sy;
                            let c = if i % 2 == 0 { theme::BRAND_ACCENT } else { theme::BRAND_WHITE };
                            px(fb, stride, bpp, px_x, px_y, c);
                        }
                    }
                }
            }
        }
    }

    // === DOTTED DECORATION LINE ===
    let line_y = ly + font::GLYPH_H as u32 * block + 20;
    let line_start = w / 4;
    let line_end = w * 3 / 4;
    for x in (line_start..line_end).step_by(8) {
        px(fb, stride, bpp, x, line_y, theme::LINE_DOT);
        px(fb, stride, bpp, x + 1, line_y, theme::LINE_DOT);
        px(fb, stride, bpp, x + 2, line_y, theme::LINE_DOT);
    }

    // === INPUT BOX (glass effect, centered) ===
    let box_w = w * 3 / 5;
    let box_h = 52u32;
    let box_x = (w - box_w) / 2;
    let box_y = h * 2 / 3 - box_h / 2;

    // Box shadow (offset down-right)
    fill_rect(fb, stride, bpp, box_x + 2, box_y + 2, box_w, box_h, Color::rgb(12, 12, 12));

    // Box background
    fill_rect(fb, stride, bpp, box_x, box_y, box_w, box_h, theme::INPUT_BG);

    // Left accent bar (orange)
    fill_rect(fb, stride, bpp, box_x, box_y, 3, box_h, theme::INPUT_ACCENT);

    // Top border highlight
    for x in box_x..(box_x + box_w) {
        px(fb, stride, bpp, x, box_y, theme::INPUT_BORDER);
    }

    // Cursor blink placeholder
    let cursor_x = box_x + 16;
    let cursor_y = box_y + (box_h - font::GLYPH_H) / 2;
    fill_rect(fb, stride, bpp, cursor_x, cursor_y, 2, font::GLYPH_H, theme::INPUT_ACCENT);

    // === BOTTOM HINTS ===
    let hint_y = box_y + box_h + 20;
    let hints: &[(&[u8], Color)] = &[
        (b"tab  ", theme::BRAND_DIM),
        (b"switch mode", theme::BRAND_DARK),
        (b"   ", theme::BRAND_DIM),
        (b"ctrl+p  ", theme::BRAND_DIM),
        (b"settings", theme::BRAND_DARK),
    ];
    // Simplified: just draw "tab switch mode   ctrl+p settings"
    let hint_text = b"tab switch mode    ctrl+p settings";
    let hint_x = (w - hint_text.len() as u32 * gw) / 2;
    for (i, &ch) in hint_text.iter().enumerate() {
        draw_ch(fb, stride, bpp, hint_x + i as u32 * gw, hint_y, ch, theme::BRAND_DARK);
    }

    // === TIP TEXT ===
    let tip_y = hint_y + 28;
    let tip = b"Type 'help' for commands";
    let tip_x = (w - tip.len() as u32 * gw) / 2;
    // Orange bullet
    fill_rect(fb, stride, bpp, tip_x - 12, tip_y + 4, 6, 6, theme::BRAND_ACCENT);
    for (i, &ch) in tip.iter().enumerate() {
        draw_ch(fb, stride, bpp, tip_x + i as u32 * gw, tip_y, ch, theme::BRAND_DIM);
    }
}

/// Draw a sparkle/star decoration (4-pointed star pattern).
fn draw_sparkle(fb: usize, stride: u32, bpp: u32, cx: u32, cy: u32, bright: bool) {
    let c = if bright { theme::SPARKLE_BRIGHT } else { theme::SPARKLE };
    // Center dot
    px(fb, stride, bpp, cx, cy, c);
    // Arms
    for d in 1..3u32 {
        let arm = if bright { 3 } else { 2 };
        if d <= arm {
            px(fb, stride, bpp, cx - d, cy, c);
            px(fb, stride, bpp, cx + d, cy, c);
            px(fb, stride, bpp, cx, cy - d, c);
            px(fb, stride, bpp, cx, cy + d, c);
        }
    }
    // Diagonal tips for bright sparkles
    if bright {
        px(fb, stride, bpp, cx - 3, cy, c);
        px(fb, stride, bpp, cx + 3, cy, c);
        px(fb, stride, bpp, cx, cy - 3, c);
        px(fb, stride, bpp, cx, cy + 3, c);
    }
}

/// Draw taskbar tab (minimal — just a small indicator).
pub fn draw_taskbar_tab(_fb: usize, _stride: u32, _bpp: u32, _w: u32, _h: u32, _label: &str, _active: bool) {
    // No taskbar in this minimalist design
}

/// Draw a window frame. Returns content area bounds.
pub fn draw_window_frame(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, w: u32, h: u32, title: &str, focused: bool) -> (u32, u32, u32, u32) {
    let title_h = 36u32;

    // Shadow
    fill_rect(fb, stride, bpp, x + 2, y + 2, w, h, Color::rgb(8, 8, 8));

    // Border
    let bc = if focused { theme::INPUT_BORDER } else { Color::rgb(40, 40, 40) };
    fill_rect(fb, stride, bpp, x, y, w, h, bc);

    // Title bar
    fill_rect(fb, stride, bpp, x + 1, y + 1, w - 2, title_h, theme::INPUT_BG);

    // Accent line at top
    if focused {
        fill_rect(fb, stride, bpp, x + 1, y + 1, w - 2, 2, theme::BRAND_ACCENT);
    }

    // Title text
    let gw = font::GLYPH_W;
    let title_y = y + 1 + (title_h - font::GLYPH_H) / 2 + 1;
    for (i, &ch) in title.as_bytes().iter().enumerate() {
        if i as u32 * gw + 16 >= w - 60 { break; }
        draw_ch(fb, stride, bpp, x + 14 + i as u32 * gw, title_y, ch, theme::BRAND_WHITE);
    }

    // Buttons (circles)
    let btn_r = 5u32;
    let btn_y = y + title_h / 2 + 1;

    // Close (red)
    let close_x = x + w - 20;
    draw_filled_circle(fb, stride, bpp, close_x, btn_y, btn_r, theme::ANSI_RED);

    // Maximize
    let max_x = close_x - 18;
    draw_filled_circle(fb, stride, bpp, max_x, btn_y, btn_r, theme::BRAND_DIM);

    // Minimize
    let min_x = max_x - 18;
    draw_filled_circle(fb, stride, bpp, min_x, btn_y, btn_r, theme::BRAND_DIM);

    // Content area
    let cy = y + 1 + title_h;
    let ch = h - title_h - 2;
    fill_rect(fb, stride, bpp, x + 1, cy, w - 2, ch, theme::BG_LIGHTER);

    (x + 1, cy, w - 2, ch)
}

// === Drawing primitives ===

fn px(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, c: Color) {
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

fn draw_filled_circle(fb: usize, stride: u32, bpp: u32, cx: u32, cy: u32, r: u32, c: Color) {
    let ri = r as i32;
    for dy in -ri..=ri {
        for dx in -ri..=ri {
            if (dx * dx + dy * dy) as u32 <= r * r {
                let px_x = cx as i32 + dx;
                let px_y = cy as i32 + dy;
                if px_x >= 0 && px_y >= 0 {
                    px(fb, stride, bpp, px_x as u32, px_y as u32, c);
                }
            }
        }
    }
}
