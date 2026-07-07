//! Block widget — bordered container with title (Ratatui-style)
//!
//! Draws borders (plain, rounded, double) around an area with optional
//! title text, providing the foundation for all other widgets.

use crate::kernel::gpu::buffer::{Buffer, Cell};
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::layout::Rect;
use crate::kernel::gpu::theme;

/// Which borders to draw
#[derive(Clone, Copy)]
pub struct Borders(u8);

impl Borders {
    pub const TOP: Borders = Borders(0b0001);
    pub const RIGHT: Borders = Borders(0b0010);
    pub const BOTTOM: Borders = Borders(0b0100);
    pub const LEFT: Borders = Borders(0b1000);
    pub const ALL: Borders = Borders(0b1111);
    pub const NONE: Borders = Borders(0b0000);

    pub const fn contains(self, other: Borders) -> bool {
        (self.0 & other.0) != 0
    }
}

/// A bordered container widget
pub struct Block<'a> {
    pub title: &'a str,
    pub borders: Borders,
    pub border_style: [Color; 2], // [border_color, title_color]
    pub style: [Color; 2],        // [bg, fg]
}

impl<'a> Block<'a> {
    pub fn new() -> Self {
        Block {
            title: "",
            borders: Borders::ALL,
            border_style: [theme::BORDER, theme::FG],
            style: [theme::BG, theme::FG],
        }
    }

    pub fn title(mut self, t: &'a str) -> Self { self.title = t; self }
    pub fn borders(mut self, b: Borders) -> Self { self.borders = b; self }
    pub fn border_color(mut self, c: Color) -> Self { self.border_style[0] = c; self }
    pub fn title_color(mut self, c: Color) -> Self { self.border_style[1] = c; self }
    pub fn bg(mut self, c: Color) -> Self { self.style[0] = c; self }
    pub fn fg(mut self, c: Color) -> Self { self.style[1] = c; self }

    /// Draw the block into the buffer at the given area.
    /// Returns the inner area (inside borders) for content rendering.
    pub fn render(&self, area: Rect, buf: &mut Buffer) -> Rect {
        let bc = self.border_style[0];
        let tc = self.border_style[1];
        let bg = self.style[0];

        // Fill entire area with background
        buf.fill_rect(area.x, area.y, area.w, area.h, b' ', Color::rgb(200, 200, 200), bg);

        let w = area.w;
        let h = area.h;

        if h < 2 || w < 2 {
            return Rect::new(area.x + 1, area.y + 1, w.saturating_sub(2), h.saturating_sub(2));
        }

        // Top border
        if self.borders.contains(Borders::TOP) {
            // Top-left corner
            buf.set_cell(area.x, area.y, Cell::new(b'+', bc, bg));
            // Top edge
            for x in (area.x + 1)..(area.x + w - 1) {
                buf.set_cell(x, area.y, Cell::new(b'-', bc, bg));
            }
            // Top-right corner
            buf.set_cell(area.x + w - 1, area.y, Cell::new(b'+', bc, bg));

            // Title on top border
            if !self.title.is_empty() && w > 4 {
                let title_x = area.x + 3;
                let max_title_len = w.saturating_sub(6);
                let title_len = self.title.len().min(max_title_len);
                for (i, &ch) in self.title.as_bytes()[..title_len].iter().enumerate() {
                    buf.set_cell(title_x + i, area.y, Cell::new(ch, tc, bg));
                }
            }
        }

        // Bottom border
        if self.borders.contains(Borders::BOTTOM) {
            buf.set_cell(area.x, area.y + h - 1, Cell::new(b'+', bc, bg));
            for x in (area.x + 1)..(area.x + w - 1) {
                buf.set_cell(x, area.y + h - 1, Cell::new(b'-', bc, bg));
            }
            buf.set_cell(area.x + w - 1, area.y + h - 1, Cell::new(b'+', bc, bg));
        }

        // Left border
        if self.borders.contains(Borders::LEFT) {
            for y in (area.y + 1)..(area.y + h - 1) {
                buf.set_cell(area.x, y, Cell::new(b'|', bc, bg));
            }
        }

        // Right border
        if self.borders.contains(Borders::RIGHT) {
            for y in (area.y + 1)..(area.y + h - 1) {
                buf.set_cell(area.x + w - 1, y, Cell::new(b'|', bc, bg));
            }
        }

        // Return inner area
        let has_top = self.borders.contains(Borders::TOP) as usize;
        let has_bottom = self.borders.contains(Borders::BOTTOM) as usize;
        let has_left = self.borders.contains(Borders::LEFT) as usize;
        let has_right = self.borders.contains(Borders::RIGHT) as usize;

        Rect::new(
            area.x + has_left,
            area.y + has_top,
            area.w.saturating_sub(has_left + has_right),
            area.h.saturating_sub(has_top + has_bottom),
        )
    }
}

/// Draw a horizontal line in the buffer
pub fn hline(buf: &mut Buffer, x: usize, y: usize, w: usize, ch: u8, color: Color) {
    let bg = Color::rgb(17, 17, 17);
    for i in 0..w {
        buf.set_cell(x + i, y, Cell::new(ch, color, bg));
    }
}

/// Draw a vertical line in the buffer
pub fn vline(buf: &mut Buffer, x: usize, y: usize, h: usize, ch: u8, color: Color) {
    let bg = Color::rgb(17, 17, 17);
    for i in 0..h {
        buf.set_cell(x, y + i, Cell::new(ch, color, bg));
    }
}
