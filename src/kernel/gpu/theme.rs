//! Theme — Catppuccin Mocha-inspired palette for a beautiful dark desktop
//!
//! Inspired by macOS Sequoia, Windows 11 Mica, Ghostty, and Warp terminal.

use super::color::Color;

// === WALLPAPER ===
// Aurora gradient: deep navy → rich purple → teal accent
pub const WALL_BG_TOP: Color = Color::rgb(24, 24, 36);       // Base
pub const WALL_BG_MID: Color = Color::rgb(49, 50, 68);       // Surface0
pub const WALL_BG_BOT: Color = Color::rgb(30, 29, 46);       // Mantle
pub const WALL_ACCENT1: Color = Color::rgb(137, 220, 235);   // Sapphire
pub const WALL_ACCENT2: Color = Color::rgb(245, 224, 220);   // Rosewater
pub const WALL_ACCENT3: Color = Color::rgb(180, 190, 254);   // Lavender

// === GLASS PANELS (taskbar + window backgrounds) ===
pub const GLASS_BG: Color = Color::rgb(30, 30, 46);          // Base (12% opacity simulated)
pub const GLASS_BORDER: Color = Color::rgb(69, 71, 90);      // Overlay0
pub const GLASS_HIGHLIGHT: Color = Color::rgb(88, 91, 112);  // Overlay1

// === TASKBAR ===
pub const TASKBAR_BG: Color = Color::rgb(24, 24, 36);        // Base
pub const TASKBAR_BORDER_TOP: Color = Color::rgb(49, 50, 68); // Surface0
pub const TASKBAR_TEXT: Color = Color::rgb(205, 214, 244);    // Text
pub const TASKBAR_DIM: Color = Color::rgb(147, 153, 178);    // Subtext0
pub const TASKBAR_ACTIVE_BG: Color = Color::rgb(49, 50, 68); // Surface0
pub const TASKBAR_HOVER_BG: Color = Color::rgb(35, 35, 50);  // Surface1
pub const START_BTN_BG: Color = Color::rgb(137, 220, 235);   // Sapphire (accent)
pub const START_BTN_TEXT: Color = Color::rgb(30, 30, 46);     // Base (dark on accent)

// === WINDOWS ===
pub const WIN_TITLE_BG: Color = Color::rgb(30, 30, 46);      // Base
pub const WIN_TITLE_ACTIVE: Color = Color::rgb(137, 220, 235); // Sapphire accent line
pub const WIN_TITLE_FG: Color = Color::rgb(205, 214, 244);   // Text
pub const WIN_BG: Color = Color::rgb(24, 24, 36);             // Crust (deep)
pub const WIN_BORDER: Color = Color::rgb(49, 50, 68);        // Surface0
pub const WIN_BORDER_ACTIVE: Color = Color::rgb(137, 220, 235); // Sapphire
pub const WIN_SHADOW: Color = Color::rgb(17, 17, 27);        // Shadow

// Window buttons
pub const WIN_CLOSE_BG: Color = Color::rgb(243, 139, 168);   // Red
pub const WIN_CLOSE_HOVER: Color = Color::rgb(250, 179, 135); // Peach
pub const WIN_MIN_BG: Color = Color::rgb(166, 227, 161);     // Green
pub const WIN_MAX_BG: Color = Color::rgb(249, 226, 175);     // Yellow

// === TERMINAL ===
pub const TERM_BG: Color = Color::rgb(24, 24, 36);           // Crust
pub const TERM_FG: Color = Color::rgb(205, 214, 244);        // Text
pub const TERM_CURSOR: Color = Color::rgb(137, 220, 235);    // Sapphire
pub const TERM_SELECTION: Color = Color::rgb(69, 71, 90);    // Overlay0
pub const TERM_SCROLLBAR: Color = Color::rgb(49, 50, 68);    // Surface0

// ANSI colors (Catppuccin Mocha)
pub const ANSI_BLACK: Color = Color::rgb(24, 24, 36);        // Base
pub const ANSI_RED: Color = Color::rgb(243, 139, 168);       // Red
pub const ANSI_GREEN: Color = Color::rgb(166, 227, 161);     // Green
pub const ANSI_YELLOW: Color = Color::rgb(249, 226, 175);    // Yellow
pub const ANSI_BLUE: Color = Color::rgb(137, 220, 235);      // Sapphire
pub const ANSI_MAGENTA: Color = Color::rgb(203, 166, 247);   // Mauve
pub const ANSI_CYAN: Color = Color::rgb(148, 226, 213);      // Teal
pub const ANSI_WHITE: Color = Color::rgb(205, 214, 244);     // Text
pub const ANSI_BRIGHT_BLACK: Color = Color::rgb(88, 91, 112); // Overlay1
pub const ANSI_BRIGHT_RED: Color = Color::rgb(250, 179, 135); // Flamingo+Peach
pub const ANSI_BRIGHT_GREEN: Color = Color::rgb(166, 227, 161); // Green
pub const ANSI_BRIGHT_YELLOW: Color = Color::rgb(249, 226, 175);
pub const ANSI_BRIGHT_BLUE: Color = Color::rgb(137, 220, 235);
pub const ANSI_BRIGHT_MAGENTA: Color = Color::rgb(245, 194, 231); // Pink
pub const ANSI_BRIGHT_CYAN: Color = Color::rgb(94, 214, 215);    // Sky
pub const ANSI_BRIGHT_WHITE: Color = Color::rgb(245, 224, 220);  // Rosewater

// Prompt colors
pub const PROMPT_USER: Color = Color::rgb(166, 227, 161);     // Green
pub const PROMPT_PATH: Color = Color::rgb(137, 220, 235);     // Sapphire
pub const PROMPT_SYMBOL: Color = Color::rgb(245, 194, 231);   // Pink
