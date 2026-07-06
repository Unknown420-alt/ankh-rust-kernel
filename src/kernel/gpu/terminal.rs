//! Terminal Widget — wraps ring3 shell interaction into a GUI component
//!
//! Renders the terminal output area, handles input, and forwards to the
//! ring3 shell via syscalls. This bridges the ring0 kernel shell and the
//! ring3 user shell.

use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::draw::Rect;
use crate::kernel::gpu::framebuffer::Framebuffer;

const MAX_COLS: usize = 80;
const MAX_ROWS: usize = 25;
const CELL_W: f32 = 8.0;
const CELL_H: f32 = 16.0;

/// Terminal widget — renders a text terminal with cursor and scrolling.
pub struct TerminalWidget {
    pub bounds: Rect,
    pub rows: usize,
    pub cols: usize,
    pub cursor_row: usize,
    pub cursor_col: usize,
    pub scroll_offset: usize,
    pub dirty: bool,

    // Screen buffer: each cell is (char, fg, bg)
    pub screen: [[(u8, u8, u8); MAX_COLS]; MAX_ROWS],
}

impl TerminalWidget {
    pub fn new(x: f32, y: f32, cols: usize, rows: usize) -> Self {
        let mut tw = TerminalWidget {
            bounds: Rect::new(x, y, cols as f32 * CELL_W, rows as f32 * CELL_H),
            rows, cols,
            cursor_row: 0, cursor_col: 0,
            scroll_offset: 0,
            dirty: true,
            screen: [[(0u8, 0u8, 0u8); MAX_COLS]; MAX_ROWS],
        };
        for row in 0..rows {
            for col in 0..cols {
                tw.screen[row][col] = (b' ', 0x07, 0x00);
            }
        }
        tw
    }

    /// Write a character at the cursor position and advance.
    pub fn write_char(&mut self, ch: u8, fg: u8, bg: u8) {
        if ch == b'\n' {
            self.cursor_col = 0;
            self.cursor_row += 1;
        } else if ch == b'\r' {
            self.cursor_col = 0;
        } else if ch == 0x08 { // backspace
            if self.cursor_col > 0 {
                self.cursor_col -= 1;
                self.screen[self.cursor_row][self.cursor_col] = (b' ', 0x07, 0x00);
            }
        } else {
            if self.cursor_col < self.cols && self.cursor_row < self.rows {
                self.screen[self.cursor_row][self.cursor_col] = (ch, fg, bg);
                self.cursor_col += 1;
            }
        }
        // Auto-scroll when cursor goes below visible area
        if self.cursor_row >= self.scroll_offset + self.rows {
            self.scroll_offset = self.cursor_row - self.rows + 1;
        }
        self.dirty = true;
    }

    /// Write a string to the terminal.
    pub fn write_str(&mut self, s: &str, fg: u8, bg: u8) {
        for &ch in s.as_bytes() {
            self.write_char(ch, fg, bg);
        }
    }

    /// Clear the terminal screen.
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

    /// Render the terminal to a framebuffer.
    pub fn render(&mut self, fb: &mut Framebuffer) {
        let x0 = self.bounds.x as u32;
        let y0 = self.bounds.y as u32;

        // Terminal background
        crate::kernel::gpu::draw::fill_rounded_rect(
            fb, self.bounds.x, self.bounds.y, self.bounds.w, self.bounds.h,
            0.0, Color::rgb(12, 12, 16));

        // Render visible rows
        for vis_row in 0..self.rows {
            let buf_row = vis_row + self.scroll_offset;
            if buf_row >= self.rows { break; }
            for col in 0..self.cols {
                let (ch, fg, _bg) = self.screen[buf_row][col];
                // In VGA text mode, we write char + attribute to 0xB8000
                let offset = (y0 + vis_row as u32) * 160 + (x0 + col as u32) * 2;
                unsafe {
                    let base = 0xB8000usize;
                    core::ptr::write_volatile((base + offset as usize) as *mut u8, ch);
                    core::ptr::write_volatile((base + offset as usize + 1) as *mut u8, fg);
                }
            }
        }

        // Cursor blink (always visible for now)
        if self.cursor_col < self.cols && self.cursor_row < self.rows {
            let cx = x0 + self.cursor_col as u32;
            let cy = (self.cursor_row as i32 - self.scroll_offset as i32) as u32;
            if cy < self.rows as u32 {
                let offset = cy * 160 + cx * 2;
                unsafe {
                    let base = 0xB8000usize;
                    let attr_ptr = (base + offset as usize + 1) as *mut u8;
                    let attr = core::ptr::read_volatile(attr_ptr);
                    core::ptr::write_volatile(attr_ptr, attr ^ 0x0F);
                }
            }
        }

        self.dirty = false;
    }
}
