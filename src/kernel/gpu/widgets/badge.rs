use super::super::color::Color;
use super::super::framebuffer::Framebuffer;
use super::super::draw;
use super::super::font;
use super::super::theme::Theme;

pub enum BadgeVariant {
    Default,
    Secondary,
    Destructive,
    Outline,
}

pub struct Badge {
    pub text: &'static str,
    pub variant: BadgeVariant,
}

impl Badge {
    pub fn new(text: &'static str) -> Self {
        Badge {
            text,
            variant: BadgeVariant::Default,
        }
    }

    pub fn width(&self) -> f32 {
        self.text.len() as f32 * 8.0 + 8.0
    }

    pub fn height(&self) -> f32 {
        20.0
    }

    pub fn draw(&self, fb: &mut Framebuffer, x: f32, y: f32, theme: &Theme) {
        let w = self.width();
        let h = self.height();
        let radius = h / 2.0;
        
        let (bg, fg) = match self.variant {
            BadgeVariant::Default => (theme.primary, theme.primary_foreground),
            BadgeVariant::Secondary => (theme.secondary, theme.secondary_foreground),
            BadgeVariant::Destructive => (theme.destructive, Color::WHITE),
            BadgeVariant::Outline => (Color::TRANSPARENT, theme.foreground),
        };

        // Draw background
        if bg.a > 0 {
            draw::fill_rounded_rect(fb, x, y, w, h, radius, bg);
        }

        // Draw border for Outline variant
        if matches!(self.variant, BadgeVariant::Outline) {
            draw::stroke_rect(fb, x, y, w, h, theme.border);
        }

        // Draw text
        let text_x = x + 4.0;
        let text_y = y + (h - 16.0) / 2.0;
        font::draw_string(fb, self.text, text_x as u32, text_y as u32, fg, Color::TRANSPARENT);
    }
}