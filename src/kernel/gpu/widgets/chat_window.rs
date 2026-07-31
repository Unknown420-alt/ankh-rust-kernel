use super::input::Input;
use super::super::color::Color;
use super::super::framebuffer::Framebuffer;
use super::super::draw;
use super::super::font;
use super::super::theme::Theme;

#[derive(Clone, Copy, PartialEq)]
pub enum MessageRole {
    User,
    Assistant,
}

#[derive(Clone, Copy)]
pub struct ChatMessage {
    pub role: MessageRole,
    pub text: [u8; 128],
    pub text_len: usize,
}

pub struct ChatWindow {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub visible: bool,
    pub messages: [ChatMessage; 32],
    pub message_count: usize,
    pub input: Input,
    pub drag_offset: (f32, f32),
    pub dragging: bool,
}

impl ChatWindow {
    pub fn new(screen_w: f32, screen_h: f32) -> Self {
        let w = 380.0;
        let h = 480.0;
        let x = screen_w - w - 16.0;
        let y = screen_h - h - 16.0;

        ChatWindow {
            x,
            y,
            w,
            h,
            visible: false,
            messages: [ChatMessage {
                role: MessageRole::User,
                text: [0; 128],
                text_len: 0,
            }; 32],
            message_count: 0,
            input: Input::new(x + 12.0, y + h - 48.0, w - 24.0, "Type a message..."),
            drag_offset: (0.0, 0.0),
            dragging: false,
        }
    }

    pub fn toggle(&mut self) {
        self.visible = !self.visible;
    }

    pub fn add_message(&mut self, role: MessageRole, text: &str) {
        if self.message_count >= 32 {
            return;
        }
        let msg = &mut self.messages[self.message_count];
        msg.role = role;
        msg.text_len = text.len().min(128);
        msg.text[..msg.text_len].copy_from_slice(text.as_bytes());
        self.message_count += 1;
    }

    pub fn draw(&self, fb: &mut Framebuffer, theme: &Theme) {
        if !self.visible {
            return;
        }

        let radius = theme.radius * 1.8;

        // Shadow: dark rounded rect behind window
        draw::fill_rounded_rect(fb, self.x - 2.0, self.y - 2.0, self.w + 4.0, self.h + 4.0, radius, Color::new(0, 0, 0, 80));

        // Window bg: popover color
        draw::fill_rounded_rect(fb, self.x, self.y, self.w, self.h, radius, theme.popover);

        // Gradient overlay: top 32px, white at low alpha fading to transparent
        for row in 0..32u32 {
            let alpha = (255.0 * (1.0 - row as f32 / 32.0)) as u8;
            let gradient_color = Color::new(255, 255, 255, alpha);
            draw::hline(fb, self.x + radius, self.y + row as f32, self.w - radius * 2.0, gradient_color);
        }

        // Header: "AI Chat" text
        font::draw_string(fb, "AI Chat", self.x as u32 + 16, self.y as u32 + 8, theme.foreground, Color::TRANSPARENT);

        // Close button "x" on right
        let close_x = self.x + self.w - 28.0;
        let close_y = self.y + 4.0;
        draw::fill_rounded_rect(fb, close_x, close_y, 20.0, 20.0, 4.0, theme.muted);
        font::draw_string(fb, "x", close_x as u32 + 6, close_y as u32 + 2, theme.muted_foreground, Color::TRANSPARENT);

        // Separator line below header
        draw::hline(fb, self.x, self.y + 32.0, self.w, theme.border);

        // Messages area
        let messages_y = self.y + 40.0;
        let messages_h = self.h - 100.0;
        let messages_x = self.x + 12.0;
        let messages_w = self.w - 24.0;

        // Scroll and render messages
        let mut y_offset = messages_y;
        let start_idx = if self.message_count > 12 { self.message_count - 12 } else { 0 };

        for i in start_idx..self.message_count {
            let msg = &self.messages[i];
            if let Ok(text) = core::str::from_utf8(&msg.text[..msg.text_len]) {
                let text_len = msg.text_len as f32;
                let bubble_w = text_len * font::GLYPH_W as f32 + 16.0;
                let bubble_h = font::GLYPH_H as f32 + 8.0;

                if msg.role == MessageRole::User {
                    // User bubbles: right-aligned, rounded
                    let bubble_x = messages_x + messages_w - bubble_w;
                    draw::fill_rounded_rect(fb, bubble_x, y_offset, bubble_w, bubble_h, 8.0, theme.muted);
                    font::draw_string(fb, text, bubble_x as u32 + 8, y_offset as u32 + 4, theme.foreground, Color::TRANSPARENT);
                } else {
                    // Assistant: full width left-aligned
                    draw::fill_rounded_rect(fb, messages_x, y_offset, messages_w, bubble_h, 8.0, theme.secondary);
                    font::draw_string(fb, text, messages_x as u32 + 8, y_offset as u32 + 4, theme.secondary_foreground, Color::TRANSPARENT);
                }
                y_offset += bubble_h + 4.0;
                if y_offset > messages_y + messages_h {
                    break;
                }
            }
        }

        // Input widget at bottom
        self.input.draw(fb, theme);
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }

    pub fn header_contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + 32.0
    }

    pub fn close_button_contains(&self, px: f32, py: f32) -> bool {
        let close_x = self.x + self.w - 28.0;
        let close_y = self.y + 4.0;
        px >= close_x && px < close_x + 20.0 && py >= close_y && py < close_y + 20.0
    }
}