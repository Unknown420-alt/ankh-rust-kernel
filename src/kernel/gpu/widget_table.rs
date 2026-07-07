//! Table widget — grid of rows and columns for structured data
use crate::kernel::gpu::buffer::{Buffer, Cell};
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::layout::Rect;
use crate::kernel::gpu::theme;

/// A single cell in a table row
#[derive(Clone, Copy)]
pub struct TableCell {
    pub text: [u8; 64],
    pub len: usize,
    pub fg: Color,
}

impl TableCell {
    pub fn new(text: &str, fg: Color) -> Self {
        let mut buf = [0u8; 64];
        let len = text.len().min(63);
        buf[..len].copy_from_slice(text.as_bytes());
        TableCell { text: buf, len, fg }
    }

    pub fn plain(text: &str) -> Self {
        TableCell::new(text, theme::FG)
    }

    pub fn colored(text: &str, fg: Color) -> Self {
        TableCell::new(text, fg)
    }
}

/// A table row
#[derive(Clone, Copy)]
pub struct TableRow {
    pub cells: [TableCell; 8],
    pub count: usize,
    pub fg: Color,
    pub bg: Color,
}

impl TableRow {
    pub fn new() -> Self {
        TableRow {
            cells: [TableCell::new("", theme::FG); 8],
            count: 0,
            fg: theme::FG,
            bg: theme::BG,
        }
    }

    pub fn cell(mut self, cell: TableCell) -> Self {
        if self.count < 8 {
            self.cells[self.count] = cell;
            self.count += 1;
        }
        self
    }

    pub fn text(mut self, s: &str) -> Self {
        if self.count < 8 {
            self.cells[self.count] = TableCell::plain(s);
            self.count += 1;
        }
        self
    }

    pub fn colored(mut self, s: &str, fg: Color) -> Self {
        if self.count < 8 {
            self.cells[self.count] = TableCell::colored(s, fg);
            self.count += 1;
        }
        self
    }
}

/// Table widget with headers and data rows
#[derive(Clone, Copy)]
pub struct Table {
    pub header: TableRow,
    pub rows: [TableRow; 32],
    pub row_count: usize,
    pub col_widths: [usize; 8],
    pub selected: Option<usize>,
}

impl Table {
    pub fn new() -> Self {
        Table {
            header: TableRow::new(),
            rows: [TableRow::new(); 32],
            row_count: 0,
            col_widths: [10, 10, 10, 10, 10, 10, 10, 10],
            selected: None,
        }
    }

    pub fn header(mut self, h: TableRow) -> Self { self.header = h; self }

    pub fn row(mut self, r: TableRow) -> Self {
        if self.row_count < 32 {
            self.rows[self.row_count] = r;
            self.row_count += 1;
        }
        self
    }

    pub fn col_widths(mut self, widths: &[usize]) -> Self {
        for (i, &w) in widths.iter().enumerate().take(8) {
            self.col_widths[i] = w;
        }
        self
    }

    pub fn selected(mut self, s: usize) -> Self { self.selected = Some(s); self }

    /// Render the table into a buffer
    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        let bg = Color::rgb(17, 17, 17);
        buf.fill_rect(area.x, area.y, area.w, area.h, b' ', Color::rgb(200, 200, 200), bg);

        let mut row_y = 0;

        // Header row
        let mut col_x = 0;
        for ci in 0..self.header.count.min(8) {
            let cell = &self.header.cells[ci];
            let w = self.col_widths[ci].min(area.w.saturating_sub(col_x));
            for j in 0..w {
                if j < cell.len {
                    buf.set_cell(area.x + col_x + j, area.y + row_y,
                        Cell::new(cell.text[j], theme::DIM, bg));
                }
            }
            col_x += w;
        }
        row_y += 1;

        // Separator
        if row_y < area.h {
            for x in 0..area.w {
                buf.set_cell(area.x + x, area.y + row_y, Cell::new(b'-', theme::BORDER, bg));
            }
            row_y += 1;
        }

        // Data rows
        for ri in 0..self.row_count {
            if row_y >= area.h { break; }
            let is_selected = self.selected == Some(ri);
            let row_bg = if is_selected { Color::rgb(40, 40, 60) } else { bg };

            let mut col_x = 0;
            for ci in 0..self.rows[ri].count.min(8) {
                let cell = &self.rows[ri].cells[ci];
                let w = self.col_widths[ci].min(area.w.saturating_sub(col_x));
                let fg = if is_selected { Color::rgb(255, 255, 255) } else { cell.fg };
                for j in 0..w {
                    if j < cell.len {
                        buf.set_cell(area.x + col_x + j, area.y + row_y,
                            Cell::new(cell.text[j], fg, row_bg));
                    }
                }
                col_x += w;
            }
            row_y += 1;
        }
    }
}
