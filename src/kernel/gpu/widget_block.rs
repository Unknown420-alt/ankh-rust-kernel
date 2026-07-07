//! Block widget — bordered container with title
use crate::kernel::gpu::buffer::{Buffer, Cell};
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::layout::Rect;
use crate::kernel::gpu::theme;

#[derive(Clone, Copy)]
pub struct Borders(u8);

impl Borders {
    pub const TOP: Borders = Borders(0b0001);
    pub const RIGHT: Borders = Borders(0b0010);
    pub const BOTTOM: Borders = Borders(0b0100);
    pub const LEFT: Borders = Borders(0b1000);
    pub const ALL: Borders = Borders(0b1111);
    pub const NONE: Borders = Borders(0b0000);
    pub const fn contains(self, other: Borders) -> bool { (self.0 & other.0) != 0 }
}

/// Bordered container — renders borders with optional title and returns inner area.
pub struct Block {
    pub title: [u8; 48],
    pub title_len: usize,
    pub borders: Borders,
    pub border_color: Color,
    pub title_color: Color,
    pub bg: Color,
}

impl Block {
    pub fn new() -> Self {
        Block {
            title: [0u8; 48], title_len: 0,
            borders: Borders::ALL,
            border_color: theme::BORDER, title_color: theme::FG,
            bg: theme::BG,
        }
    }

    pub fn title_str(mut self, s: &str) -> Self {
        let len = s.len().min(47);
        self.title[..len].copy_from_slice(s.as_bytes());
        self.title_len = len;
        self
    }

    pub fn border_color(mut self, c: Color) -> Self { self.border_color = c; self }
    pub fn title_color(mut self, c: Color) -> Self { self.title_color = c; self }
    pub fn bg(mut self, c: Color) -> Self { self.bg = c; self }

    /// Draw the block. Returns the inner content area.
    pub fn render(&self, area: Rect, buf: &mut Buffer) -> Rect {
        let bc = self.border_color;
        let tc = self.title_color;
        let bg = self.bg;

        // Fill background
        buf.fill_rect(area.x, area.y, area.w, area.h, b' ', theme::FG, bg);

        if area.h < 2 || area.w < 2 {
            return Rect::new(area.x + 1, area.y + 1, area.w.saturating_sub(2), area.h.saturating_sub(2));
        }

        // Top border with title
        if self.borders.contains(Borders::TOP) {
            buf.set_cell(area.x, area.y, Cell::new(b'+', bc, bg));
            for x in (area.x + 1)..(area.x + area.w - 1) {
                buf.set_cell(x, area.y, Cell::new(b'-', bc, bg));
            }
            buf.set_cell(area.x + area.w - 1, area.y, Cell::new(b'+', bc, bg));
            // Title
            if self.title_len > 0 && area.w > 4 {
                let tx = area.x + 3;
                let max_len = area.w.saturating_sub(6).min(self.title_len);
                for i in 0..max_len {
                    buf.set_cell(tx + i, area.y, Cell::new(self.title[i], tc, bg));
                }
            }
        }

        // Bottom
        if self.borders.contains(Borders::BOTTOM) {
            buf.set_cell(area.x, area.y + area.h - 1, Cell::new(b'+', bc, bg));
            for x in (area.x + 1)..(area.x + area.w - 1) {
                buf.set_cell(x, area.y + area.h - 1, Cell::new(b'-', bc, bg));
            }
            buf.set_cell(area.x + area.w - 1, area.y + area.h - 1, Cell::new(b'+', bc, bg));
        }

        // Left
        if self.borders.contains(Borders::LEFT) {
            for y in (area.y + 1)..(area.y + area.h - 1) {
                buf.set_cell(area.x, y, Cell::new(b'|', bc, bg));
            }
        }

        // Right
        if self.borders.contains(Borders::RIGHT) {
            for y in (area.y + 1)..(area.y + area.h - 1) {
                buf.set_cell(area.x + area.w - 1, y, Cell::new(b'|', bc, bg));
            }
        }

        let tl = self.borders.contains(Borders::TOP) as usize;
        let bl = self.borders.contains(Borders::BOTTOM) as usize;
        let ll = self.borders.contains(Borders::LEFT) as usize;
        let rl = self.borders.contains(Borders::RIGHT) as usize;

        Rect::new(area.x + ll, area.y + tl, area.w.saturating_sub(ll + rl), area.h.saturating_sub(tl + bl))
    }
}
