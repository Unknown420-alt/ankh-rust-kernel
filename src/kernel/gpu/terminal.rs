//! Terminal Widget — text rendering for both VGA text mode and framebuffer graphics mode
//!
//! In text mode: writes char+attr to 0xB8000.
//! In graphics mode: renders glyphs via bitmap font to the framebuffer.

use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::draw::Rect;

const MAX_COLS: usize = 80;
const MAX_ROWS: usize = 30;
const CELL_W: u32 = 8;
const CELL_H: u32 = 16;

/// VGA 4-bit color index to RGB Color
fn vga_to_color(idx: u8) -> Color {
    match idx & 0x0F {
        0x00 => Color::rgb(0, 0, 0),
        0x01 => Color::rgb(0, 0, 170),
        0x02 => Color::rgb(0, 170, 0),
        0x03 => Color::rgb(0, 170, 170),
        0x04 => Color::rgb(170, 0, 0),
        0x05 => Color::rgb(170, 0, 170),
        0x06 => Color::rgb(170, 85, 0),
        0x07 => Color::rgb(170, 170, 170),
        0x08 => Color::rgb(85, 85, 85),
        0x09 => Color::rgb(85, 85, 255),
        0x0A => Color::rgb(85, 255, 85),
        0x0B => Color::rgb(85, 255, 255),
        0x0C => Color::rgb(255, 85, 85),
        0x0D => Color::rgb(255, 85, 255),
        0x0E => Color::rgb(255, 255, 85),
        0x0F => Color::rgb(255, 255, 255),
        _ => Color::BLACK,
    }
}

pub struct TerminalWidget {
    pub bounds: Rect,
    pub rows: usize,
    pub cols: usize,
    pub cursor_row: usize,
    pub cursor_col: usize,
    pub scroll_offset: usize,
    pub dirty: bool,
    pub screen: [[(u8, u8, u8); MAX_COLS]; MAX_ROWS],
}

impl TerminalWidget {
    pub fn new(x: f32, y: f32, cols: usize, rows: usize) -> Self {
        crate::kernel::io::early_print("[TERM] new() called\n");
        let mut tw = TerminalWidget {
            bounds: Rect::new(x, y, cols as f32 * CELL_W as f32, rows as f32 * CELL_H as f32),
            rows, cols,
            cursor_row: 0, cursor_col: 0,
            scroll_offset: 0, dirty: true,
            screen: [[(0u8, 0u8, 0u8); MAX_COLS]; MAX_ROWS],
        };
        for row in 0..rows {
            for col in 0..cols {
                tw.screen[row][col] = (b' ', 0x07, 0x00);
            }
        }
        tw
    }

    pub fn write_char(&mut self, ch: u8, fg: u8, bg: u8) {
        match ch {
            b'\n' => {
                self.cursor_col = 0;
                self.cursor_row += 1;
            }
            b'\r' => { self.cursor_col = 0; }
            0x08 => {
                if self.cursor_col > 0 {
                    self.cursor_col -= 1;
                    self.screen[self.cursor_row][self.cursor_col] = (b' ', 0x07, 0x00);
                }
            }
            b'\t' => {
                let spaces = 8 - (self.cursor_col % 8);
                for _ in 0..spaces {
                    if self.cursor_col < self.cols {
                        self.screen[self.cursor_row][self.cursor_col] = (b' ', fg, bg);
                        self.cursor_col += 1;
                    }
                }
            }
            c if c >= 0x20 => {
                if self.cursor_col < self.cols && self.cursor_row < self.rows {
                    self.screen[self.cursor_row][self.cursor_col] = (c, fg, bg);
                    self.cursor_col += 1;
                }
            }
            _ => {}
        }
        if self.cursor_col >= self.cols {
            self.cursor_col = 0;
            self.cursor_row += 1;
        }
        while self.cursor_row >= self.scroll_offset + self.rows {
            self.scroll_offset += 1;
        }
        if self.cursor_row >= self.rows {
            self.scroll_lines();
            self.cursor_row = self.rows - 1;
        }
        self.dirty = true;
    }

    pub fn write_str(&mut self, s: &str, fg: u8, bg: u8) {
        for &ch in s.as_bytes() {
            self.write_char(ch, fg, bg);
        }
    }

    pub fn clear(&mut self) {
        for row in 0..self.rows {
            for col in 0..self.cols {
                self.screen[row][col] = (b' ', 0x07, 0x00);
            }
        }
        self.cursor_row = 0;
        self.cursor_col = 0;
        self.scroll_offset = 0;
        self.dirty = true;
    }

    fn scroll_lines(&mut self) {
        if self.scroll_offset < self.rows {
            // Move all lines up by one
            for row in 0..self.rows - 1 {
                for col in 0..self.cols {
                    self.screen[row][col] = self.screen[row + 1][col];
                }
            }
            for col in 0..self.cols {
                self.screen[self.rows - 1][col] = (b' ', 0x07, 0x00);
            }
        } else {
            self.scroll_offset += 1;
        }
    }

