//! Theme — Ratatui-inspired dark terminal theme
use super::color::Color;

pub const BG: Color = Color::rgb(30, 30, 46);            // Mocha Base
pub const FG: Color = Color::rgb(205, 214, 244);         // Mocha Text
pub const DIM: Color = Color::rgb(108, 112, 134);        // Mocha Overlay1
pub const BORDER: Color = Color::rgb(69, 71, 90);        // Mocha Overlay0
pub const BORDER_FOCUS: Color = Color::rgb(137, 220, 235); // Mocha Sapphire
pub const TITLE_BG: Color = Color::rgb(49, 50, 68);      // Mocha Surface0
pub const ACCENT: Color = Color::rgb(245, 194, 231);     // Mocha Pink
pub const CURSOR: Color = Color::rgb(137, 220, 235);     // Mocha Sapphire

pub const ANSI_RED: Color = Color::rgb(243, 139, 168);   // Red
pub const ANSI_GREEN: Color = Color::rgb(166, 227, 161); // Green
pub const ANSI_YELLOW: Color = Color::rgb(249, 226, 175);// Yellow
pub const ANSI_BLUE: Color = Color::rgb(137, 220, 235);  // Sapphire
pub const ANSI_MAGENTA: Color = Color::rgb(203, 166, 247);// Mauve
pub const ANSI_CYAN: Color = Color::rgb(148, 226, 213);  // Teal
pub const ANSI_WHITE: Color = Color::rgb(205, 214, 244); // Text
pub const ANSI_BLACK: Color = Color::rgb(30, 30, 46);    // Base
pub const ANSI_BRIGHT_BLACK: Color = Color::rgb(108, 112, 134);
pub const ANSI_BRIGHT_RED: Color = Color::rgb(250, 179, 135);
pub const ANSI_BRIGHT_GREEN: Color = Color::rgb(166, 227, 161);
pub const ANSI_BRIGHT_YELLOW: Color = Color::rgb(249, 226, 175);
pub const ANSI_BRIGHT_BLUE: Color = Color::rgb(137, 220, 235);
pub const ANSI_BRIGHT_MAGENTA: Color = Color::rgb(245, 194, 231);
pub const ANSI_BRIGHT_CYAN: Color = Color::rgb(94, 214, 215);
pub const ANSI_BRIGHT_WHITE: Color = Color::rgb(245, 224, 220);
