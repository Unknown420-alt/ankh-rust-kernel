use super::super::color::Color;
use super::super::framebuffer::Framebuffer;
use super::super::draw;
use super::super::font;
use super::super::theme::Theme;

pub struct Input {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub placeholder: &'static str,
    pub value: [u8; 128],
    pub value_len: usize,
    pub focused: bool,
    pub cursor_pos: usize,
}

impl Input {
    pub fn new(x: f32, y: f32, w: f32, placeholder: &'static str) -> Self {
        Input {
            x,
            y,
            w,
            placeholder,
            value: [0; 128],
            value_len: 0,
            focused: false,
            cursor_pos: 0,
        }
    }

    pub fn height(&self) -> f32 {
        36.0
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w &&
        py >= self.y && py < self.y + self.height()
    }

    pub fn draw(&self, fb: &mut Framebuffer, theme: &Theme) {
        let h = self.height();
        let radius = 18.0;
        
        // Draw background
        draw::fill_rounded_rect(fb, self.x, self.y, self.w, h, radius, theme.input);
        
        // Draw focus ring
        if self.focused {
            draw::stroke_rect(fb, self.x - 1.0, self.y - 1.0, self.w + 2.0, h + 2.0, theme.ring);
        }
        
        // Draw text or placeholder
        let text_x = self.x + 8.0;
        let text_y = self.y + (h - 16.0) / 2.0;
        
        if self.value_len > 0 {
            if let Ok(s) = core::str::from_utf8(&self.value[..self.value_len]) {
                font::draw_string(fb, s, text_x as u32, text_y as u32, theme.foreground, Color::TRANSPARENT);
            }
        } else {
            font::draw_string(fb, self.placeholder, text_x as u32, text_y as u32, theme.muted_foreground, Color::TRANSPARENT);
        }
        
        // Draw cursor when focused
        if self.focused {
            let cursor_x = text_x + self.cursor_pos as f32 * 8.0;
            draw::hline(fb, cursor_x, self.y + 4.0, 1.0, theme.ring);
            draw::hline(fb, cursor_x, self.y + h - 5.0, 1.0, theme.ring);
            draw::vline(fb, cursor_x, self.y + 4.0, h - 8.0, theme.ring);
        }
    }

    pub fn insert_char(&mut self, ch: u8) {
        if self.value_len < 128 {
            // Shift right from cursor position
            for i in (self.cursor_pos..self.value_len).rev() {
                self.value[i + 1] = self.value[i];
            }
            self.value[self.cursor_pos] = ch;
            self.value_len += 1;
            self.cursor_pos += 1;
        }
    }

    pub fn backspace(&mut self) {
        if self.cursor_pos > 0 && self.value_len > 0 {
            // Shift left from cursor position
            for i in self.cursor_pos..self.value_len {
                self.value[i - 1] = self.value[i];
            }
            self.cursor_pos -= 1;
            self.value_len -= 1;
        }
    }

    pub fn clear(&mut self) {
        self.value_len = 0;
        self.cursor_pos = 0;
    }
}