    /// Render the terminal. Detects VGA graphics mode vs text mode automatically.
    pub fn render(&mut self) {
        if !self.dirty { return; }
        self.dirty = false;

        if unsafe { crate::kernel::gpu::vesa::is_graphics() } {
            self.render_graphics();
        } else {
            self.render_text();
        }
    }

    /// Render to VGA text buffer at 0xB8000.
    fn render_text(&self) {
        for vis_row in 0..self.rows {
            let buf_row = vis_row + self.scroll_offset;
            for col in 0..self.cols {
                let (ch, fg, _bg) = if buf_row < self.rows {
                    self.screen[buf_row][col]
                } else {
                    (b' ', 0x07, 0x00)
                };
                let offset = vis_row * 160 + col * 2;
                unsafe {
                    core::ptr::write_volatile((0xB8000 + offset) as *mut u8, ch);
                    core::ptr::write_volatile((0xB8000 + offset + 1) as *mut u8, fg);
                }
            }
        }
        // H52: Cursor highlight — skip if cursor is scrolled out of view
        if self.cursor_col < self.cols && self.cursor_row >= self.scroll_offset
            && self.cursor_row - self.scroll_offset < self.rows {
            let cy = self.cursor_row - self.scroll_offset;
            let offset = cy * 160 + self.cursor_col * 2;
            unsafe {
                let attr_ptr = (0xB8000 + offset + 1) as *mut u8;
                let attr = core::ptr::read_volatile(attr_ptr);
                core::ptr::write_volatile(attr_ptr, attr ^ 0x0F);
            }
        }
    }

    /// Render to VGA framebuffer using bitmap font.
    fn render_graphics(&self) {
        let fb_base = unsafe { crate::kernel::gpu::display::FB_BASE };
        let stride = unsafe { crate::kernel::gpu::display::FB_STRIDE } as usize;
        let bpp = unsafe { crate::kernel::gpu::display::FB_BPP } as usize;
        if fb_base == 0 || stride == 0 || bpp == 0 { return; }

        // Background fill
        let bg = vga_to_color(0x00);
        for vis_row in 0..self.rows {
            let py = vis_row as u32 * CELL_H;
            for px in 0..self.cols as u32 * CELL_W {
                let offset = (py as usize * stride + px as usize * bpp) as usize;
                unsafe {
                    core::ptr::write_volatile((fb_base + offset) as *mut u8, bg.b);
                    core::ptr::write_volatile((fb_base + offset + 1) as *mut u8, bg.g);
                    core::ptr::write_volatile((fb_base + offset + 2) as *mut u8, bg.r);
                    if bpp == 4 {
                        core::ptr::write_volatile((fb_base + offset + 3) as *mut u8, 0xFF);
                    }
                }
            }
        }

        // Render characters
        for vis_row in 0..self.rows {
            let buf_row = vis_row + self.scroll_offset;
            for col in 0..self.cols {
                let (ch, fg_attr, _bg_attr) = if buf_row < self.rows {
                    self.screen[buf_row][col]
                } else {
                    (b' ', 0x07, 0x00)
                };
                if ch == b' ' { continue; }

                let fg = vga_to_color(fg_attr);
                let base_x = col as u32 * CELL_W;
                let base_y = vis_row as u32 * CELL_H;

                // Draw glyph from font bitmap
                let idx = (ch as usize) & 127;
                let glyph = &crate::kernel::gpu::font::FONT_8X16[idx];
                for row in 0..CELL_H {
                    let bits = glyph[row as usize];
                    if bits == 0 { continue; }
                    for bit in 0..8u32 {
                        if bits & (0x80 >> bit) != 0 {
                            let px = base_x + bit;
                            let py = base_y + row;
                            let offset = (py as usize * stride + px as usize * bpp) as usize;
                            unsafe {
                                core::ptr::write_volatile((fb_base + offset) as *mut u8, fg.b);
                                core::ptr::write_volatile((fb_base + offset + 1) as *mut u8, fg.g);
                                core::ptr::write_volatile((fb_base + offset + 2) as *mut u8, fg.r);
                                if bpp == 4 {
                                    core::ptr::write_volatile((fb_base + offset + 3) as *mut u8, 0xFF);
                                }
                            }
                        }
                    }
                }
            }
        }

        // Cursor block
        if self.cursor_col < self.cols {
            let cy = self.cursor_row - self.scroll_offset;
            let cx = self.cursor_col as u32;
            let cursor_color = vga_to_color(0x0A);
            for row in 0..CELL_H {
                let py = cy as u32 * CELL_H + row;
                let px = cx * CELL_W;
                let offset = (py as usize * stride + px as usize * bpp) as usize;
                unsafe {
                    core::ptr::write_volatile((fb_base + offset) as *mut u8, cursor_color.b);
                    core::ptr::write_volatile((fb_base + offset + 1) as *mut u8, cursor_color.g);
                    core::ptr::write_volatile((fb_base + offset + 2) as *mut u8, cursor_color.r);
                }
            }
        }
    }
}
