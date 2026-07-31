//! Display initialization — VGA text mode for testing, framebuffer for graphics

use super::color::Color;
use super::framebuffer::{Framebuffer, PixelFormat};

/// VGA I/O ports
const VGA_AC_INDEX: u16 = 0x3C0;
const VGA_MISC_WRITE: u16 = 0x3C2;
const VGA_CRTC_INDEX: u16 = 0x3D4;
const VGA_CRTC_DATA: u16 = 0x3D5;
const VGA_SEQ_INDEX: u16 = 0x3C4;
const VGA_SEQ_DATA: u16 = 0x3C5;
const VGA_DAC_WRITE: u16 = 0x3C8;
const VGA_DAC_DATA: u16 = 0x3C9;

use crate::kernel::io::{early_print, inb, outb};

/// Global framebuffer pointer — set during init, used by draw module
pub static mut FB_BASE: usize = 0xB8000;
pub static mut FB_WIDTH: u32 = 80;
pub static mut FB_HEIGHT: u32 = 25;
pub static mut FB_STRIDE: u32 = 160;
pub static mut FB_BPP: u32 = 2;
pub static mut FB_INITIALIZED: bool = false;

/// Set a single VGA DAC palette entry (0-15) to custom RGB.
/// RGB values are 0-63 (VGA DAC range).
pub unsafe fn set_palette_entry(index: u8, r: u8, g: u8, b: u8) {
    outb(VGA_DAC_WRITE, index);
    outb(VGA_DAC_DATA, r);
    outb(VGA_DAC_DATA, g);
    outb(VGA_DAC_DATA, b);
}

/// Program the VGA DAC palette with Catppuccin Mocha colors.
/// Must be called after VGA text mode is set up.
pub fn set_catppuccin_palette() {
    unsafe {
        // Helper: convert 0-255 RGB to VGA DAC 0-63 range
        fn v(v: u16) -> u8 { (v * 63 / 255) as u8 }

        // 0: Base (dark blue-gray background)
        set_palette_entry(0, v(30), v(30), v(46));
        // 1: Mantle (slightly lighter)
        set_palette_entry(1, v(24), v(24), v(36));
        // 2: Green
        set_palette_entry(2, v(166), v(227), v(161));
        // 3: Teal
        set_palette_entry(3, v(148), v(226), v(213));
        // 4: Red
        set_palette_entry(4, v(243), v(139), v(168));
        // 5: Mauve (purple - tab highlight)
        set_palette_entry(5, v(203), v(166), v(247));
        // 6: Yellow
        set_palette_entry(6, v(249), v(226), v(175));
        // 7: Text (lavender white)
        set_palette_entry(7, v(205), v(214), v(244));
        // 8: Overlay0 (muted gray)
        set_palette_entry(8, v(108), v(112), v(134));
        // 9: Sapphire
        set_palette_entry(9, v(116), v(139), v(201));
        // 10: Sky (accent cyan)
        set_palette_entry(10, v(137), v(220), v(235));
        // 11: Lavender
        set_palette_entry(11, v(180), v(190), v(254));
        // 12: Flamingo
        set_palette_entry(12, v(242), v(205), v(205));
        // 13: Pink (highlight)
        set_palette_entry(13, v(245), v(194), v(231));
        // 14: Rosewater
        set_palette_entry(14, v(245), v(224), v(220));
        // 15: Crust (darkest)
        set_palette_entry(15, v(17), v(17), v(24));
    }
    early_print("[DISPLAY] Catppuccin Mocha palette loaded\n");
}

/// Program the VGA DAC palette with Catppuccin Latte (light) colors.
pub fn set_catppuccin_latte_palette() {
    unsafe {
        fn v(v: u16) -> u8 { (v * 63 / 255) as u8 }
        // 0: Base (white)
        set_palette_entry(0, v(255), v(255), v(255));
        // 1: Mantle
        set_palette_entry(1, v(230), v(230), v(230));
        // 2: Green
        set_palette_entry(2, v(64), v(160), v(43));
        // 3: Teal
        set_palette_entry(3, v(23), v(166), v(148));
        // 4: Red
        set_palette_entry(4, v(210), v(30), v(44));
        // 5: Mauve
        set_palette_entry(5, v(136), v(57), v(239));
        // 6: Yellow
        set_palette_entry(6, v(223), v(142), v(29));
        // 7: Text (dark)
        set_palette_entry(7, v(76), v(79), v(105));
        // 8: Overlay0 (gray)
        set_palette_entry(8, v(156), v(160), v(176));
        // 9: Sapphire
        set_palette_entry(9, v(30), v(102), v(245));
        // 10: Sky (blue)
        set_palette_entry(10, v(14), v(145), v(178));
        // 11: Lavender
        set_palette_entry(11, v(114), v(135), v(220));
        // 12: Flamingo
        set_palette_entry(12, v(221), v(148), v(148));
        // 13: Pink
        set_palette_entry(13, v(220), v(112), v(161));
        // 14: Rosewater
        set_palette_entry(14, v(220), v(198), v(194));
        // 15: Crust
        set_palette_entry(15, v(204), v(208), v(218));
    }
    early_print("[DISPLAY] Catppuccin Latte palette loaded\n");
}

