//! Split Panel Layout System
//!
//! Manages multiple widgets in horizontal or vertical split arrangements.

use crate::kernel::gpu::buffer::Buffer;
use crate::kernel::gpu::layout::Rect;
use crate::kernel::gpu::theme::Theme;

/// Panel orientation
#[derive(Clone, Copy, PartialEq)]
pub enum SplitDirection {
    Horizontal, // Left/Right split
    Vertical,   // Top/Bottom split
}

/// Panel identifier
#[derive(Clone, Copy, PartialEq)]
pub enum PanelId {
    Terminal,
    Editor,
    Explorer,
    AiChat,
    None,
}

/// A single panel in the layout
pub struct Panel {
    pub id: PanelId,
    pub visible: bool,
    pub focused: bool,
}

impl Panel {
    pub fn new(id: PanelId) -> Self {
        Panel {
            id,
            visible: true,
            focused: false,
        }
    }
}

/// Split layout manager
pub struct SplitLayout {
    pub direction: SplitDirection,
    pub ratio: f32, // 0.0 - 1.0 (percentage for left/top panel)
    pub left: Panel,
    pub right: Panel,
    pub active_panel: PanelId,
    pub border_color: u8,
}

impl SplitLayout {
    pub fn new(direction: SplitDirection, left_id: PanelId, right_id: PanelId) -> Self {
        SplitLayout {
            direction,
            ratio: 0.5,
            left: Panel::new(left_id),
            right: Panel::new(right_id),
            active_panel: left_id,
            border_color: 0x08,
        }
    }

    pub fn set_ratio(&mut self, ratio: f32) {
        self.ratio = ratio.max(0.2).min(0.8);
    }

    pub fn adjust_ratio(&mut self, delta: f32) {
        self.set_ratio(self.ratio + delta);
    }

    pub fn toggle_focus(&mut self) {
        if self.active_panel == self.left.id {
            self.left.focused = false;
            self.right.focused = true;
            self.active_panel = self.right.id;
        } else {
            self.right.focused = false;
            self.left.focused = true;
            self.active_panel = self.left.id;
        }
    }

    pub fn resize_left(&mut self) {
        self.adjust_ratio(-0.05);
    }

    pub fn resize_right(&mut self) {
        self.adjust_ratio(0.05);
    }

    pub fn calculate_areas(&self, area: Rect) -> (Rect, Rect) {
        match self.direction {
            SplitDirection::Horizontal => {
                let split_x = area.x + (area.w as f32 * self.ratio) as usize;
                let left = Rect::new(area.x, area.y, split_x - area.x, area.h);
                let right = Rect::new(split_x + 1, area.y, area.x + area.w - split_x - 1, area.h);
                (left, right)
            }
            SplitDirection::Vertical => {
                let split_y = area.y + (area.h as f32 * self.ratio) as usize;
                let top = Rect::new(area.x, area.y, area.w, split_y - area.y);
                let bottom = Rect::new(area.x, split_y + 1, area.w, area.y + area.h - split_y - 1);
                (top, bottom)
            }
        }
    }

    pub fn render_border(&self, buffer: &mut Buffer, area: Rect, theme: &Theme) {
        let (left, right) = self.calculate_areas(area);

        match self.direction {
            SplitDirection::Horizontal => {
                // Vertical divider
                if left.x + left.w < right.x {
                    let div_x = left.x + left.w;
                    for y in area.y..area.y + area.h {
                        let color = if self.active_panel == self.left.id || self.active_panel == self.right.id {
                            theme.accent
                        } else {
                            theme.border
                        };
                        buffer.set_cell(div_x, y, crate::kernel::gpu::buffer::Cell::new(b'|', color, theme.background));
                    }
                }
            }
            SplitDirection::Vertical => {
                // Horizontal divider
                if left.y + left.h < right.y {
                    let div_y = left.y + left.h;
                    for x in area.x..area.x + area.w {
                        let color = if self.active_panel == self.left.id || self.active_panel == self.right.id {
                            theme.accent
                        } else {
                            theme.border
                        };
                        buffer.set_cell(x, div_y, crate::kernel::gpu::buffer::Cell::new(b'-', color, theme.background));
                    }
                }
            }
        }
    }
}

/// Layout mode for the shell
#[derive(Clone, Copy, PartialEq)]
pub enum LayoutMode {
    Single,     // Full screen terminal
    SplitH,     // Horizontal split (terminal | editor/explorer)
    SplitV,     // Vertical split (terminal / editor/explorer)
}

/// Global layout state
pub struct LayoutState {
    pub mode: LayoutMode,
    pub split: SplitLayout,
    pub left_panel: PanelId,
    pub right_panel: PanelId,
}

impl LayoutState {
    pub fn new() -> Self {
        LayoutState {
            mode: LayoutMode::Single,
            split: SplitLayout::new(SplitDirection::Horizontal, PanelId::Terminal, PanelId::Editor),
            left_panel: PanelId::Terminal,
            right_panel: PanelId::Editor,
        }
    }

    pub fn toggle_split(&mut self) {
        match self.mode {
            LayoutMode::Single => {
                self.mode = LayoutMode::SplitH;
                self.split = SplitLayout::new(SplitDirection::Horizontal, self.left_panel, self.right_panel);
            }
            LayoutMode::SplitH => {
                self.mode = LayoutMode::SplitV;
                self.split = SplitLayout::new(SplitDirection::Vertical, self.left_panel, self.right_panel);
            }
            LayoutMode::SplitV => {
                self.mode = LayoutMode::Single;
            }
        }
    }

    pub fn set_right_panel(&mut self, panel: PanelId) {
        self.right_panel = panel;
        self.split.right = Panel::new(panel);
    }

    pub fn open_ai_chat(&mut self) {
        self.mode = LayoutMode::SplitH;
        self.right_panel = PanelId::AiChat;
        self.split = SplitLayout::new(SplitDirection::Horizontal, PanelId::Terminal, PanelId::AiChat);
        self.split.set_ratio(0.65);
    }

    pub fn close_ai_chat(&mut self) {
        self.mode = LayoutMode::Single;
        self.right_panel = PanelId::Terminal;
    }

    pub fn get_areas(&self, full_area: Rect) -> (Rect, Option<Rect>) {
        match self.mode {
            LayoutMode::Single => (full_area, None),
            LayoutMode::SplitH | LayoutMode::SplitV => {
                let (left, right) = self.split.calculate_areas(full_area);
                (left, Some(right))
            }
        }
    }
}
