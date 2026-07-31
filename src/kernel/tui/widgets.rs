//! Widgets — Reusable TUI components that render into a Buffer.
//!
//! Every widget takes &mut Buffer and a Rect. No pass-by-value of large structs.

use super::buffer::{Buffer, WIDTH};
use super::geometry::Rect;
use super::theme::{Style, Theme};

/// Trait for anything that can draw itself into a buffer region.
pub trait Widget {
    fn render(&self, area: Rect, buf: &mut Buffer, theme: &Theme);
}

// ═══════════════════════════════════════════════════════════════
// Block — bordered container with optional title
// ═══════════════════════════════════════════════════════════════

pub struct Block {
    pub title: [u8; 32],
    pub title_len: usize,
    pub border: bool,
    pub border_style: Style,
    pub title_style: Style,
}

impl Block {
    pub fn new(title: &str) -> Self {
        let mut t = [0u8; 32];
        let len = title.len().min(31);
        t[..len].copy_from_slice(title.as_bytes());
        Block {
            title: t,
            title_len: len,
            border: true,
            border_style: Style::new(0x08, 0x00),
            title_style: Style::new(0x0B, 0x00),
        }
    }

    pub fn border_style(mut self, s: Style) -> Self {
        self.border_style = s;
        self
    }

    pub fn title_style(mut self, s: Style) -> Self {
        self.title_style = s;
        self
    }

    /// Inner area (inside borders).
    pub fn inner_area(&self, area: Rect) -> Rect {
        if self.border {
            area.inner()
        } else {
            area
        }
    }
}

