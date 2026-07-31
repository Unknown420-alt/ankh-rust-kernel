use super::super::color::Color;
use super::super::framebuffer::Framebuffer;
use super::super::draw;
use super::super::font;
use super::super::theme::Theme;

pub struct Tooltip {
    pub text: &'static str,
    pub visible: bool,
    pub x: f32,
    pub y: f32,
}

impl Tooltip {
    pub fn new(text: &'static str) -> Self {
        Tooltip {
            text,
            visible: false,
            x: 0.0,
            y: 0.0,
        }
    }

    pub fn show_at(&mut self, x: f32, y: f32) {
        self.x = x;
        self.y = y - 28.0;
        self.visible = true;
    }

    pub fn hide(&mut self) {
        self.visible = false;
    }

    pub fn draw(&self, fb: &mut Framebuffer, theme: &Theme) {
        if !self.visible {
            return;
        }

        let text_w = self.text.len() as f32 * 8.0 + 16.0;
        let text_h = 24.0;
        let radius = 10.0;

        draw::fill_rounded_rect(fb, self.x, self.y, text_w, text_h, radius, theme.foreground);

        let text_x = self.x + 8.0;
        let text_y = self.y + (text_h - 16.0) / 2.0;
        font::draw_string(fb, self.text, text_x as u32, text_y as u32, theme.background, Color::TRANSPARENT);
    }
}
