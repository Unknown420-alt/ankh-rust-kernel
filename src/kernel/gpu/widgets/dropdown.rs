use super::super::color::Color;
use super::super::framebuffer::Framebuffer;
use super::super::draw;
use super::super::font;
use super::super::theme::Theme;

pub struct DropdownItem {
    pub label: &'static str,
    pub selected: bool,
}

pub struct Dropdown {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub items: [DropdownItem; 16],
    pub item_count: usize,
    pub open: bool,
    pub selected: usize,
    pub hover_idx: Option<usize>,
}

impl Dropdown {
    pub fn new(x: f32, y: f32, w: f32) -> Self {
        Dropdown {
            x,
            y,
            w,
            items: core::array::from_fn(|_| DropdownItem { label: "", selected: false }),
            item_count: 0,
            open: false,
            selected: 0,
            hover_idx: None,
        }
    }

    pub fn item_height(&self) -> f32 {
        32.0
    }

    pub fn total_height(&self) -> f32 {
        self.item_count as f32 * self.item_height() + 8.0
    }

    pub fn add_item(&mut self, label: &'static str) {
        if self.item_count < 16 {
            self.items[self.item_count] = DropdownItem { label, selected: false };
            self.item_count += 1;
        }
    }

    pub fn draw(&self, fb: &mut Framebuffer, theme: &Theme) {
        if !self.open {
            return;
        }

        let h = self.total_height();
        let radius = theme.radius * 1.8;

        draw::fill_rounded_rect(fb, self.x, self.y, self.w, h, radius, theme.popover);

        for i in 0..self.item_count {
            let item_y = self.y + 4.0 + i as f32 * self.item_height();
            let is_hover = self.hover_idx == Some(i);
            let is_selected = self.items[i].selected;

            if is_hover {
                draw::fill_rounded_rect(fb, self.x + 2.0, item_y, self.w - 4.0, self.item_height(), 4.0, theme.accent);
            }

            let fg = if is_selected {
                theme.sidebar_primary
            } else if is_hover {
                theme.accent_foreground
            } else {
                theme.foreground
            };

            let text_x = self.x + 12.0;
            let text_y = item_y + (self.item_height() - 16.0) / 2.0;
            font::draw_string(fb, self.items[i].label, text_x as u32, text_y as u32, fg, Color::TRANSPARENT);
        }
    }

    pub fn hit_test(&self, px: f32, py: f32) -> Option<usize> {
        if !self.open {
            return None;
        }

        for i in 0..self.item_count {
            let item_y = self.y + 4.0 + i as f32 * self.item_height();
            if px >= self.x && px < self.x + self.w && py >= item_y && py < item_y + self.item_height() {
                return Some(i);
            }
        }
        None
    }
}
