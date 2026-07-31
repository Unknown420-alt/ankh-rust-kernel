//! Theme — predefined color palettes for the ANKH kernel UI
//!
//! Terax-ai inspired 27-slot color system with 16 ANSI colors.

use super::color::Color;

/// A complete UI theme — every color used by the kernel UI.
#[derive(Clone, Copy)]
pub struct Theme {
    // Core UI
    pub background: Color,
    pub foreground: Color,
    pub card: Color,
    pub card_foreground: Color,
    pub popover: Color,
    pub popover_foreground: Color,
    pub primary: Color,
    pub primary_foreground: Color,
    pub secondary: Color,
    pub secondary_foreground: Color,
    pub muted: Color,
    pub muted_foreground: Color,
    pub accent: Color,
    pub accent_foreground: Color,
    pub destructive: Color,
    // Borders
    pub border: Color,
    pub input: Color,
    pub ring: Color,
    // Sidebar
    pub sidebar_background: Color,
    pub sidebar_foreground: Color,
    pub sidebar_primary: Color,
    pub sidebar_border: Color,
    // Radius
    pub radius: f32,
    // Semantic
    pub success: Color,
    pub error: Color,
    pub warning: Color,
    pub info: Color,
    // ANSI palette (16 colors)
    pub ansi: [Color; 16],
}

impl Theme {
    /// Map a VGA attribute color index to this theme's ANSI color
    pub fn ansi_color(&self, idx: u8) -> Color {
        self.ansi[(idx & 0x0F) as usize]
    }

    /// Lighten a color for hover state
    pub fn hover(&self, c: Color) -> Color {
        Color::rgb(
            c.r.saturating_add(15),
            c.g.saturating_add(15),
            c.b.saturating_add(15),
        )
    }

    /// Darken a color for pressed state
    pub fn pressed(&self, c: Color) -> Color {
        Color::rgb(
            c.r.saturating_sub(15),
            c.g.saturating_sub(15),
            c.b.saturating_sub(15),
        )
    }
}

/// Terax-ai dark theme (default) — OKLCH values converted to RGB
pub const TERAX_DARK: Theme = Theme {
    background: Color::rgb(24, 24, 32),
    foreground: Color::rgb(252, 252, 254),
    card: Color::rgb(40, 40, 56),
    card_foreground: Color::rgb(220, 220, 230),
    popover: Color::rgb(50, 50, 68),
    popover_foreground: Color::rgb(252, 252, 254),
    primary: Color::rgb(120, 160, 255),
    primary_foreground: Color::rgb(24, 24, 32),
    secondary: Color::rgb(55, 55, 72),
    secondary_foreground: Color::rgb(200, 200, 210),
    muted: Color::rgb(45, 45, 60),
    muted_foreground: Color::rgb(140, 144, 160),
    accent: Color::rgb(120, 160, 255),
    accent_foreground: Color::rgb(24, 24, 32),
    destructive: Color::rgb(220, 60, 80),
    border: Color::new(255, 255, 255, 25),
    input: Color::new(255, 255, 255, 38),
    ring: Color::rgb(140, 144, 160),
    sidebar_background: Color::rgb(30, 30, 42),
    sidebar_foreground: Color::rgb(200, 200, 210),
    sidebar_primary: Color::rgb(120, 160, 255),
    sidebar_border: Color::new(255, 255, 255, 18),
    radius: 10.0,
    success: Color::rgb(80, 220, 120),
    error: Color::rgb(220, 60, 80),
    warning: Color::rgb(240, 180, 60),
    info: Color::rgb(100, 180, 240),
    ansi: [
        Color::rgb(24, 24, 32),     // 0: black
        Color::rgb(220, 60, 80),     // 1: red
        Color::rgb(80, 220, 120),    // 2: green
        Color::rgb(240, 180, 60),    // 3: yellow
        Color::rgb(100, 180, 240),   // 4: blue
        Color::rgb(200, 120, 240),   // 5: magenta
        Color::rgb(80, 210, 210),    // 6: cyan
        Color::rgb(252, 252, 254),   // 7: white
        Color::rgb(80, 80, 100),     // 8: bright black
        Color::rgb(240, 100, 120),   // 9: bright red
        Color::rgb(120, 240, 160),   // 10: bright green
        Color::rgb(250, 210, 100),   // 11: bright yellow
        Color::rgb(140, 200, 255),   // 12: bright blue
        Color::rgb(220, 160, 255),   // 13: bright magenta
        Color::rgb(120, 230, 230),   // 14: bright cyan
        Color::rgb(255, 255, 255),   // 15: bright white
    ],
};

