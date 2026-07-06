//! Theme — global color palette for the ANKH desktop
//!
//! Every UI element references these constants instead of hardcoded colors.

use super::color::Color;

// Desktop
pub const DESKTOP_TOP: Color = Color::rgb(10, 12, 28);
pub const DESKTOP_BOT: Color = Color::rgb(24, 18, 48);
pub const LOGO_COLOR: Color = Color::rgb(80, 200, 255);

// Taskbar
pub const TASKBAR_BG: Color = Color::rgb(16, 18, 32);
pub const TASKBAR_BORDER: Color = Color::rgb(40, 44, 64);
pub const TASKBAR_TEXT: Color = Color::rgb(200, 200, 220);
pub const TASKBAR_ACTIVE: Color = Color::rgb(40, 120, 220);
pub const TASKBAR_HOVER: Color = Color::rgb(50, 55, 75);
pub const START_BTN_BG: Color = Color::rgb(30, 80, 180);
pub const START_BTN_TEXT: Color = Color::WHITE;

// Windows
pub const WIN_TITLE_BG: Color = Color::rgb(32, 36, 56);
pub const WIN_TITLE_FG: Color = Color::rgb(220, 220, 240);
pub const WIN_TITLE_ACTIVE: Color = Color::rgb(40, 120, 220);
pub const WIN_BG: Color = Color::rgb(24, 26, 40);
pub const WIN_BORDER: Color = Color::rgb(60, 65, 90);
pub const WIN_BORDER_ACTIVE: Color = Color::rgb(80, 140, 240);
pub const WIN_CLOSE_BG: Color = Color::rgb(200, 60, 60);
pub const WIN_CLOSE_FG: Color = Color::WHITE;
pub const WIN_MIN_BG: Color = Color::rgb(60, 60, 80);
pub const WIN_MAX_BG: Color = Color::rgb(60, 60, 80);

// Terminal
pub const TERM_BG: Color = Color::rgb(12, 14, 24);
pub const TERM_FG: Color = Color::rgb(200, 210, 200);
pub const TERM_PROMPT: Color = Color::rgb(80, 220, 120);
pub const TERM_CURSOR: Color = Color::rgb(80, 220, 120);
pub const TERM_ERROR: Color = Color::rgb(255, 80, 80);
pub const TERM_HEADER: Color = Color::rgb(80, 180, 255);

// Widget colors
pub const BTN_BG: Color = Color::rgb(50, 55, 80);
pub const BTN_FG: Color = Color::rgb(220, 220, 240);
pub const BTN_PRESS: Color = Color::rgb(35, 40, 65);
pub const INPUT_BG: Color = Color::rgb(20, 22, 36);
pub const INPUT_FG: Color = Color::rgb(200, 210, 200);
pub const INPUT_BORDER: Color = Color::rgb(60, 65, 90);
