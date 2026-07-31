//! Window Manager - basic window management for the GPU compositor
//!
//! Provides window create/close/focus and title-bar drag support.
//! Uses a fixed-size window table (no heap allocation).

use super::color::Color;

pub struct WindowManager {
    pub windows: [Window; 16],
    pub window_count: usize,
    pub active_window: usize,
    pub drag_window: Option<usize>,
    pub drag_offset_x: i32,
    pub drag_offset_y: i32,
}

pub struct Window {
    pub id: u32,
    pub title: [u8; 32],
    pub title_len: usize,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub visible: bool,
    pub focused: bool,
    pub bg: Color,
}

impl Window {
    fn empty() -> Self {
        Window {
            id: 0,
            title: [0u8; 32],
            title_len: 0,
            x: 0,
            y: 0,
            w: 0,
            h: 0,
            visible: false,
            focused: false,
            bg: Color::rgb(40, 40, 50),
        }
    }
}

impl WindowManager {
    pub fn new() -> Self {
        let mut wm = WindowManager {
            windows: core::array::from_fn(|_| Window::empty()),
            window_count: 0,
            active_window: 0,
            drag_window: None,
            drag_offset_x: 0,
            drag_offset_y: 0,
        };
        // Window ID 0 is reserved as "no window"
        wm.window_count = 1;
        wm
    }

    pub fn create_window(&mut self, title: &str, x: i32, y: i32, w: u32, h: u32) -> Option<usize> {
        if self.window_count >= 16 {
            return None;
        }
        let idx = self.window_count;
        let id = idx as u32;
        let mut win = Window::empty();
        win.id = id;
        win.x = x;
        win.y = y;
        win.w = w;
        win.h = h;
        win.visible = true;
        win.focused = false;
        win.bg = Color::rgb(30, 30, 40);
        let title_bytes = title.as_bytes();
        let copy_len = if title_bytes.len() < 32 { title_bytes.len() } else { 31 };
        win.title[..copy_len].copy_from_slice(&title_bytes[..copy_len]);
        win.title_len = copy_len;
        self.windows[idx] = win;
        self.window_count += 1;
        Some(idx)
    }

    pub fn close_window(&mut self, idx: usize) {
        if idx < self.window_count {
            self.windows[idx].visible = false;
            if self.active_window == idx {
                self.active_window = 0;
            }
        }
    }

    pub fn focus_window(&mut self, idx: usize) {
        if idx < self.window_count && self.windows[idx].visible {
            // Unfocus all
            for i in 1..self.window_count {
                self.windows[i].focused = false;
            }
            self.windows[idx].focused = true;
            self.active_window = idx;
            // Move focused window to front by swapping with the last visible window
            if idx != self.window_count - 1 && idx > 0 {
                let last = self.window_count - 1;
                unsafe {
                    let temp = core::ptr::read(&self.windows[idx]);
                    core::ptr::copy_nonoverlapping(
                        &self.windows[idx + 1] as *const Window,
                        &mut self.windows[idx] as *mut Window,
                        last - idx,
                    );
                    core::ptr::write(&mut self.windows[last], temp);
                }
                self.active_window = last;
            }
        }
    }

    pub fn start_drag(&mut self, idx: usize, mx: i32, my: i32) {
        if idx < self.window_count && self.windows[idx].visible {
            self.drag_window = Some(idx);
            self.drag_offset_x = mx - self.windows[idx].x;
            self.drag_offset_y = my - self.windows[idx].y;
        }
    }

    pub fn drag(&mut self, mx: i32, my: i32) {
        if let Some(idx) = self.drag_window {
            if idx < self.window_count {
                self.windows[idx].x = mx - self.drag_offset_x;
                self.windows[idx].y = my - self.drag_offset_y;
            }
        }
    }

    pub fn end_drag(&mut self) {
        self.drag_window = None;
    }

    pub fn window_at(&self, x: i32, y: i32) -> Option<usize> {
        // Iterate back-to-front (highest index = frontmost)
        for i in (1..self.window_count).rev() {
            let w = &self.windows[i];
            if w.visible
                && x >= w.x && x < w.x + w.w as i32
                && y >= w.y && y < w.y + w.h as i32
            {
                return Some(i);
            }
        }
        None
    }
}