/// Initialize VGA text mode framebuffer pointer.
/// Programs the Catppuccin DAC palette and clears the screen.
pub fn init() {
    set_catppuccin_palette();
    unsafe {
        FB_BASE = 0xB8000;
        FB_WIDTH = 80;
        FB_HEIGHT = 25;
        FB_STRIDE = 160;
        FB_BPP = 2;
        FB_INITIALIZED = true;
        // Clear screen AFTER palette programming so the default attr 0x07
        // resolves through the Catppuccin palette to show correct colors.
        clear_screen();

        // Reset BOTH VGA cursor systems so subsequent early_print / arch::vga::print
        // output starts at (0,0) instead of a stale boot-time position.
        // clear_screen() clears 0xB8000 but does NOT reset the cursors.
        crate::kernel::io::vga_text_reset_cursor();
        crate::arch::vga::SCREEN.x = 0;
        crate::arch::vga::SCREEN.y = 0;
    }
    early_print("[DISPLAY] VGA text mode 80x25 at 0xB8000\n");
}

/// Map an RGB Color to the nearest VGA 4-bit palette index (0-15).
/// Uses luminance-weighted distance to match the loaded DAC palette.
fn color_to_vga_index(c: Color) -> u8 {
    // Simple luminance-based mapping to VGA palette indices 0-15.
    // VGA text mode attribute byte uses 4-bit indices (not raw RGB).
    let luma = (c.r as u16 * 3 + c.g as u16 * 4 + c.b as u16 * 1) / 8;
    if luma < 40 { return 0; }  // black/dark
    if luma < 80 { return 8; }  // dark gray
    if luma < 140 { return 7; } // light gray
    15  // white
}

/// Write a colored character to the VGA text buffer.
/// BUG FIX: attr byte uses palette index (not raw RGB bytes).
pub unsafe fn put_char(col: u32, row: u32, ch: u8, fg: Color, bg: Color) {
    if col >= FB_WIDTH || row >= FB_HEIGHT { return; }
    let offset = (row * FB_STRIDE + col * 2) as usize;
    let fg_idx = color_to_vga_index(fg);
    let bg_idx = color_to_vga_index(bg);
    let attr = (bg_idx << 4) | fg_idx;
    core::ptr::write_volatile((FB_BASE + offset) as *mut u8, ch);
    core::ptr::write_volatile((FB_BASE + offset + 1) as *mut u8, attr);
}

/// Write a string to the VGA text buffer at a given position
pub unsafe fn put_str(col: u32, row: u32, s: &str, fg: Color, bg: Color) {
    const MAX_CHARS: usize = 4096;
    for (i, ch) in s.bytes().enumerate() {
        if i >= MAX_CHARS { break; }
        put_char(col + i as u32, row, ch, fg, bg);
    }
}

/// Clear a region of the VGA text buffer
pub unsafe fn clear_region(col: u32, row: u32, w: u32, h: u32, bg: Color) {
    for y in row..row + h {
        for x in col..col + w {
            put_char(x, y, b' ', Color::BLACK, bg);
        }
    }
}

/// Clear the entire screen to spaces with default attribute (bg=0, fg=7).
/// Uses u16 word writes for consistency with arch::vga::Screen::clear().
pub unsafe fn clear_screen() {
    let vga = 0xB8000 as *mut u16;
    let attr: u8 = 0x07; // bg=0, fg=7 → after Catppuccin palette: Base bg + Text fg
    let word: u16 = (b' ' as u16) | ((attr as u16) << 8);
    for i in 0..(80 * 25) {
        core::ptr::write_volatile(vga.add(i), word);
    }
}

