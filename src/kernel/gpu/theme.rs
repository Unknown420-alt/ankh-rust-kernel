//! Theme — predefined color palettes for the ANKH kernel UI
//!
//! Inspired by Catppuccin, Dracula, and Nord. One struct swap changes the entire UI.

use super::color::Color;

/// A complete UI theme — every color used by the kernel UI.
#[derive(Clone, Copy)]
pub struct Theme {
    // Background layers
    pub bg_base: Color,
    pub bg_surface: Color,
    pub bg_overlay: Color,
    pub bg_elevated: Color,
    // Text
    pub fg: Color,
    pub fg_dim: Color,
    pub fg_muted: Color,
    // Borders
    pub border: Color,
    pub border_focus: Color,
    // Accent colors
    pub accent: Color,
    pub accent_dim: Color,
    // Status indicators
    pub success: Color,
    pub error: Color,
    pub warning: Color,
    pub info: Color,
    // ANSI palette (16 colors)
    pub ansi_black: Color,
    pub ansi_red: Color,
    pub ansi_green: Color,
    pub ansi_yellow: Color,
    pub ansi_blue: Color,
    pub ansi_magenta: Color,
    pub ansi_cyan: Color,
    pub ansi_white: Color,
    pub ansi_bright_black: Color,
    pub ansi_bright_red: Color,
    pub ansi_bright_green: Color,
    pub ansi_bright_yellow: Color,
    pub ansi_bright_blue: Color,
    pub ansi_bright_magenta: Color,
    pub ansi_bright_cyan: Color,
    pub ansi_bright_white: Color,
}

/// Catppuccin Mocha — warm dark theme
pub const CATPPUCCIN_MOCHA: Theme = Theme {
    bg_base: Color::rgb(30, 30, 46),
    bg_surface: Color::rgb(36, 36, 54),
    bg_overlay: Color::rgb(49, 50, 68),
    bg_elevated: Color::rgb(58, 58, 76),
    fg: Color::rgb(205, 214, 244),
    fg_dim: Color::rgb(147, 153, 178),
    fg_muted: Color::rgb(108, 112, 134),
    border: Color::rgb(69, 71, 90),
    border_focus: Color::rgb(137, 220, 235),
    accent: Color::rgb(245, 194, 231),
    accent_dim: Color::rgb(203, 166, 247),
    success: Color::rgb(166, 227, 161),
    error: Color::rgb(243, 139, 168),
    warning: Color::rgb(249, 226, 175),
    info: Color::rgb(137, 220, 235),
    ansi_black: Color::rgb(30, 30, 46),
    ansi_red: Color::rgb(243, 139, 168),
    ansi_green: Color::rgb(166, 227, 161),
    ansi_yellow: Color::rgb(249, 226, 175),
    ansi_blue: Color::rgb(137, 220, 235),
    ansi_magenta: Color::rgb(203, 166, 247),
    ansi_cyan: Color::rgb(148, 226, 213),
    ansi_white: Color::rgb(205, 214, 244),
    ansi_bright_black: Color::rgb(108, 112, 134),
    ansi_bright_red: Color::rgb(250, 179, 135),
    ansi_bright_green: Color::rgb(166, 227, 161),
    ansi_bright_yellow: Color::rgb(249, 226, 175),
    ansi_bright_blue: Color::rgb(137, 220, 235),
    ansi_bright_magenta: Color::rgb(245, 194, 231),
    ansi_bright_cyan: Color::rgb(94, 214, 215),
    ansi_bright_white: Color::rgb(245, 224, 220),
};

/// Dracula — purple-tinted dark theme
pub const DRACULA: Theme = Theme {
    bg_base: Color::rgb(40, 42, 54),
    bg_surface: Color::rgb(48, 50, 64),
    bg_overlay: Color::rgb(55, 57, 72),
    bg_elevated: Color::rgb(62, 64, 80),
    fg: Color::rgb(248, 248, 242),
    fg_dim: Color::rgb(172, 172, 192),
    fg_muted: Color::rgb(98, 114, 164),
    border: Color::rgb(68, 71, 90),
    border_focus: Color::rgb(189, 147, 249),
    accent: Color::rgb(255, 121, 198),
    accent_dim: Color::rgb(189, 147, 249),
    success: Color::rgb(80, 250, 123),
    error: Color::rgb(255, 85, 85),
    warning: Color::rgb(241, 250, 140),
    info: Color::rgb(139, 233, 253),
    ansi_black: Color::rgb(40, 42, 54),
    ansi_red: Color::rgb(255, 85, 85),
    ansi_green: Color::rgb(80, 250, 123),
    ansi_yellow: Color::rgb(241, 250, 140),
    ansi_blue: Color::rgb(139, 233, 253),
    ansi_magenta: Color::rgb(189, 147, 249),
    ansi_cyan: Color::rgb(139, 233, 253),
    ansi_white: Color::rgb(248, 248, 242),
    ansi_bright_black: Color::rgb(68, 71, 90),
    ansi_bright_red: Color::rgb(255, 121, 198),
    ansi_bright_green: Color::rgb(80, 250, 123),
    ansi_bright_yellow: Color::rgb(241, 250, 140),
    ansi_bright_blue: Color::rgb(118, 162, 248),
    ansi_bright_magenta: Color::rgb(255, 121, 198),
    ansi_bright_cyan: Color::rgb(139, 233, 253),
    ansi_bright_white: Color::rgb(255, 255, 255),
};