/// Terax Light — clean light theme
pub const TERAX_LIGHT: Theme = Theme {
    background: Color::rgb(255, 255, 255),
    foreground: Color::rgb(24, 24, 32),
    card: Color::rgb(255, 255, 255),
    card_foreground: Color::rgb(24, 24, 32),
    popover: Color::rgb(250, 250, 252),
    popover_foreground: Color::rgb(24, 24, 32),
    primary: Color::rgb(24, 24, 32),
    primary_foreground: Color::rgb(252, 252, 254),
    secondary: Color::rgb(240, 240, 244),
    secondary_foreground: Color::rgb(50, 50, 60),
    muted: Color::rgb(240, 240, 244),
    muted_foreground: Color::rgb(120, 120, 140),
    accent: Color::rgb(24, 24, 32),
    accent_foreground: Color::rgb(252, 252, 254),
    destructive: Color::rgb(220, 40, 60),
    border: Color::rgb(220, 220, 228),
    input: Color::rgb(220, 220, 228),
    ring: Color::rgb(24, 24, 32),
    sidebar_background: Color::rgb(248, 248, 250),
    sidebar_foreground: Color::rgb(50, 50, 60),
    sidebar_primary: Color::rgb(24, 24, 32),
    sidebar_border: Color::rgb(220, 220, 228),
    radius: 10.0,
    success: Color::rgb(16, 128, 64),
    error: Color::rgb(220, 40, 60),
    warning: Color::rgb(180, 120, 0),
    info: Color::rgb(0, 100, 200),
    ansi: [
        Color::rgb(0, 0, 0),         // 0: black
        Color::rgb(220, 40, 60),     // 1: red
        Color::rgb(16, 128, 64),     // 2: green
        Color::rgb(180, 120, 0),     // 3: yellow
        Color::rgb(0, 100, 200),     // 4: blue
        Color::rgb(160, 40, 160),    // 5: magenta
        Color::rgb(0, 140, 180),     // 6: cyan
        Color::rgb(80, 80, 90),      // 7: white
        Color::rgb(140, 140, 155),   // 8: bright black
        Color::rgb(200, 60, 80),     // 9: bright red
        Color::rgb(40, 160, 80),     // 10: bright green
        Color::rgb(200, 140, 20),    // 11: bright yellow
        Color::rgb(40, 130, 220),    // 12: bright blue
        Color::rgb(180, 60, 180),    // 13: bright magenta
        Color::rgb(40, 170, 200),    // 14: bright cyan
        Color::rgb(50, 50, 60),      // 15: bright white
    ],
};