impl Widget for Block {
    fn render(&self, area: Rect, buf: &mut Buffer, _theme: &Theme) {
        if !self.border { return; }
        if area.width < 2 || area.height < 2 { return; }

        let s = self.border_style;
        let w = area.width;
        let h = area.height;
        let x = area.x;
        let y = area.y;

        // Top border: ╔═══ Title ═══╗
        buf.set_cell(x, y, 0xC9, s);                           // ╔
        buf.hline(x + 1, y, w - 2, 0xCD, s);                  // ═
        buf.set_cell(x + w - 1, y, 0xBB, s);                  // ╗

        // Title overlay on top border
        if self.title_len > 0 && w > 4 {
            let title_x = x + 2;
            let max_title = (w as usize - 4).min(self.title_len);
            for i in 0..max_title {
                buf.set_cell(title_x + i as u16, y, self.title[i], self.title_style);
            }
        }

        // Bottom border: ╚═══════════╝
        buf.set_cell(x, y + h - 1, 0xC8, s);                  // ╚
        buf.hline(x + 1, y + h - 1, w - 2, 0xCD, s);          // ═
        buf.set_cell(x + w - 1, y + h - 1, 0xBC, s);          // ╝

        // Left and right borders
        for row in 1..(h - 1) {
            buf.set_cell(x, y + row, 0xBA, s);                 // ║
            buf.set_cell(x + w - 1, y + row, 0xBA, s);        // ║
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// Paragraph — multi-line text inside an area
// ═══════════════════════════════════════════════════════════════

pub struct Paragraph {
    pub lines: [[u8; 80]; 32],
    pub line_count: usize,
    pub style: Style,
    pub scroll: usize,
}

impl Paragraph {
    pub fn new() -> Self {
        Paragraph {
            lines: [[0u8; 80]; 32],
            line_count: 0,
            style: Style::new(0x07, 0x00),
            scroll: 0,
        }
    }

    pub fn push_line(&mut self, text: &str) {
        if self.line_count >= 32 { return; }
        let len = text.len().min(79);
        let line = &mut self.lines[self.line_count];
        line[..len].copy_from_slice(text.as_bytes());
        line[len] = 0; // null terminator
        self.line_count += 1;
    }

    pub fn clear(&mut self) {
        self.line_count = 0;
        self.scroll = 0;
    }
}

impl Widget for Paragraph {
    fn render(&self, area: Rect, buf: &mut Buffer, _theme: &Theme) {
        let inner = area.inner();
        let visible_rows = inner.height as usize;

        for row in 0..visible_rows {
            let line_idx = row + self.scroll;
            if line_idx >= self.line_count { break; }

            let line = &self.lines[line_idx];
            // Find end of line (null or 80)
            let mut end = 0;
            while end < 80 && line[end] != 0 { end += 1; }

            let text_len = end.min(inner.width as usize);
            for col in 0..text_len {
                let ch = line[col];
                if ch != 0 {
                    buf.set_cell(
                        inner.x + col as u16,
                        inner.y + row as u16,
                        ch,
                        self.style,
                    );
                }
            }
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// List — selectable list of items
// ═══════════════════════════════════════════════════════════════

pub struct List {
    pub items: [&'static str; 32],
    pub item_count: usize,
    pub selected: usize,
    pub style: Style,
    pub selected_style: Style,
}

impl List {
    pub fn new() -> Self {
        List {
            items: ["", "", "", "", "", "", "", "", "", "", "", "", "", "", "", "",
                    "", "", "", "", "", "", "", "", "", "", "", "", "", "", "", ""],
            item_count: 0,
            selected: 0,
            style: Style::new(0x07, 0x00),
            selected_style: Style::new(0x0F, 0x01),
        }
    }

    pub fn push(&mut self, item: &'static str) {
        if self.item_count < 32 {
            self.items[self.item_count] = item;
            self.item_count += 1;
        }
    }
}

impl Widget for List {
    fn render(&self, area: Rect, buf: &mut Buffer, _theme: &Theme) {
        let inner = area.inner();
        let visible = inner.height as usize;

        for row in 0..visible {
            if row >= self.item_count { break; }
            let style = if row == self.selected { self.selected_style } else { self.style };
            let item = self.items[row];
            let len = item.len().min(inner.width as usize);
            for col in 0..len {
                buf.set_cell(
                    inner.x + col as u16,
                    inner.y + row as u16,
                    item.as_bytes()[col],
                    style,
                );
            }
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// TabBar — horizontal tab strip
// ═══════════════════════════════════════════════════════════════

pub struct TabBar {
    pub tabs: [[u8; 16]; 8],
    pub tab_lens: [u8; 8],
    pub tab_count: usize,
    pub active: usize,
}

impl TabBar {
    pub fn new() -> Self {
        TabBar {
            tabs: [[0u8; 16]; 8],
            tab_lens: [0; 8],
            tab_count: 0,
            active: 0,
        }
    }

    pub fn add_tab(&mut self, name: &str) {
        if self.tab_count >= 8 { return; }
        let len = name.len().min(15);
        self.tabs[self.tab_count][..len].copy_from_slice(name.as_bytes());
        self.tab_lens[self.tab_count] = len as u8;
        self.tab_count += 1;
    }
}

impl Widget for TabBar {
    fn render(&self, area: Rect, buf: &mut Buffer, theme: &Theme) {
        let mut cx = area.x + 1;

        for i in 0..self.tab_count {
            let name_len = self.tab_lens[i] as usize;
            let tab_w = name_len as u16 + 2; // padding

            if cx + tab_w > area.x + area.width { break; }

            let style = if i == self.active {
                Style::new(theme.highlight_fg, theme.highlight_bg)
            } else {
                theme.text()
            };

            // Tab content
            buf.set_cell(cx, area.y, b'[', style);
            for j in 0..name_len {
                buf.set_cell(cx + 1 + j as u16, area.y, self.tabs[i][j], style);
            }
            buf.set_cell(cx + 1 + name_len as u16, area.y, b']', style);

            cx += tab_w + 1;
        }

        // "+" new tab button
        if cx + 2 <= area.x + area.width {
            buf.set_cell(cx, area.y, b'+', theme.accent_style());
        }
    }
}