/// Draw a test pattern on VGA text buffer to prove display works.
/// Displays all 16 VGA palette colors (as programmed by Catppuccin palette)
/// with descriptive labels, so each palette index can be visually verified.
/// Pattern persists until kernel shell starts.
pub fn draw_test_pattern() {
    unsafe {
        if !FB_INITIALIZED { return; }

        let vga = 0xB8000 as *mut u16;

        // Row 0: title
        let title = b"ANKH OS VGA Palette Test -- all 16 DAC colors:";
        for (i, &ch) in title.iter().enumerate() {
            let word: u16 = (ch as u16) | ((0x07 as u16) << 8);
            core::ptr::write_volatile(vga.add(i), word);
        }

        // Rows 2-17: one row per palette index (0-15).
        // Format: "  # idx  Name          " where fg=idx, bg=0
        // The '#' char appears in the actual palette color on dark background.
        const NAMES: &[&[u8]] = &[
            b"Base    ",
            b"Mantle  ",
            b"Green   ",
            b"Teal    ",
            b"Red     ",
            b"Mauve   ",
            b"Yellow  ",
            b"Text    ",
            b"Overlay0",
            b"Sapphire",
            b"Sky     ",
            b"Lavender",
            b"Flamingo",
            b"Pink    ",
            b"Rosewater",
            b"Crust   ",
        ];

        for idx in 0..16u8 {
            let row = 2 + idx as usize;
            let offset = row * 80;
            let mut col = 0usize;

            // Index label: "  " then hex digit (fg=idx, bg=0)
            let hex_digit = |v: u8| -> u8 {
                if v < 10 { b'0' + v } else { b'A' + (v - 10) }
            };

            // Two spaces padding
            let w0: u16 = (b' ' as u16) | ((idx as u16) << 8); // bg=idx too
            core::ptr::write_volatile(vga.add(offset + col), w0);
            col += 1;

            // "0x" prefix with default color
            let default_attr: u8 = 0x07;
            let prefix: u16 = (b'0' as u16) | ((default_attr as u16) << 8);
            core::ptr::write_volatile(vga.add(offset + col), prefix);
            col += 1;

            let w_x: u16 = (b'x' as u16) | ((default_attr as u16) << 8);
            core::ptr::write_volatile(vga.add(offset + col), w_x);
            col += 1;

            // Hex digit (palette index), using fg=idx, bg=0
            let hex: u16 = (hex_digit(idx) as u16) | ((idx as u16) << 8);
            core::ptr::write_volatile(vga.add(offset + col), hex);
            col += 1;

            // Space
            let space_colored: u16 = (b' ' as u16) | ((idx as u16) << 8);
            core::ptr::write_volatile(vga.add(offset + col), space_colored);
            col += 1;

            // Sample character block: 5 filled blocks showing fg=idx
            for _ in 0..5 {
                let block: u16 = (b'#' as u16) | ((idx as u16) << 8);
                core::ptr::write_volatile(vga.add(offset + col), block);
                col += 1;
            }

            // Space
            core::ptr::write_volatile(vga.add(offset + col), space_colored);
            col += 1;

            // Color name with default color
            if let Some(name) = NAMES.get(idx as usize) {
                for &ch in *name {
                    let w: u16 = (ch as u16) | ((0x07 as u16) << 8);
                    core::ptr::write_volatile(vga.add(offset + col), w);
                    col += 1;
                }
            }

            // Fill rest of row with spaces (fg=idx, bg=0)
            while col < 80 {
                core::ptr::write_volatile(vga.add(offset + col), space_colored);
                col += 1;
            }
        }

        // Row 18: separator
        let sep_attr: u8 = 0x08; // overlay0 on bg=0
        for col in 0..80 {
            let w: u16 = (b'=' as u16) | ((sep_attr as u16) << 8);
            core::ptr::write_volatile(vga.add(18 * 80 + col), w);
        }

        // Row 19: status line
        let status = b"All 16 Catppuccin Mocha palette colors -- verify each index matches the named color";
        for (i, &ch) in status.iter().enumerate() {
            let w: u16 = (ch as u16) | ((0x07 as u16) << 8);
            core::ptr::write_volatile(vga.add(19 * 80 + i), w);
        }

        early_print("[DISPLAY] Test pattern drawn (16-color palette)\n");
    }
}
