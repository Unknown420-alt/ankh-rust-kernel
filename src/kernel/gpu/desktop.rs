//! Desktop — background, taskbar, notification area
//!
//! The desktop is the bottom-most compositor layer. It renders a solid
//! background color and hosts a taskbar at the bottom of the screen.

use super::color::Color;
use super::double_buffer::DoubleBuffer;
use super::draw::Rect;

/// Desktop background color
const DESKTOP_BG: Color = Color::rgb(24, 24, 32);

/// Taskbar height in pixels
const TASKBAR_H: f32 = 32.0;

/// Taskbar button width
const TB_BTN_W: f32 = 120.0;

/// Taskbar entry
#[derive(Clone, Copy)]
pub struct TaskbarEntry {
    pub window_id: u32,
    pub title: [u8; 32],
    pub title_len: u8,
    pub active: bool,
}

pub struct Desktop {
    pub bounds: Rect,
    pub taskbar_entries: [TaskbarEntry; 32],
    pub taskbar_count: usize,
    pub dirty: bool,
}

impl Desktop {
    pub fn new(width: u32, height: u32) -> Self {
        Desktop {
            bounds: Rect::new(0.0, 0.0, width as f32, height as f32),
            taskbar_entries: [TaskbarEntry { window_id: 0, title: [0u8; 32], title_len: 0, active: false }; 32],
            taskbar_count: 0,
            dirty: true,
        }
    }

    /// Render the desktop background and taskbar.
    pub fn render(&self, db: &mut DoubleBuffer) {
        let mut bb = db.back_buffer();

        // Fill background
        bb.fill(DESKTOP_BG);

        // Taskbar bar
        let tb_y = self.bounds.h - TASKBAR_H;
        crate::kernel::gpu::draw::fill_rounded_rect(
            &mut bb, 0.0, tb_y, self.bounds.w, TASKBAR_H, 0.0, Color::rgb(32, 32, 40));
        crate::kernel::gpu::draw::hline(&mut bb, 0.0, tb_y, self.bounds.w, Color::rgb(50, 50, 60));

        // Taskbar buttons
        let mut bx = 4.0;
        for i in 0..self.taskbar_count {
            let entry = &self.taskbar_entries[i];
            let bg = if entry.active { Color::ANKH_BLUE } else { Color::rgb(50, 50, 60) };
            crate::kernel::gpu::draw::fill_rounded_rect(
                &mut bb, bx, tb_y + 4.0, TB_BTN_W, TASKBAR_H - 8.0, 3.0, bg);
            // Title text placeholder (first 4 chars as ASCII)
            for j in 0..entry.title_len.min(14) as usize {
                let ch = entry.title[j];
                if ch >= b' ' && ch < 0x7F {
                    // VGA text mode offset for character at position
                    let char_offset = ((tb_y as u32 + 4) * 160 + (bx as u32 + j as u32 * 8) * 2) as usize;
                    // Note: this writes to VGA text buffer in text mode context
                }
            }
            bx += TB_BTN_W + 4.0;
        }

        db.mark_full();
    }

    /// Add a window to the taskbar.
    pub fn add_task(&mut self, window_id: u32, title: &str) {
        if self.taskbar_count >= 32 { return; }
        let len = title.len().min(31);
        let entry = &mut self.taskbar_entries[self.taskbar_count];
        entry.window_id = window_id;
        entry.title[..len].copy_from_slice(title.as_bytes());
        entry.title_len = len as u8;
        entry.active = false;
        self.taskbar_count += 1;
        self.dirty = true;
    }

    /// Remove a window from the taskbar.
    pub fn remove_task(&mut self, window_id: u32) {
        for i in 0..self.taskbar_count {
            if self.taskbar_entries[i].window_id == window_id {
                self.taskbar_entries[i] = self.taskbar_entries[self.taskbar_count - 1];
                self.taskbar_count -= 1;
                self.dirty = true;
                return;
            }
        }
    }

    /// Set which taskbar button is active (highlighted).
    pub fn set_active(&mut self, window_id: u32) {
        for i in 0..self.taskbar_count {
            self.taskbar_entries[i].active = self.taskbar_entries[i].window_id == window_id;
        }
        self.dirty = true;
    }
}
