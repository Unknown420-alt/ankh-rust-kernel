//! Widget framework — immediate-mode GUI for ANKH
//!
//! Simple widget system using trait objects for Button, TextBox, ScrollView.
//! No heap allocation — uses enum-based widget storage.

use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::draw::Rect;
use crate::kernel::gpu::framebuffer::Framebuffer;

const MAX_CHILDREN: usize = 16;

/// Widget trait — every UI element implements this.
pub trait Widget {
    fn render(&self, fb: &mut Framebuffer, bounds: Rect);
    fn size_hint(&self) -> (f32, f32);
}

/// Widget types stored in a fixed-size enum (no heap allocation).
#[derive(Clone, Copy)]
pub enum WidgetKind {
    Button(Button),
    TextBox(TextBox),
    ScrollView(ScrollView),
}

/// Layout direction for child arrangement.
#[derive(Clone, Copy)]
pub enum Layout { Vertical, Horizontal, Stack }

/// Container holds child widgets.
pub struct Container {
    pub children: [Option<WidgetKind>; MAX_CHILDREN],
    pub count: usize,
    pub layout: Layout,
}

impl Container {
    pub const fn new(layout: Layout) -> Self {
        Container { children: [None; MAX_CHILDREN], count: 0, layout }
    }

    pub fn add_button(&mut self, btn: Button) -> bool {
        if self.count >= MAX_CHILDREN { return false; }
        self.children[self.count] = Some(WidgetKind::Button(btn));
        self.count += 1;
        true
    }

    pub fn add_textbox(&mut self, tb: TextBox) -> bool {
        if self.count >= MAX_CHILDREN { return false; }
        self.children[self.count] = Some(WidgetKind::TextBox(tb));
        self.count += 1;
        true
    }
}

/// Text button widget.
#[derive(Clone, Copy)]
pub struct Button {
    pub label_len: u8,
    pub bounds: Rect,
    pub bg: Color,
    pub fg: Color,
    pub pressed: bool,
    pub dirty: bool,
}

impl Button {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Button { label_len: 0, bounds: Rect::new(x, y, w, h),
            bg: Color::LIGHT_GRAY, fg: Color::BLACK, pressed: false, dirty: true }
    }

    pub fn on_press(&mut self) { self.pressed = true; self.dirty = true; }
    pub fn on_release(&mut self) { self.pressed = false; self.dirty = true; }
}

/// Text input box.
#[derive(Clone, Copy)]
pub struct TextBox {
    pub text_len: u8,
    pub bounds: Rect,
    pub cursor: u8,
    pub focused: bool,
    pub dirty: bool,
}

impl TextBox {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        TextBox { text_len: 0, bounds: Rect::new(x, y, w, h), cursor: 0, focused: false, dirty: true }
    }
}

/// Scrollable container.
#[derive(Clone, Copy)]
pub struct ScrollView {
    pub scroll_y: f32,
    pub bounds: Rect,
    pub visible_h: f32,
    pub total_h: f32,
    pub dirty: bool,
}

impl ScrollView {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        ScrollView { scroll_y: 0.0, bounds: Rect::new(x, y, w, h), visible_h: h, total_h: h, dirty: true }
    }

    pub fn scroll(&mut self, dy: f32) {
        self.scroll_y = (self.scroll_y + dy).clamp(0.0, (self.total_h - self.visible_h).max(0.0));
        self.dirty = true;
    }
}

/// Render a button to the framebuffer.
pub fn render_button(fb: &mut Framebuffer, btn: &Button) {
    let bg = if btn.pressed { Color::DARK_GRAY } else { btn.bg };
    crate::kernel::gpu::draw::fill_rounded_rect(fb, btn.bounds.x, btn.bounds.y,
        btn.bounds.w, btn.bounds.h, 4.0, bg);
    crate::kernel::gpu::draw::stroke_rect(fb, btn.bounds.x, btn.bounds.y,
        btn.bounds.w, btn.bounds.h, Color::DARK_GRAY);
}

/// Render a text box.
pub fn render_textbox(fb: &mut Framebuffer, tb: &TextBox) {
    let bg = if tb.focused { Color::rgb(255, 255, 240) } else { Color::WHITE };
    crate::kernel::gpu::draw::fill_rounded_rect(fb, tb.bounds.x, tb.bounds.y,
        tb.bounds.w, tb.bounds.h, 2.0, bg);
    crate::kernel::gpu::draw::stroke_rect(fb, tb.bounds.x, tb.bounds.y,
        tb.bounds.w, tb.bounds.h, if tb.focused { Color::ANKH_BLUE } else { Color::LIGHT_GRAY });
    // Cursor
    let cx = tb.bounds.x + 4.0 + tb.cursor as f32 * 8.0;
    crate::kernel::gpu::draw::vline(fb, cx, tb.bounds.y + 2.0, tb.bounds.h - 4.0, Color::BLACK);
}

/// Render a scroll view.
pub fn render_scrollview(fb: &mut Framebuffer, sv: &ScrollView) {
    crate::kernel::gpu::draw::fill_rounded_rect(fb, sv.bounds.x, sv.bounds.y,
        sv.bounds.w, sv.bounds.h, 0.0, Color::WHITE);
    crate::kernel::gpu::draw::stroke_rect(fb, sv.bounds.x, sv.bounds.y,
        sv.bounds.w, sv.bounds.h, Color::LIGHT_GRAY);
    // Scrollbar thumb
    let thumb_h = (sv.visible_h * sv.visible_h / sv.total_h.max(1.0)).max(20.0);
    let thumb_y = sv.bounds.y + sv.scroll_y;
    crate::kernel::gpu::draw::fill_rounded_rect(fb, sv.bounds.x + sv.bounds.w - 8.0,
        thumb_y, 6.0, thumb_h, 2.0, Color::LIGHT_GRAY);
}

/// Render a widget kind.
pub fn render_widget(fb: &mut Framebuffer, widget: &WidgetKind, bounds: Rect) {
    match widget {
        WidgetKind::Button(btn) => render_button(fb, btn),
        WidgetKind::TextBox(tb) => render_textbox(fb, tb),
        WidgetKind::ScrollView(sv) => render_scrollview(fb, sv),
    }
}