/// Terax Catppuccin — warm dark theme
pub const TERAX_CATPUCCIN: Theme = Theme {
    background: Color::rgb(30, 30, 46),
    foreground: Color::rgb(205, 214, 244),
    card: Color::rgb(36, 36, 54),
    card_foreground: Color::rgb(205, 214, 244),
    popover: Color::rgb(58, 58, 76),
    popover_foreground: Color::rgb(205, 214, 244),
    primary: Color::rgb(245, 194, 231),
    primary_foreground: Color::rgb(30, 30, 46),
    secondary: Color::rgb(49, 50, 68),
    secondary_foreground: Color::rgb(205, 214, 244),
    muted: Color::rgb(36, 36, 54),
    muted_foreground: Color::rgb(147, 153, 178),
    accent: Color::rgb(245, 194, 231),
    accent_foreground: Color::rgb(30, 30, 46),
    destructive: Color::rgb(243, 139, 168),
    border: Color::rgb(69, 71, 90),
    input: Color::rgb(69, 71, 90),
    ring: Color::rgb(137, 220, 235),
    sidebar_background: Color::rgb(24, 24, 36),
    sidebar_foreground: Color::rgb(205, 214, 244),
    sidebar_primary: Color::rgb(203, 166, 247),
    sidebar_border: Color::rgb(49, 50, 68),
    radius: 10.0,
    success: Color::rgb(166, 227, 161),
    error: Color::rgb(243, 139, 168),
    warning: Color::rgb(249, 226, 175),
    info: Color::rgb(137, 220, 235),
    ansi: [
        Color::rgb(30, 30, 46),
        Color::rgb(243, 139, 168),
        Color::rgb(166, 227, 161),
        Color::rgb(249, 226, 175),
        Color::rgb(137, 220, 235),
        Color::rgb(203, 166, 247),
        Color::rgb(148, 226, 213),
        Color::rgb(205, 214, 244),
        Color::rgb(108, 112, 134),
        Color::rgb(250, 179, 135),
        Color::rgb(166, 227, 161),
        Color::rgb(249, 226, 175),
        Color::rgb(137, 220, 235),
        Color::rgb(245, 194, 231),
        Color::rgb(94, 214, 215),
        Color::rgb(245, 224, 220),
    ],
};

/// Backward-compatible alias
pub const CATPPUCCIN_MOCHA: Theme = TERAX_CATPUCCIN;

/// Dracula — purple-tinted dark theme
pub const DRACULA: Theme = Theme {
    background: Color::rgb(40, 42, 54),
    foreground: Color::rgb(248, 248, 242),
    card: Color::rgb(48, 50, 64),
    card_foreground: Color::rgb(248, 248, 242),
    popover: Color::rgb(62, 64, 80),
    popover_foreground: Color::rgb(248, 248, 242),
    primary: Color::rgb(255, 121, 198),
    primary_foreground: Color::rgb(40, 42, 54),
    secondary: Color::rgb(55, 57, 72),
    secondary_foreground: Color::rgb(248, 248, 242),
    muted: Color::rgb(48, 50, 64),
    muted_foreground: Color::rgb(172, 172, 192),
    accent: Color::rgb(255, 121, 198),
    accent_foreground: Color::rgb(40, 42, 54),
    destructive: Color::rgb(255, 85, 85),
    border: Color::rgb(68, 71, 90),
    input: Color::rgb(68, 71, 90),
    ring: Color::rgb(189, 147, 249),
    sidebar_background: Color::rgb(33, 34, 44),
    sidebar_foreground: Color::rgb(248, 248, 242),
    sidebar_primary: Color::rgb(189, 147, 249),
    sidebar_border: Color::rgb(55, 57, 72),
    radius: 10.0,
    success: Color::rgb(80, 250, 123),
    error: Color::rgb(255, 85, 85),
    warning: Color::rgb(241, 250, 140),
    info: Color::rgb(139, 233, 253),
    ansi: [
        Color::rgb(40, 42, 54),
        Color::rgb(255, 85, 85),
        Color::rgb(80, 250, 123),
        Color::rgb(241, 250, 140),
        Color::rgb(139, 233, 253),
        Color::rgb(189, 147, 249),
        Color::rgb(139, 233, 253),
        Color::rgb(248, 248, 242),
        Color::rgb(68, 71, 90),
        Color::rgb(255, 121, 198),
        Color::rgb(80, 250, 123),
        Color::rgb(241, 250, 140),
        Color::rgb(118, 162, 248),
        Color::rgb(255, 121, 198),
        Color::rgb(139, 233, 253),
        Color::rgb(255, 255, 255),
    ],
};

