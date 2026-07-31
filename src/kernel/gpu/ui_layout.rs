//! UI Layout — fixed chrome dimensions and draw functions for header/statusbar/sidebar

use super::color::Color;
use super::draw;
use super::font;
use super::framebuffer::Framebuffer;
use super::theme::Theme;

pub const HEADER_HEIGHT: f32 = 40.0;
pub const STATUSBAR_HEIGHT: f32 = 32.0;
pub const SIDEBAR_RAIL_WIDTH: f32 = 48.0;
pub const INPUT_BAR_HEIGHT: f32 = 56.0;

/// Active sidebar panel identifier
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SidebarPanel {
    Files,
    Git,
    Agents,
}

pub struct Layout {
    pub screen_w: f32,
    pub screen_h: f32,
    pub sidebar_open: bool,
    pub sidebar_width: f32,
    pub input_bar_open: bool,
}

impl Layout {
    pub fn new(screen_w: f32, screen_h: f32) -> Self {
        Layout {
            screen_w,
            screen_h,
            sidebar_open: false,
            sidebar_width: 260.0,
            input_bar_open: false,
        }
    }

    /// (x, y, w, h) for the top header bar
    pub fn header_rect(&self) -> (f32, f32, f32, f32) {
        (0.0, 0.0, self.screen_w, HEADER_HEIGHT)
    }

    /// (x, y, w, h) for the bottom status bar
    pub fn statusbar_rect(&self) -> (f32, f32, f32, f32) {
        (0.0, self.screen_h - STATUSBAR_HEIGHT, self.screen_w, STATUSBAR_HEIGHT)
    }

    /// (x, y, w, h) for the sidebar icon rail
    pub fn sidebar_rail_rect(&self) -> (f32, f32, f32, f32) {
        (0.0, HEADER_HEIGHT, SIDEBAR_RAIL_WIDTH, self.screen_h - HEADER_HEIGHT - STATUSBAR_HEIGHT)
    }

    /// (x, y, w, h) for the sidebar expanded content area (if open)
    pub fn sidebar_content_rect(&self) -> Option<(f32, f32, f32, f32)> {
        if self.sidebar_open {
            let h = self.screen_h - HEADER_HEIGHT - STATUSBAR_HEIGHT;
            Some((SIDEBAR_RAIL_WIDTH, HEADER_HEIGHT, self.sidebar_width - SIDEBAR_RAIL_WIDTH, h))
        } else {
            None
        }
    }

    /// Right edge of the sidebar (rail only if closed, full width if open)
    fn sidebar_right(&self) -> f32 {
        if self.sidebar_open { self.sidebar_width } else { SIDEBAR_RAIL_WIDTH }
    }

    /// (x, y, w, h) for the main workspace area
    pub fn workspace_rect(&self) -> (f32, f32, f32, f32) {
        let x = self.sidebar_right();
        let y = HEADER_HEIGHT;
        let w = self.screen_w - x;
        let h = self.screen_h - HEADER_HEIGHT - STATUSBAR_HEIGHT;
        (x, y, w, h)
    }

    /// (x, y, w, h) for the input bar at the bottom of the workspace (if open)
    pub fn input_bar_rect(&self) -> Option<(f32, f32, f32, f32)> {
        if self.input_bar_open {
            let (wx, wy, ww, wh) = self.workspace_rect();
            let bar_y = wy + wh - INPUT_BAR_HEIGHT;
            Some((wx, bar_y, ww, INPUT_BAR_HEIGHT))
        } else {
            None
        }
    }

    /// (x, y, w, h) for the content area (workspace minus input bar)
    pub fn content_rect(&self) -> (f32, f32, f32, f32) {
        let (wx, wy, ww, wh) = self.workspace_rect();
        if self.input_bar_open {
            (wx, wy, ww, wh - INPUT_BAR_HEIGHT)
        } else {
            (wx, wy, ww, wh)
        }
    }
}

