use super::super::color::Color;
use super::super::framebuffer::Framebuffer;
use super::super::draw;
use super::super::font;
use super::super::theme::Theme;

pub enum ButtonVariant {
    Filled,
    Outline,
    Ghost,
    Destructive,
}

pub enum ButtonSize {
    Xs,
    Sm,
    Default,
    Lg,
}

impl ButtonSize {
    fn height(&self) -> f32 {
        match self {
            ButtonSize::Xs => 24.0,
            ButtonSize::Sm => 32.0,
            ButtonSize::Default => 36.0,
            ButtonSize::Lg => 40.0,
        }
    }
}

pub struct Button {
    pub x: f32,
    pub y: f32,
    pub text: &'static str,
    pub variant: ButtonVariant,
    pub size: ButtonSize,
    pub enabled: bool,
    pub hovered: bool,
}

impl Button {
    pub fn new(x: f32, y: f32, text: &'static str) -> Self {
        Button {
            x,
            y,
            text,
            variant: ButtonVariant::Filled,
            size: ButtonSize::Default,
            enabled: true,
            hovered: false,
        }
    }

    pub fn width(&self) -> f32 {
        self.text.len() as f32 * 8.0 + 16.0
    }

    pub fn height(&self) -> f32 {
        self.size.height()
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.width() &&
        py >= self.y && py < self.y + self.height()
    }

    pub fn draw(&self, fb: &mut Framebuffer, theme: &Theme) {
        let w = self.width();
        let h = self.height();
        let radius = h / 2.0;
        
        let (bg, fg) = match self.variant {
            ButtonVariant::Filled => {
                if self.hovered {
                    (theme.hover(theme.primary), theme.primary_foreground)
                } else {
                    (theme.primary, theme.primary_foreground)
                }
            }
            ButtonVariant::Outline => {
                let bg = if self.hovered {
                    theme.muted
                } else {
                    Color::TRANSPARENT
                };
                (bg, theme.primary)
            }
            ButtonVariant::Ghost => {
                let bg = if self.hovered {
                    theme.muted
                } else {
                    Color::TRANSPARENT
                };
                (bg, theme.foreground)
            }
            ButtonVariant::Destructive => {
                if self.hovered {
                    (theme.hover(theme.destructive), Color::WHITE)
                } else {
                    (theme.destructive, Color::WHITE)
                }
            }
        };

        // Draw background
        if bg.a > 0 {
            draw::fill_rounded_rect(fb, self.x, self.y, w, h, radius, bg);
        }

        // Draw border for Outline variant
        if matches!(self.variant, ButtonVariant::Outline) {
            draw::stroke_rect(fb, self.x, self.y, w, h, theme.primary);
        }

        // Draw text
        let text_x = self.x + 8.0;
        let text_y = self.y + (h - 16.0) / 2.0;
        font::draw_string(fb, self.text, text_x as u32, text_y as u32, fg, Color::TRANSPARENT);
    }
}