/// Terax Nord — cool blue-gray theme
pub const TERAX_NORD: Theme = Theme {
    background: Color::rgb(46, 52, 64),
    foreground: Color::rgb(216, 222, 233),
    card: Color::rgb(59, 66, 82),
    card_foreground: Color::rgb(216, 222, 233),
    popover: Color::rgb(76, 86, 106),
    popover_foreground: Color::rgb(216, 222, 233),
    primary: Color::rgb(180, 142, 173),
    primary_foreground: Color::rgb(46, 52, 64),
    secondary: Color::rgb(67, 76, 94),
    secondary_foreground: Color::rgb(216, 222, 233),
    muted: Color::rgb(59, 66, 82),
    muted_foreground: Color::rgb(163, 190, 140),
    accent: Color::rgb(180, 142, 173),
    accent_foreground: Color::rgb(46, 52, 64),
    destructive: Color::rgb(191, 97, 106),
    border: Color::rgb(76, 86, 106),
    input: Color::rgb(76, 86, 106),
    ring: Color::rgb(143, 188, 187),
    sidebar_background: Color::rgb(39, 46, 56),
    sidebar_foreground: Color::rgb(216, 222, 233),
    sidebar_primary: Color::rgb(143, 188, 187),
    sidebar_border: Color::rgb(67, 76, 94),
    radius: 10.0,
    success: Color::rgb(163, 190, 140),
    error: Color::rgb(191, 97, 106),
    warning: Color::rgb(235, 203, 139),
    info: Color::rgb(143, 188, 187),
    ansi: [
        Color::rgb(46, 52, 64),
        Color::rgb(191, 97, 106),
        Color::rgb(163, 190, 140),
        Color::rgb(235, 203, 139),
        Color::rgb(129, 161, 193),
        Color::rgb(180, 142, 173),
        Color::rgb(143, 188, 187),
        Color::rgb(216, 222, 233),
        Color::rgb(76, 86, 106),
        Color::rgb(191, 97, 106),
        Color::rgb(163, 190, 140),
        Color::rgb(235, 203, 139),
        Color::rgb(143, 188, 187),
        Color::rgb(180, 142, 173),
        Color::rgb(216, 222, 233),
        Color::rgb(236, 239, 244),
    ],
};

/// Backward-compatible alias
pub const NORD: Theme = TERAX_NORD;

/// Terax Tokyo Night — dark blue-purple theme
pub const TERAX_TOKYO_NIGHT: Theme = Theme {
    background: Color::rgb(26, 27, 38),
    foreground: Color::rgb(192, 202, 245),
    card: Color::rgb(36, 40, 59),
    card_foreground: Color::rgb(192, 202, 245),
    popover: Color::rgb(56, 60, 82),
    popover_foreground: Color::rgb(192, 202, 245),
    primary: Color::rgb(187, 154, 247),
    primary_foreground: Color::rgb(26, 27, 38),
    secondary: Color::rgb(46, 50, 70),
    secondary_foreground: Color::rgb(192, 202, 245),
    muted: Color::rgb(36, 40, 59),
    muted_foreground: Color::rgb(137, 143, 189),
    accent: Color::rgb(187, 154, 247),
    accent_foreground: Color::rgb(26, 27, 38),
    destructive: Color::rgb(247, 118, 142),
    border: Color::rgb(56, 60, 82),
    input: Color::rgb(56, 60, 82),
    ring: Color::rgb(125, 167, 221),
    sidebar_background: Color::rgb(22, 23, 32),
    sidebar_foreground: Color::rgb(192, 202, 245),
    sidebar_primary: Color::rgb(122, 162, 247),
    sidebar_border: Color::rgb(46, 50, 70),
    radius: 10.0,
    success: Color::rgb(158, 206, 106),
    error: Color::rgb(247, 118, 142),
    warning: Color::rgb(224, 175, 104),
    info: Color::rgb(125, 167, 221),
    ansi: [
        Color::rgb(26, 27, 38),
        Color::rgb(247, 118, 142),
        Color::rgb(158, 206, 106),
        Color::rgb(224, 175, 104),
        Color::rgb(125, 167, 221),
        Color::rgb(187, 154, 247),
        Color::rgb(125, 207, 221),
        Color::rgb(192, 202, 245),
        Color::rgb(86, 95, 137),
        Color::rgb(247, 118, 142),
        Color::rgb(158, 206, 106),
        Color::rgb(224, 175, 104),
        Color::rgb(125, 167, 221),
        Color::rgb(202, 158, 230),
        Color::rgb(125, 207, 221),
        Color::rgb(226, 228, 255),
    ],
};

