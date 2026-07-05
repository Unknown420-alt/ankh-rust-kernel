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

/// Initialize VGA text mode framebuffer pointer
pub fn init() {
    unsafe {
        FB_BASE = 0xB8000;
        FB_WIDTH = 80;
        FB_HEIGHT = 25;
        FB_STRIDE = 160;
        FB_BPP = 2;
        FB_INITIALIZED = true;
    }
    early_print("[DISPLAY] VGA text mode 80x25 at 0xB8000\n");
}

/// Write a colored character to the VGA text buffer
pub unsafe fn put_char(col: u32, row: u32, ch: u8, fg: Color, bg: Color) {
    if col >= FB_WIDTH || row >= FB_HEIGHT { return; }
    let offset = (row * FB_STRIDE + col * 2) as usize;
    let attr = (bg.b << 4) | (fg.b << 1) | fg.g;
    core::ptr::write_volatile((FB_BASE + offset) as *mut u8, ch);
    core::ptr::write_volatile((FB_BASE + offset + 1) as *mut u8, attr);
}

/// Write a string to the VGA text buffer at a given position
pub unsafe fn put_str(col: u32, row: u32, s: &str, fg: Color, bg: Color) {
    for (i, ch) in s.bytes().enumerate() {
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

/// Clear the entire screen
pub unsafe fn clear_screen() {
    for i in 0..(80 * 25) {
        core::ptr::write_volatile((0xB8000 + i * 2) as *mut u8, b' ');
        core::ptr::write_volatile((0xB8000 + i * 2 + 1) as *mut u8, 0x07);
    }
}

/// Draw a test pattern on VGA text buffer to prove display works.
/// Pattern persists until kernel shell starts.
pub fn draw_test_pattern() {
    unsafe {
        if !FB_INITIALIZED { return; }
        // Row 0: colored blocks
        let colors = [Color::RED, Color::GREEN, Color::BLUE, Color::ANKH_BLUE, Color::WHITE];
        for col in 0..80u32 {
            let c = colors[(col / 16) as usize % colors.len()];
            put_char(col, 0, b'#', c, Color::BLACK);
        }
        // Row 1: gradient
        for col in 0..80u32 {
            let brightness = (col * 255 / 80) as u8;
            put_char(col, 1, b'=', Color::rgb(brightness, brightness, brightness), Color::BLACK);
        }
        // Row 2: ANKH banner
        put_str(28, 2, "ANKH OS Graphics Test Pattern", Color::ANKH_BLUE, Color::BLACK);
        early_print("[DISPLAY] Test pattern drawn\n");
    }
}
