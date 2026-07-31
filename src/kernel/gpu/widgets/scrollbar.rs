use super::super::color::Color;
use super::super::framebuffer::Framebuffer;
use super::super::draw;
use super::super::theme::Theme;

pub struct Scrollbar {
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub content_height: f32,
    pub viewport_height: f32,
    pub scroll_offset: f32,
    pub thumb_hover: bool,
}

impl Scrollbar {
    pub fn new(x: f32, y: f32, h: f32) -> Self {
        Scrollbar {
            x,
            y,
            h,
            content_height: 0.0,
            viewport_height: 0.0,
            scroll_offset: 0.0,
            thumb_hover: false,
        }
    }

    pub fn thumb_height(&self) -> f32 {
        if self.content_height <= self.viewport_height {
            return 0.0;
        }
        let ratio = self.viewport_height / self.content_height;
        let height = ratio * self.h;
        if height < 20.0 { 20.0 } else { height }
    }

    pub fn thumb_y(&self) -> f32 {
        let thumb_h = self.thumb_height();
        if thumb_h == 0.0 {
            return self.y;
        }
        let scrollable = self.content_height - self.viewport_height;
        if scrollable <= 0.0 {
            return self.y;
        }
        let track = self.h - thumb_h;
        let ratio = self.scroll_offset / scrollable;
        self.y + ratio * track
    }

    pub fn draw(&self, fb: &mut Framebuffer, theme: &Theme) {
        let thumb_h = self.thumb_height();
        if thumb_h == 0.0 {
            return;
        }

        let thumb_w = 6.0;
        let thumb_y = self.thumb_y();
        let radius = thumb_w / 2.0;

        let color = if self.thumb_hover {
            theme.muted_foreground
        } else {
            theme.border
        };

        draw::fill_rounded_rect(fb, self.x, thumb_y, thumb_w, thumb_h, radius, color);
    }
}
