//! Theme — MiMo Code inspired dark minimalist palette

use super::color::Color;

// === BACKGROUND ===
pub const BG: Color = Color::rgb(18, 18, 18);           // Near black
pub const BG_LIGHTER: Color = Color::rgb(24, 24, 24);   // Slightly lighter

// === BRANDING ===
pub const BRAND_ACCENT: Color = Color::rgb(234, 102, 48); // Orange (MiMo orange)
pub const BRAND_DIM: Color = Color::rgb(120, 120, 120);   // Gray subtitle
pub const BRAND_WHITE: Color = Color::rgb(200, 200, 200); // White text
pub const BRAND_DARK: Color = Color::rgb(80, 80, 80);     // Dark gray

// === INPUT BOX ===
pub const INPUT_BG: Color = Color::rgb(32, 32, 32);      // Dark glass
pub const INPUT_BORDER: Color = Color::rgb(50, 50, 50);  // Subtle border
pub const INPUT_ACCENT: Color = Color::rgb(234, 102, 48); // Orange left bar
pub const INPUT_TEXT: Color = Color::rgb(160, 160, 160);  // Placeholder
pub const INPUT_ACTIVE: Color = Color::rgb(220, 220, 220); // Active text

// === TERMINAL OUTPUT ===
pub const TERM_FG: Color = Color::rgb(180, 180, 180);
pub const TERM_PROMPT: Color = Color::rgb(234, 102, 48);  // Orange
pub const TERM_PATH: Color = Color::rgb(120, 180, 255);   // Blue
pub const TERM_CURSOR: Color = Color::rgb(234, 102, 48);  // Orange block
pub const TERM_ERROR: Color = Color::rgb(234, 80, 80);    // Red
pub const TERM_SUCCESS: Color = Color::rgb(120, 200, 120); // Green
pub const TERM_DIM: Color = Color::rgb(100, 100, 100);    // Dim text

// === SPARKLES ===
pub const SPARKLE: Color = Color::rgb(70, 70, 70);        // Subtle stars
pub const SPARKLE_BRIGHT: Color = Color::rgb(120, 120, 90); // Bright stars

// === DECORATIONS ===
pub const LINE_DOT: Color = Color::rgb(60, 60, 60);      // Dotted decoration
pub const LINE_DASH: Color = Color::rgb(80, 80, 80);     // Dashed decoration

// ANSI colors (muted for dark theme)
pub const ANSI_RED: Color = Color::rgb(234, 80, 80);
pub const ANSI_GREEN: Color = Color::rgb(120, 200, 120);
pub const ANSI_YELLOW: Color = Color::rgb(230, 190, 80);
pub const ANSI_BLUE: Color = Color::rgb(120, 160, 240);
pub const ANSI_MAGENTA: Color = Color::rgb(180, 120, 220);
pub const ANSI_CYAN: Color = Color::rgb(100, 200, 200);
pub const ANSI_WHITE: Color = Color::rgb(200, 200, 200);
pub const ANSI_BLACK: Color = Color::rgb(30, 30, 30);
pub const ANSI_BRIGHT_BLACK: Color = Color::rgb(100, 100, 100);
pub const ANSI_BRIGHT_RED: Color = Color::rgb(255, 100, 100);
pub const ANSI_BRIGHT_GREEN: Color = Color::rgb(140, 220, 140);
pub const ANSI_BRIGHT_YELLOW: Color = Color::rgb(255, 210, 100);
pub const ANSI_BRIGHT_BLUE: Color = Color::rgb(140, 180, 255);
pub const ANSI_BRIGHT_MAGENTA: Color = Color::rgb(200, 140, 240);
pub const ANSI_BRIGHT_CYAN: Color = Color::rgb(120, 220, 220);
pub const ANSI_BRIGHT_WHITE: Color = Color::rgb(240, 240, 240);