/// Backward-compatible alias
pub const TOKYO_NIGHT: Theme = TERAX_TOKYO_NIGHT;

/// Rose Pine — muted rose theme
pub const ROSE_PINE: Theme = Theme {
    background: Color::rgb(25, 23, 36),
    foreground: Color::rgb(224, 222, 244),
    card: Color::rgb(38, 35, 53),
    card_foreground: Color::rgb(224, 222, 244),
    popover: Color::rgb(76, 71, 104),
    popover_foreground: Color::rgb(224, 222, 244),
    primary: Color::rgb(235, 188, 186),
    primary_foreground: Color::rgb(25, 23, 36),
    secondary: Color::rgb(57, 53, 82),
    secondary_foreground: Color::rgb(224, 222, 244),
    muted: Color::rgb(38, 35, 53),
    muted_foreground: Color::rgb(144, 140, 170),
    accent: Color::rgb(235, 188, 186),
    accent_foreground: Color::rgb(25, 23, 36),
    destructive: Color::rgb(235, 111, 146),
    border: Color::rgb(76, 71, 104),
    input: Color::rgb(76, 71, 104),
    ring: Color::rgb(196, 167, 231),
    sidebar_background: Color::rgb(21, 19, 30),
    sidebar_foreground: Color::rgb(224, 222, 244),
    sidebar_primary: Color::rgb(196, 167, 231),
    sidebar_border: Color::rgb(57, 53, 82),
    radius: 10.0,
    success: Color::rgb(156, 207, 216),
    error: Color::rgb(235, 111, 146),
    warning: Color::rgb(246, 193, 119),
    info: Color::rgb(156, 207, 216),
    ansi: [
        Color::rgb(25, 23, 36),
        Color::rgb(235, 111, 146),
        Color::rgb(156, 207, 216),
        Color::rgb(246, 193, 119),
        Color::rgb(130, 170, 255),
        Color::rgb(196, 167, 231),
        Color::rgb(156, 207, 216),
        Color::rgb(224, 222, 244),
        Color::rgb(110, 106, 134),
        Color::rgb(235, 111, 146),
        Color::rgb(156, 207, 216),
        Color::rgb(246, 193, 119),
        Color::rgb(130, 170, 255),
        Color::rgb(235, 188, 186),
        Color::rgb(156, 207, 216),
        Color::rgb(255, 255, 255),
    ],
};

/// Gruvbox — retro warm theme
pub const GRUVBOX: Theme = Theme {
    background: Color::rgb(29, 32, 33),
    foreground: Color::rgb(235, 219, 178),
    card: Color::rgb(40, 40, 40),
    card_foreground: Color::rgb(235, 219, 178),
    popover: Color::rgb(80, 73, 69),
    popover_foreground: Color::rgb(235, 219, 178),
    primary: Color::rgb(214, 153, 64),
    primary_foreground: Color::rgb(29, 32, 33),
    secondary: Color::rgb(50, 48, 47),
    secondary_foreground: Color::rgb(235, 219, 178),
    muted: Color::rgb(40, 40, 40),
    muted_foreground: Color::rgb(189, 174, 147),
    accent: Color::rgb(214, 153, 64),
    accent_foreground: Color::rgb(29, 32, 33),
    destructive: Color::rgb(250, 189, 47),
    border: Color::rgb(80, 73, 69),
    input: Color::rgb(80, 73, 69),
    ring: Color::rgb(131, 165, 152),
    sidebar_background: Color::rgb(24, 26, 27),
    sidebar_foreground: Color::rgb(235, 219, 178),
    sidebar_primary: Color::rgb(175, 58, 3),
    sidebar_border: Color::rgb(50, 48, 47),
    radius: 10.0,
    success: Color::rgb(184, 187, 38),
    error: Color::rgb(250, 189, 47),
    warning: Color::rgb(254, 128, 25),
    info: Color::rgb(131, 165, 152),
    ansi: [
        Color::rgb(29, 32, 33),
        Color::rgb(250, 189, 47),
        Color::rgb(184, 187, 38),
        Color::rgb(254, 128, 25),
        Color::rgb(131, 165, 152),
        Color::rgb(211, 134, 155),
        Color::rgb(142, 192, 124),
        Color::rgb(235, 219, 178),
        Color::rgb(124, 111, 100),
        Color::rgb(254, 128, 25),
        Color::rgb(184, 187, 38),
        Color::rgb(254, 128, 25),
        Color::rgb(131, 165, 152),
        Color::rgb(214, 153, 64),
        Color::rgb(142, 192, 124),
        Color::rgb(251, 241, 199),
    ],
};