/// Nord — cool blue-gray theme
pub const NORD: Theme = Theme {
    bg_base: Color::rgb(46, 52, 64),
    bg_surface: Color::rgb(59, 66, 82),
    bg_overlay: Color::rgb(67, 76, 94),
    bg_elevated: Color::rgb(76, 86, 106),
    fg: Color::rgb(216, 222, 233),
    fg_dim: Color::rgb(163, 190, 140),
    fg_muted: Color::rgb(129, 161, 193),
    border: Color::rgb(76, 86, 106),
    border_focus: Color::rgb(143, 188, 187),
    accent: Color::rgb(180, 142, 173),
    accent_dim: Color::rgb(143, 188, 187),
    success: Color::rgb(163, 190, 140),
    error: Color::rgb(191, 97, 106),
    warning: Color::rgb(235, 203, 139),
    info: Color::rgb(143, 188, 187),
    ansi_black: Color::rgb(46, 52, 64),
    ansi_red: Color::rgb(191, 97, 106),
    ansi_green: Color::rgb(163, 190, 140),
    ansi_yellow: Color::rgb(235, 203, 139),
    ansi_blue: Color::rgb(129, 161, 193),
    ansi_magenta: Color::rgb(180, 142, 173),
    ansi_cyan: Color::rgb(143, 188, 187),
    ansi_white: Color::rgb(216, 222, 233),
    ansi_bright_black: Color::rgb(76, 86, 106),
    ansi_bright_red: Color::rgb(191, 97, 106),
    ansi_bright_green: Color::rgb(163, 190, 140),
    ansi_bright_yellow: Color::rgb(235, 203, 139),
    ansi_bright_blue: Color::rgb(143, 188, 187),
    ansi_bright_magenta: Color::rgb(180, 142, 173),
    ansi_bright_cyan: Color::rgb(216, 222, 233),
    ansi_bright_white: Color::rgb(236, 239, 244),
};

/// Get a theme by index
pub fn get_theme(idx: usize) -> &'static Theme {
    match idx % 3 {
        0 => &CATPPUCCIN_MOCHA,
        1 => &DRACULA,
        _ => &NORD,
    }
}

/// Map a VGA attribute color index to the current theme's color
pub fn ansi_color(theme: &Theme, idx: u8) -> Color {
    match idx & 0x0F {
        0x00 => theme.ansi_black,
        0x01 => theme.ansi_blue,
        0x02 => theme.ansi_green,
        0x03 => theme.ansi_cyan,
        0x04 => theme.ansi_red,
        0x05 => theme.ansi_magenta,
        0x06 => theme.ansi_yellow,
        0x07 => theme.ansi_white,
        0x08 => theme.ansi_bright_black,
        0x09 => theme.ansi_bright_blue,
        0x0A => theme.ansi_bright_green,
        0x0B => theme.ansi_bright_cyan,
        0x0C => theme.ansi_bright_red,
        0x0D => theme.ansi_bright_magenta,
        0x0E => theme.ansi_bright_yellow,
        0x0F => theme.ansi_bright_white,
        _ => theme.ansi_white,
    }
}

// ── Compatibility aliases (backward compat for flat references) ──
// These reference the default Catppuccin Mocha theme.
pub const BG: Color = Color::rgb(30, 30, 46);
pub const FG: Color = Color::rgb(205, 214, 244);
pub const BORDER: Color = Color::rgb(69, 71, 90);
pub const BORDER_FOCUS: Color = Color::rgb(137, 220, 235);
pub const DIM: Color = Color::rgb(108, 112, 134);
pub const TERM_FG: Color = Color::rgb(200, 210, 200);
pub const TERM_PROMPT: Color = Color::rgb(80, 220, 120);
pub const TERM_HEADER: Color = Color::rgb(80, 180, 255);
pub const TERM_ERROR: Color = Color::rgb(255, 80, 80);
pub const TERM_CURSOR: Color = Color::rgb(137, 220, 235);
pub const ACCENT: Color = Color::rgb(245, 194, 231);
pub const LINE: Color = Color::rgb(35, 35, 35);
pub const CURSOR: Color = Color::rgb(137, 220, 235);
pub const INPUT_BG: Color = Color::rgb(25, 25, 25);
