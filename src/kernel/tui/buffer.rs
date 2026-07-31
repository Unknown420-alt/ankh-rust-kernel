//! Buffer — 80x30 VGA text cell grid with diff-based flush.
//!
//! CRITICAL: This struct is NOT Copy. All functions take &mut self.
//! The prev[] array enables dirty-diffing: only changed cells hit VGA memory.

use super::theme::Style;
pub use super::theme::Style as StyleReExport;

pub const WIDTH: usize = 80;
pub const HEIGHT: usize = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ch: u8,
    pub style: Style,
}

impl Cell {
    pub const fn empty() -> Self {
        Cell { ch: b' ', style: Style::new(0x07, 0x00) }
    }

    pub const fn new(ch: u8, style: Style) -> Self {
        Cell { ch, style }
    }
}

// Cell IS Copy (derived above) — used for the prev/cells diff arrays.
// The Buffer struct itself is NOT Copy to prevent accidental stack copies.
pub struct Buffer {
    pub cells: [Cell; WIDTH * HEIGHT],
    pub prev: [Cell; WIDTH * HEIGHT],
    pub dirty: [bool; HEIGHT],
}

impl Buffer {
    /// Create a zeroed buffer (all spaces, default style).
    pub fn new() -> Self {
        const CELL: Cell = Cell::empty();
        Buffer {
            cells: [CELL; WIDTH * HEIGHT],
            prev: [CELL; WIDTH * HEIGHT],
            dirty: [true; HEIGHT], // all dirty on first flush
        }
    }

    /// Clear entire buffer to a single style.
    pub fn clear(&mut self, style: Style) {
        for y in 0..HEIGHT {
            let row_start = y * WIDTH;
            for x in 0..WIDTH {
                let idx = row_start + x;
                self.cells[idx] = Cell::new(b' ', style);
                // Invalidate prev so the cell-by-cell diff in flush_to_vga()
                // doesn't skip newly-written cells that happen to match
                // the old prev value (e.g. when clear style == init style).
                self.prev[idx].ch = 0xFF;
                self.prev[idx].style = Style::new(0xFF, 0xFF);
            }
            self.dirty[y] = true;
        }
    }

    /// Set a single cell. Bounds-checked.
    #[inline]
    pub fn set_cell(&mut self, x: u16, y: u16, ch: u8, style: Style) {
        let ux = x as usize;
        let uy = y as usize;
        if ux < WIDTH && uy < HEIGHT {
            let idx = uy * WIDTH + ux;
            self.cells[idx].ch = ch;
            self.cells[idx].style = style;
            self.dirty[uy] = true;
        }
    }

    /// Write a string at (x, y) with given style. Truncates at edge.
    pub fn set_str(&mut self, x: u16, y: u16, s: &str, style: Style) {
        let mut cx = x;
        for &ch in s.as_bytes() {
            if cx as usize >= WIDTH { break; }
            self.set_cell(cx, y, ch, style);
            cx += 1;
        }
    }

    /// Write a byte slice at (x, y) with given style.
    pub fn set_bytes(&mut self, x: u16, y: u16, bytes: &[u8], style: Style) {
        let mut cx = x;
        for &ch in bytes {
            if cx as usize >= WIDTH { break; }
            self.set_cell(cx, y, ch, style);
            cx += 1;
        }
    }

    /// Draw a horizontal line of characters.
    pub fn hline(&mut self, x: u16, y: u16, w: u16, ch: u8, style: Style) {
        for i in 0..w {
            self.set_cell(x + i, y, ch, style);
        }
    }

    /// Draw a vertical line of characters.
    pub fn vline(&mut self, x: u16, y: u16, h: u16, ch: u8, style: Style) {
        for i in 0..h {
            self.set_cell(x, y + i, ch, style);
        }
    }

    /// Fill a rectangular region with a character and style.
    pub fn fill_rect(&mut self, area: super::geometry::Rect, ch: u8, style: Style) {
        for y in 0..area.height {
            for x in 0..area.width {
                self.set_cell(area.x + x, area.y + y, ch, style);
            }
        }
    }

    /// VGA text mode only has 25 visible rows (80x25).
    const VGA_ROWS: usize = 25;

    /// Diff against prev[] and write only changed cells to VGA at 0xB8000.
    /// This is the ONLY function that touches hardware.
    /// BUG FIX: Clamp flush to VGA_ROWS (25) — buffer HEIGHT is 30 but VGA
    /// hardware only displays 25 rows. Writing past row 24 hits adjacent memory.
    pub fn flush_to_vga(&mut self) {
        let vga = 0xB8000 as *mut u16;
        let rows = HEIGHT.min(Self::VGA_ROWS);
        for y in 0..rows {
            if !self.dirty[y] { continue; }
            self.dirty[y] = false;
            let row_start = y * WIDTH;
            for x in 0..WIDTH {
                let idx = row_start + x;
                let cell = &self.cells[idx];
                let prev = &self.prev[idx];
                // Skip unchanged cells
                if cell.ch == prev.ch && cell.style == prev.style {
                    continue;
                }
                let attr = cell.style.to_attr();
                let vga_word = (cell.ch as u16) | ((attr as u16) << 8);
                unsafe {
                    core::ptr::write_volatile(vga.add(idx), vga_word);
                }
                // Update prev — requires copy since Cell is not Copy via Buffer
                self.prev[idx].ch = cell.ch;
                self.prev[idx].style = cell.style;
            }
        }
    }

    /// Force a full redraw by marking all rows dirty and resetting prev to differ.
    pub fn force_redraw(&mut self) {
        for y in 0..HEIGHT {
            self.dirty[y] = true;
        }
        // Overwrite prev with a sentinel that differs from any cell
        // so the diff algorithm will write every cell to VGA
        for i in 0..(WIDTH * HEIGHT) {
            self.prev[i].ch = 0xFF; // invalid char — guarantees diff triggers
            self.prev[i].style = Style::new(0xFF, 0xFF);
        }
    }
}
