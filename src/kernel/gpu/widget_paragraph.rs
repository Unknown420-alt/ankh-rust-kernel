//! Paragraph widget — multi-line text with styled spans
use crate::kernel::gpu::buffer::{Buffer, Cell};
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::layout::Rect;

/// A styled span of text
#[derive(Clone, Copy)]
pub struct Span {
    pub text: [u8; 128],
    pub len: usize,
    pub fg: Color,
    pub bg: Color,
}

impl Span {
    pub fn new(text: &str, fg: Color, bg: Color) -> Self {
        let mut buf = [0u8; 128];
        let len = text.len().min(127);
        buf[..len].copy_from_slice(text.as_bytes());
        Span { text: buf, len, fg, bg }
    }
}

/// A line of styled spans
#[derive(Clone, Copy)]
pub struct Line {
    pub spans: [Span; 16],
    pub count: usize,
}

impl Line {
    pub fn new() -> Self {
        Line { spans: [Span::new("", Color::rgb(200,200,200), Color::rgb(17,17,17)); 16], count: 0 }
    }

    pub fn push(mut self, span: Span) -> Self {
        if self.count < 16 {
            self.spans[self.count] = span;
            self.count += 1;
        }
        self
    }
}

/// Paragraph widget — renders styled lines into a buffer region
#[derive(Clone, Copy)]
pub struct Paragraph {
    pub lines: [Line; 30],
    pub count: usize,
}

impl Paragraph {
    pub fn new() -> Self {
        Paragraph { lines: [Line::new(); 30], count: 0 }
    }

    pub fn line(mut self, line: Line) -> Self {
        if self.count < 30 {
            self.lines[self.count] = line;
            self.count += 1;
        }
        self
    }

    /// Add a plain text line
    pub fn text(mut self, s: &str, fg: Color, bg: Color) -> Self {
        if self.count < 30 {
            self.lines[self.count] = Line::new().push(Span::new(s, fg, bg));
            self.count += 1;
        }
        self
    }

    /// Render the paragraph into a buffer at the given area
    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        let bg = Color::rgb(17, 17, 17);
        // Clear area
        buf.fill_rect(area.x, area.y, area.w, area.h, b' ', Color::rgb(200, 200, 200), bg);

        for (row, line) in self.lines.iter().enumerate() {
            if row >= area.h { break; }
            let mut col = 0;
            for span in line.spans.iter().take(line.count) {
                for &ch in span.text[..span.len].iter() {
                    if col >= area.w { break; }
                    if ch == b'\n' { col = 0; /* skip to next row handled by line loop */ break; }
                    buf.set_cell(area.x + col, area.y + row, Cell::new(ch, span.fg, span.bg));
                    col += 1;
                }
            }
        }
    }
}