/// Draw the header bar: bg, border, sidebar toggle, tab bar, new-tab button, settings gear.
pub fn draw_header(
    fb: &mut Framebuffer,
    theme: &Theme,
    title: &str,
    tab_names: &[&str],
    active_tab: usize,
) {
    let w = fb.width as f32;
    let (x, y, _w, h) = Layout::new(w, fb.height as f32).header_rect();

    // Background
    draw::fill_rounded_rect(fb, x, y, w, h, 0.0, theme.card);

    // Border bottom
    draw::hline(fb, x, y + h - 1.0, w, theme.border);

    // Sidebar toggle icon "[=]"
    let toggle_x = x + 8.0;
    let toggle_y = y + (h - font::GLYPH_H as f32) / 2.0;
    font::draw_string(fb, "[=]", toggle_x as u32, toggle_y as u32, theme.muted_foreground, theme.card);

    // Separator after toggle
    let sep_x = x + 36.0;
    draw::vline(fb, sep_x, y + 6.0, h - 12.0, theme.border);

    // Tab bar area starts after toggle + separator
    let mut tab_x = sep_x + 10.0;
    let pill_h = 24.0;
    let pill_y = y + (h - pill_h) / 2.0;

    for (i, name) in tab_names.iter().enumerate() {
        let name_w = (name.len() as f32) * font::GLYPH_W as f32;
        let pill_w = name_w + 16.0;

        if i == active_tab {
            // Active tab pill
            draw::fill_rounded_rect(fb, tab_x, pill_y, pill_w, pill_h, theme.radius.min(6.0), theme.muted);
            font::draw_string(fb, name, (tab_x + 8.0) as u32, (pill_y + 4.0) as u32, theme.foreground, theme.muted);
        } else {
            font::draw_string(fb, name, (tab_x + 8.0) as u32, (pill_y + 4.0) as u32, theme.muted_foreground, theme.card);
        }

        tab_x += pill_w + 4.0;
    }

    // New tab button "+"
    draw::fill_rounded_rect(fb, tab_x, pill_y, 24.0, pill_h, 4.0, theme.muted);
    font::draw_string(fb, "+", (tab_x + 8.0) as u32, (pill_y + 4.0) as u32, theme.foreground, theme.muted);
    tab_x += 32.0;

    // Settings gear on far right (rendered as text "*")
    let gear_x = w - 28.0;
    font::draw_string(fb, "*", gear_x as u32, (pill_y + 4.0) as u32, theme.muted_foreground, theme.card);

    // Title near left if present
    if !title.is_empty() {
        let _title_x = x + 44.0;
    }
}

/// Draw the status bar: bg, border, ANKH label, cwd, version.
pub fn draw_statusbar(fb: &mut Framebuffer, theme: &Theme, cwd: &str, version: &str) {
    let w = fb.width as f32;
    let h = fb.height as f32;
    let (_x, y, _w, sh) = Layout::new(w, h).statusbar_rect();

    // Background
    draw::fill_rounded_rect(fb, 0.0, y, w, sh, 0.0, theme.card);

    // Border top
    draw::hline(fb, 0.0, y, w, theme.border);

    // Left: "ANKH" label
    let label_y = y + (sh - font::GLYPH_H as f32) / 2.0;
    font::draw_string(fb, "ANKH", 8, label_y as u32, theme.sidebar_primary, theme.card);

    // Left: cwd after ANKH
    let cwd_x = 8 + 4 * font::GLYPH_W + 8;
    font::draw_string(fb, cwd, cwd_x, label_y as u32, theme.muted_foreground, theme.card);

    // Right: version
    let ver_x = w - (version.len() as f32) * font::GLYPH_W as f32 - 8.0;
    font::draw_string(fb, version, ver_x as u32, label_y as u32, theme.muted_foreground, theme.card);
}

/// Draw the sidebar icon rail with Files/Git/Agents buttons.
pub fn draw_sidebar_rail(fb: &mut Framebuffer, theme: &Theme, active_panel: SidebarPanel) {
    let w = fb.width as f32;
    let h = fb.height as f32;
    let (_x, ry, rw, rh) = Layout::new(w, h).sidebar_rail_rect();

    // Background
    draw::fill_rounded_rect(fb, 0.0, ry, rw, rh, 0.0, theme.sidebar_background);

    // Border right
    draw::vline(fb, rw - 1.0, ry, rh, theme.sidebar_border);

    // 3 buttons: [F]iles, [G]it, [A]gents
    let btn_h = 36.0;
    let btn_w = rw;
    let start_y = ry + 12.0;
    let gap = 8.0;

    let panels = [
        (SidebarPanel::Files, "F"),
        (SidebarPanel::Git,   "G"),
        (SidebarPanel::Agents,"A"),
    ];

    for (i, (panel, label)) in panels.iter().enumerate() {
        let bx = 0.0;
        let by = start_y + i as f32 * (btn_h + gap);

        let is_active = *panel == active_panel;
        let bg = if is_active { theme.sidebar_primary } else { Color::TRANSPARENT };
        let fg = if is_active { theme.primary_foreground } else { theme.sidebar_foreground };

        if is_active {
            draw::fill_rounded_rect(fb, bx, by, btn_w, btn_h, 6.0, bg);
        }

        // Center label in button
        let lx = bx + (btn_w - font::GLYPH_W as f32) / 2.0;
        let ly = by + (btn_h - font::GLYPH_H as f32) / 2.0;

        if is_active {
            font::draw_string(fb, label, lx as u32, ly as u32, fg, bg);
        } else {
            font::draw_string(fb, label, lx as u32, ly as u32, fg, theme.sidebar_background);
        }
    }
}
