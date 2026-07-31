//! Window Manager — windows, focus, z-order, drag, resize

use super::color::Color;
use super::compositor::{Compositor, Layer};
use super::draw::Rect;

const MAX_WINDOWS: usize = 32;
pub type WindowId = u32;

#[derive(Clone, Copy, PartialEq)]
pub enum WindowState { Normal, Minimized, Maximized }

#[derive(Clone, Copy)]
pub struct Window {
    pub id: WindowId,
    pub rect: Rect,
    pub state: WindowState,
    pub layer_idx: usize,
    pub focused: bool,
    pub draggable: bool,
}

struct DragState { active: bool, window_id: WindowId, offset_x: f32, offset_y: f32 }

pub struct WindowManager {
    windows: [Option<Window>; MAX_WINDOWS],
    count: usize,
    pub focus: Option<WindowId>,
    drag: DragState,
    next_id: WindowId,
    pub compositor: Compositor,
}

impl WindowManager {
    pub const fn new() -> Self {
        WindowManager {
            windows: [None; MAX_WINDOWS], count: 0, focus: None,
            drag: DragState { active: false, window_id: 0, offset_x: 0.0, offset_y: 0.0 },
            next_id: 1, compositor: Compositor::new(),
        }
    }

    pub fn create_window(&mut self, x: f32, y: f32, w: f32, h: f32) -> Option<WindowId> {
        for i in 0..MAX_WINDOWS {
            if self.windows[i].is_none() {
                let id = self.next_id;
                self.next_id += 1;
                let li = self.compositor.add_layer(
                    Layer::solid(id, (i as i32) * 10, x, y, w, h, Color::ANKH_DARK)
                );
                self.windows[i] = Some(Window {
                    id, rect: Rect::new(x, y, w, h),
                    state: WindowState::Normal, layer_idx: li,
                    focused: false, draggable: true,
                });
                self.focus = Some(id);
                return Some(id);
            }
        }
        None
    }

    pub fn close_window(&mut self, id: WindowId) {
        for i in 0..MAX_WINDOWS {
            if self.windows[i].map_or(false, |w| w.id == id) {
                // H51: Also remove the compositor layer when closing a window
                if let Some(w) = self.windows[i] {
                    self.compositor.set_layer_visible(w.layer_idx, false);
                }
                if self.focus == Some(id) { self.focus = None; }
                self.windows[i] = None;
                return;
            }
        }
    }

    pub fn focus_window(&mut self, id: WindowId) {
        self.focus = Some(id);
        for i in 0..MAX_WINDOWS {
            if let Some(ref mut w) = self.windows[i] {
                w.focused = w.id == id;
                if w.id == id {
                    if let Some(l) = self.compositor.layer_mut(w.layer_idx) {
                        l.z_order = 100;
                    }
                }
            }
        }
    }

    pub fn move_window(&mut self, id: WindowId, x: f32, y: f32) {
        for i in 0..MAX_WINDOWS {
            if let Some(ref mut w) = self.windows[i] {
                if w.id == id {
                    w.rect.x = x;
                    w.rect.y = y;
                    if let Some(l) = self.compositor.layer_mut(w.layer_idx) {
                        l.x = x; l.y = y;
                    }
                    return;
                }
            }
        }
    }

    pub fn resize_window(&mut self, id: WindowId, new_w: f32, new_h: f32) {
        for i in 0..MAX_WINDOWS {
            if let Some(ref mut win) = self.windows[i] {
                if win.id == id {
                    win.rect.w = new_w;
                    win.rect.h = new_h;
                    if let Some(l) = self.compositor.layer_mut(win.layer_idx) {
                        l.w = new_w; l.h = new_h;
                    }
                    return;
                }
            }
        }
    }

    pub fn hit_test(&self, px: f32, py: f32) -> Option<WindowId> {
        for i in (0..MAX_WINDOWS).rev() {
            if let Some(ref w) = self.windows[i] {
                if w.rect.contains(px, py) { return Some(w.id); }
            }
        }
        None
    }

    pub fn start_drag(&mut self, id: WindowId, mx: f32, my: f32) {
        for i in 0..MAX_WINDOWS {
            if let Some(ref w) = self.windows[i] {
                if w.id == id && w.draggable {
                    self.drag = DragState { active: true, window_id: id,
                        offset_x: mx - w.rect.x, offset_y: my - w.rect.y };
                    return;
                }
            }
        }
    }

    pub fn update_drag(&mut self, mx: f32, my: f32) {
        if self.drag.active {
            self.move_window(self.drag.window_id, mx - self.drag.offset_x, my - self.drag.offset_y);
        }
    }

    pub fn end_drag(&mut self) { self.drag.active = false; }

    pub fn composite(&mut self, db: &mut super::double_buffer::DoubleBuffer) {
        for i in 0..MAX_WINDOWS {
            if let Some(ref mut w) = self.windows[i] {
                if let Some(l) = self.compositor.layer_mut(w.layer_idx) {
                    l.fill = if w.focused { Color::ANKH_BLUE } else { Color::ANKH_DARK };
                }
            }
        }
        self.compositor.composite(db);
    }

    pub fn present(&mut self, db: &mut super::double_buffer::DoubleBuffer) -> usize {
        db.present()
    }
}
