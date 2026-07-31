//! Theme — Catppuccin Mocha & Latte for ANKH Kernel TUI.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub fg: u8,
    pub bg: u8,
}

impl Style {
    pub const fn new(fg: u8, bg: u8) -> Self {
        Style { fg, bg }
    }
    pub const fn to_attr(self) -> u8 {
        ((self.bg & 0x0F) << 4) | (self.fg & 0x0F)
    }
}

/// A complete color theme for the TUI.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub bg: u8,
    pub fg: u8,
    pub border: u8,
    pub border_title: u8,
    pub accent: u8,
    pub prompt: u8,
    pub muted: u8,
    pub highlight_bg: u8,
    pub highlight_fg: u8,
    pub tab_active_bg: u8,
    pub tab_active_fg: u8,
    pub error: u8,
    pub success: u8,
}

impl Theme {
    /// Catppuccin Mocha (dark)
    pub const fn mocha() -> Self {
        Theme {
            bg: 0, fg: 7, border: 8, border_title: 10,
            accent: 10, prompt: 10, muted: 8,
            highlight_bg: 5, highlight_fg: 0,
            tab_active_bg: 5, tab_active_fg: 0,
            error: 4, success: 2,
        }
    }

    /// Catppuccin Latte (light)
    pub const fn latte() -> Self {
        Theme {
            bg: 7, fg: 0, border: 8, border_title: 4,
            accent: 4, prompt: 4, muted: 8,
            highlight_bg: 5, highlight_fg: 7,
            tab_active_bg: 5, tab_active_fg: 7,
            error: 4, success: 2,
        }
    }

    pub const fn text(&self) -> Style { Style::new(self.fg, self.bg) }
    pub const fn border_style(&self) -> Style { Style::new(self.border, self.bg) }
    pub const fn accent_style(&self) -> Style { Style::new(self.accent, self.bg) }
}