/// Solarized Dark — precision-crafted dark theme
pub const SOLARIZED_DARK: Theme = Theme {
    background: Color::rgb(0, 43, 54),
    foreground: Color::rgb(131, 148, 150),
    card: Color::rgb(7, 54, 66),
    card_foreground: Color::rgb(131, 148, 150),
    popover: Color::rgb(101, 123, 131),
    popover_foreground: Color::rgb(131, 148, 150),
    primary: Color::rgb(181, 137, 0),
    primary_foreground: Color::rgb(0, 43, 54),
    secondary: Color::rgb(88, 110, 117),
    secondary_foreground: Color::rgb(131, 148, 150),
    muted: Color::rgb(7, 54, 66),
    muted_foreground: Color::rgb(147, 161, 161),
    accent: Color::rgb(181, 137, 0),
    accent_foreground: Color::rgb(0, 43, 54),
    destructive: Color::rgb(220, 50, 47),
    border: Color::rgb(88, 110, 117),
    input: Color::rgb(88, 110, 117),
    ring: Color::rgb(38, 139, 210),
    sidebar_background: Color::rgb(0, 36, 46),
    sidebar_foreground: Color::rgb(131, 148, 150),
    sidebar_primary: Color::rgb(203, 75, 22),
    sidebar_border: Color::rgb(88, 110, 117),
    radius: 10.0,
    success: Color::rgb(133, 153, 0),
    error: Color::rgb(220, 50, 47),
    warning: Color::rgb(181, 137, 0),
    info: Color::rgb(38, 139, 210),
    ansi: [
        Color::rgb(0, 43, 54),
        Color::rgb(220, 50, 47),
        Color::rgb(133, 153, 0),
        Color::rgb(181, 137, 0),
        Color::rgb(38, 139, 210),
        Color::rgb(108, 113, 196),
        Color::rgb(42, 161, 152),
        Color::rgb(238, 232, 213),
        Color::rgb(88, 110, 117),
        Color::rgb(203, 75, 22),
        Color::rgb(147, 161, 161),
        Color::rgb(100, 123, 131),
        Color::rgb(131, 148, 150),
        Color::rgb(131, 148, 150),
        Color::rgb(147, 161, 161),
        Color::rgb(253, 246, 227),
    ],
};

/// One Dark — Atom One Dark theme
pub const ONE_DARK: Theme = Theme {
    background: Color::rgb(40, 44, 52),
    foreground: Color::rgb(171, 178, 191),
    card: Color::rgb(44, 48, 58),
    card_foreground: Color::rgb(171, 178, 191),
    popover: Color::rgb(60, 64, 78),
    popover_foreground: Color::rgb(171, 178, 191),
    primary: Color::rgb(198, 120, 221),
    primary_foreground: Color::rgb(40, 44, 52),
    secondary: Color::rgb(52, 56, 68),
    secondary_foreground: Color::rgb(171, 178, 191),
    muted: Color::rgb(44, 48, 58),
    muted_foreground: Color::rgb(152, 159, 172),
    accent: Color::rgb(198, 120, 221),
    accent_foreground: Color::rgb(40, 44, 52),
    destructive: Color::rgb(224, 108, 117),
    border: Color::rgb(60, 64, 78),
    input: Color::rgb(60, 64, 78),
    ring: Color::rgb(97, 175, 239),
    sidebar_background: Color::rgb(34, 37, 44),
    sidebar_foreground: Color::rgb(171, 178, 191),
    sidebar_primary: Color::rgb(86, 182, 194),
    sidebar_border: Color::rgb(52, 56, 68),
    radius: 10.0,
    success: Color::rgb(152, 195, 121),
    error: Color::rgb(224, 108, 117),
    warning: Color::rgb(229, 192, 123),
    info: Color::rgb(86, 182, 194),
    ansi: [
        Color::rgb(40, 44, 52),
        Color::rgb(224, 108, 117),
        Color::rgb(152, 195, 121),
        Color::rgb(229, 192, 123),
        Color::rgb(97, 175, 239),
        Color::rgb(198, 120, 221),
        Color::rgb(86, 182, 194),
        Color::rgb(171, 178, 191),
        Color::rgb(92, 99, 112),
        Color::rgb(224, 108, 117),
        Color::rgb(152, 195, 121),
        Color::rgb(229, 192, 123),
        Color::rgb(97, 175, 239),
        Color::rgb(198, 120, 221),
        Color::rgb(86, 182, 194),
        Color::rgb(223, 225, 229),
    ],
};

/// Monokai Pro — vibrant dark theme
pub const MONOKAI_PRO: Theme = Theme {
    background: Color::rgb(45, 42, 46),
    foreground: Color::rgb(252, 252, 250),
    card: Color::rgb(55, 52, 56),
    card_foreground: Color::rgb(252, 252, 250),
    popover: Color::rgb(80, 77, 81),
    popover_foreground: Color::rgb(252, 252, 250),
    primary: Color::rgb(171, 154, 232),
    primary_foreground: Color::rgb(45, 42, 46),
    secondary: Color::rgb(65, 62, 66),
    secondary_foreground: Color::rgb(252, 252, 250),
    muted: Color::rgb(55, 52, 56),
    muted_foreground: Color::rgb(198, 198, 198),
    accent: Color::rgb(171, 154, 232),
    accent_foreground: Color::rgb(45, 42, 46),
    destructive: Color::rgb(255, 95, 86),
    border: Color::rgb(80, 77, 81),
    input: Color::rgb(80, 77, 81),
    ring: Color::rgb(171, 154, 232),
    sidebar_background: Color::rgb(38, 36, 40),
    sidebar_foreground: Color::rgb(252, 252, 250),
    sidebar_primary: Color::rgb(252, 152, 89),
    sidebar_border: Color::rgb(65, 62, 66),
    radius: 10.0,
    success: Color::rgb(169, 220, 118),
    error: Color::rgb(255, 95, 86),
    warning: Color::rgb(252, 232, 130),
    info: Color::rgb(120, 220, 232),
    ansi: [
        Color::rgb(45, 42, 46),
        Color::rgb(255, 95, 86),
        Color::rgb(169, 220, 118),
        Color::rgb(252, 232, 130),
        Color::rgb(120, 220, 232),
        Color::rgb(171, 154, 232),
        Color::rgb(120, 220, 232),
        Color::rgb(252, 252, 250),
        Color::rgb(123, 120, 124),
        Color::rgb(255, 95, 86),
        Color::rgb(169, 220, 118),
        Color::rgb(252, 232, 130),
        Color::rgb(120, 220, 232),
        Color::rgb(252, 152, 89),
        Color::rgb(120, 220, 232),
        Color::rgb(255, 255, 255),
    ],
};

/// Cyberpunk — neon dark theme
pub const CYBERPUNK: Theme = Theme {
    background: Color::rgb(10, 10, 20),
    foreground: Color::rgb(200, 200, 220),
    card: Color::rgb(15, 15, 30),
    card_foreground: Color::rgb(200, 200, 220),
    popover: Color::rgb(35, 35, 60),
    popover_foreground: Color::rgb(200, 200, 220),
    primary: Color::rgb(255, 0, 100),
    primary_foreground: Color::rgb(10, 10, 20),
    secondary: Color::rgb(25, 25, 45),
    secondary_foreground: Color::rgb(200, 200, 220),
    muted: Color::rgb(15, 15, 30),
    muted_foreground: Color::rgb(140, 140, 170),
    accent: Color::rgb(255, 0, 100),
    accent_foreground: Color::rgb(10, 10, 20),
    destructive: Color::rgb(255, 0, 80),
    border: Color::rgb(35, 35, 60),
    input: Color::rgb(35, 35, 60),
    ring: Color::rgb(255, 0, 100),
    sidebar_background: Color::rgb(8, 8, 16),
    sidebar_foreground: Color::rgb(200, 200, 220),
    sidebar_primary: Color::rgb(0, 200, 255),
    sidebar_border: Color::rgb(25, 25, 45),
    radius: 10.0,
    success: Color::rgb(0, 255, 136),
    error: Color::rgb(255, 0, 80),
    warning: Color::rgb(255, 200, 0),
    info: Color::rgb(0, 200, 255),
    ansi: [
        Color::rgb(10, 10, 20),
        Color::rgb(255, 0, 80),
        Color::rgb(0, 255, 136),
        Color::rgb(255, 200, 0),
        Color::rgb(0, 200, 255),
        Color::rgb(255, 0, 100),
        Color::rgb(0, 220, 220),
        Color::rgb(200, 200, 220),
        Color::rgb(80, 80, 110),
        Color::rgb(255, 50, 120),
        Color::rgb(50, 255, 160),
        Color::rgb(255, 220, 50),
        Color::rgb(50, 220, 255),
        Color::rgb(255, 50, 150),
        Color::rgb(50, 240, 240),
        Color::rgb(240, 240, 255),
    ],
};

/// Total number of built-in themes
pub const THEME_COUNT: usize = 10;

pub fn get_theme(idx: usize) -> &'static Theme {
    match idx % THEME_COUNT {
        0 => &TERAX_DARK,
        1 => &TERAX_LIGHT,
        2 => &TERAX_CATPUCCIN,
        3 => &TERAX_TOKYO_NIGHT,
        4 => &TERAX_NORD,
        5 => &DRACULA,
        6 => &ROSE_PINE,
        7 => &GRUVBOX,
        8 => &SOLARIZED_DARK,
        9 => &ONE_DARK,
        _ => &MONOKAI_PRO,
    }
}

pub fn get_theme_name(idx: usize) -> &'static str {
    match idx % THEME_COUNT {
        0 => "Terax Dark",
        1 => "Terax Light",
        2 => "Catppuccin",
        3 => "Tokyo Night",
        4 => "Nord",
        5 => "Dracula",
        6 => "Rose Pine",
        7 => "Gruvbox",
        8 => "Solarized Dark",
        9 => "One Dark",
        _ => "Monokai Pro",
    }
}

/// Map a VGA attribute color index to the current theme's color (standalone fn for backward compat)
pub fn ansi_color(theme: &Theme, idx: u8) -> Color {
    theme.ansi_color(idx)
}

// ── Compatibility aliases (backward compat for flat references) ──
// These reference the default TERAX_DARK theme.
pub const BG: Color = TERAX_DARK.background;
pub const FG: Color = TERAX_DARK.foreground;
pub const BORDER: Color = Color::rgb(69, 71, 90);
pub const BORDER_FOCUS: Color = TERAX_DARK.ring;
pub const DIM: Color = TERAX_DARK.muted_foreground;
pub const TERM_FG: Color = Color::rgb(200, 210, 200);
pub const TERM_PROMPT: Color = Color::rgb(80, 220, 120);
pub const TERM_HEADER: Color = Color::rgb(80, 180, 255);
pub const TERM_ERROR: Color = Color::rgb(255, 80, 80);
pub const TERM_CURSOR: Color = TERAX_DARK.ring;
pub const ACCENT: Color = TERAX_DARK.accent;
pub const LINE: Color = Color::rgb(35, 35, 35);
pub const CURSOR: Color = TERAX_DARK.ring;
pub const INPUT_BG: Color = Color::rgb(25, 25, 25);
