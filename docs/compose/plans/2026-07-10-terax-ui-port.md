# Terax-AI UI/UX Port — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use compose:subagent (recommended) or compose:execute to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Port terax-ai's visual design, layout model, widget system, and animation patterns into ANKH kernel's GPU framebuffer renderer.

**Architecture:** Extend the existing Elm-architecture shell_app with a new layout model matching terax-ai's header/sidebar/workspace/statusbar structure. Add a widget library for interactive elements. Upgrade the theme system to 27+ color slots. Integrate existing animation engine with new transition patterns.

**Tech Stack:** Rust no_std, existing GPU primitives (framebuffer, double_buffer, animation, theme), 8x16 bitmap font (scaled variants).

## Global Constraints

- All code must be `#![no_std]` compatible
- No dynamic allocation beyond existing heap (kmalloc/kfree)
- No external crate dependencies beyond existing (raw-cpuid, libm)
- Max 256 static mut globals (existing budget)
- Framebuffer format: BGRA8888 (native VGA)
- Font: 8x16 bitmap, scaled to 16x32 for emphasis
- Animation tick rate: tied to timer IRQ (100Hz = 10ms ticks)
- All dimensions in pixels (no DPI scaling)
- Theme colors stored as `Color` (RGBA u8x4)

---

## Phase 1: Theme System Upgrade

### Task 1: Extend Theme struct to 27+ color slots

**Covers:** [S4]

**Files:**
- Modify: `src/kernel/gpu/theme.rs`

**Interfaces:**
- Consumes: `Color` from `color.rs`
- Produces: `Theme` struct with 27 UI slots + 16 ANSI + 6 semantic

- [ ] **Step 1: Define the new Theme struct**

Replace the existing `Theme` struct in `src/kernel/gpu/theme.rs` with:

```rust
/// Complete UI theme — 27 UI color slots + 16 ANSI + 6 semantic + typography hints
#[derive(Clone, Copy)]
pub struct Theme {
    // Core UI (matches terax-ai CSS variables)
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
    pub border: Color,
    pub input: Color,
    pub ring: Color,

    // Sidebar-specific
    pub sidebar: Color,
    pub sidebar_foreground: Color,
    pub sidebar_primary: Color,
    pub sidebar_primary_foreground: Color,
    pub sidebar_accent: Color,
    pub sidebar_accent_foreground: Color,
    pub sidebar_border: Color,
    pub sidebar_ring: Color,

    // Layout radius (base radius in pixels)
    pub radius: f32,

    // Semantic aliases
    pub success: Color,
    pub error: Color,
    pub warning: Color,
    pub info: Color,

    // ANSI terminal palette (16 colors)
    pub ansi: [Color; 16],
}
```

- [ ] **Step 2: Convert terax-ai OKLCH dark theme to RGB**

```rust
/// Terax Default Dark — converted from oklch values
pub const TERAX_DARK: Theme = Theme {
    background: Color::rgb(24, 24, 32),       // oklch(0.148 0.004 228.8)
    foreground: Color::rgb(252, 252, 254),    // oklch(0.987 0.002 197.1)
    card: Color::rgb(40, 40, 56),             // oklch(0.218 0.008 223.9)
    card_foreground: Color::rgb(252, 252, 254),
    popover: Color::rgb(40, 40, 56),
    popover_foreground: Color::rgb(252, 252, 254),
    primary: Color::rgb(220, 220, 228),       // oklch(0.925 0.005 214.3)
    primary_foreground: Color::rgb(24, 24, 32),
    secondary: Color::rgb(56, 56, 72),        // oklch(0.275 0.011 216.9)
    secondary_foreground: Color::rgb(220, 220, 228),
    muted: Color::rgb(56, 56, 72),
    muted_foreground: Color::rgb(128, 130, 144), // oklch(0.56 0.021 213.5)
    accent: Color::rgb(56, 56, 72),
    accent_foreground: Color::rgb(252, 252, 254),
    destructive: Color::rgb(220, 60, 70),     // oklch(0.704 0.191 22.216)
    border: Color::new(255, 255, 255, 25),    // white at 10%
    input: Color::new(255, 255, 255, 38),     // white at 15%
    ring: Color::rgb(140, 144, 160),          // oklch(0.723 0.014 214.4)
    radius: 10.0,

    sidebar: Color::rgb(40, 40, 56),
    sidebar_foreground: Color::rgb(220, 220, 228),
    sidebar_primary: Color::rgb(100, 140, 240), // blue accent
    sidebar_primary_foreground: Color::rgb(255, 255, 255),
    sidebar_accent: Color::rgb(56, 56, 72),
    sidebar_accent_foreground: Color::rgb(252, 252, 254),
    sidebar_border: Color::new(255, 255, 255, 15),
    sidebar_ring: Color::rgb(140, 144, 160),

    success: Color::rgb(80, 200, 120),
    error: Color::rgb(220, 60, 70),
    warning: Color::rgb(240, 200, 80),
    info: Color::rgb(100, 180, 240),

    ansi: [
        Color::rgb(24, 24, 32),     // black
        Color::rgb(240, 80, 80),     // red
        Color::rgb(80, 200, 120),    // green
        Color::rgb(240, 200, 80),    // yellow
        Color::rgb(100, 160, 240),   // blue
        Color::rgb(180, 120, 240),   // magenta
        Color::rgb(80, 200, 220),    // cyan
        Color::rgb(220, 220, 228),   // white
        Color::rgb(100, 100, 120),   // bright black
        Color::rgb(255, 120, 120),   // bright red
        Color::rgb(120, 230, 150),   // bright green
        Color::rgb(255, 230, 120),   // bright yellow
        Color::rgb(140, 190, 255),   // bright blue
        Color::rgb(210, 160, 255),   // bright magenta
        Color::rgb(120, 230, 245),   // bright cyan
        Color::rgb(252, 252, 254),   // bright white
    ],
};
```

- [ ] **Step 3: Add helper methods to Theme**

```rust
impl Theme {
    /// Get ANSI color by index (0-15)
    pub fn ansi_color(&self, idx: u8) -> Color {
        self.ansi[(idx & 0x0F) as usize]
    }

    /// Compute a hover variant (lighten by 8%)
    pub fn hover(&self, base: Color) -> Color {
        Color::rgb(
            (base.r as u16 + 20).min(255) as u8,
            (base.g as u16 + 20).min(255) as u8,
            (base.b as u16 + 20).min(255) as u8,
        )
    }

    /// Compute a pressed variant (darken by 8%)
    pub fn pressed(&self, base: Color) -> Color {
        Color::rgb(
            base.r.saturating_sub(20),
            base.g.saturating_sub(20),
            base.b.saturating_sub(20),
        )
    }
}
```

- [ ] **Step 4: Update backward-compat aliases**

Replace the flat constants at the bottom of theme.rs:

```rust
// Backward compat — reference TERAX_DARK
pub const BG: Color = TERAX_DARK.background;
pub const FG: Color = TERAX_DARK.foreground;
pub const BORDER: Color = TERAX_DARK.border;
// ... etc
```

- [ ] **Step 5: Update all files that reference old Theme fields**

Files to update (grep for `theme.bg_base`, `theme.fg`, `theme.border`, etc.):
- `src/kernel/gpu/shell_app.rs`
- `src/kernel/gpu/terminal.rs`
- `src/kernel/gpu/editor.rs`
- `src/kernel/gpu/explorer.rs`
- `src/kernel/gpu/ai_chat.rs`
- `src/kernel/gpu/settings.rs`
- `src/kernel/gpu/git_ui.rs`
- `src/kernel/gpu/agent_ui.rs`
- `src/kernel/gpu/minishell.rs`
- `src/kernel/gpu/panels.rs`

Each file: replace `theme.bg_base` → `theme.background`, `theme.fg` → `theme.foreground`, `theme.border` → `theme.border`, `theme.bg_surface` → `theme.card`, etc.

- [ ] **Step 6: Build and verify**

Run: `cargo build --release --target x86_64-unknown-none`
Expected: Compiles with no errors (warnings OK for unused fields).

---

### Task 2: Add Terax-specific theme variants

**Covers:** [S4]

**Files:**
- Modify: `src/kernel/gpu/theme.rs`

**Interfaces:**
- Consumes: `Theme` struct from Task 1
- Produces: `TERAX_LIGHT`, `TERAX_CATPUCCIN`, `TERAX_NORD`, `TERAX_TOKYO_NIGHT` constants

- [ ] **Step 1: Add 4 terax-ai themes**

```rust
pub const TERAX_LIGHT: Theme = Theme {
    background: Color::rgb(255, 255, 255),
    foreground: Color::rgb(24, 24, 32),
    card: Color::rgb(255, 255, 255),
    card_foreground: Color::rgb(24, 24, 32),
    popover: Color::rgb(255, 255, 255),
    popover_foreground: Color::rgb(24, 24, 32),
    primary: Color::rgb(24, 24, 32),
    primary_foreground: Color::rgb(252, 252, 254),
    secondary: Color::rgb(240, 240, 244),
    secondary_foreground: Color::rgb(24, 24, 32),
    muted: Color::rgb(240, 240, 244),
    muted_foreground: Color::rgb(128, 130, 144),
    accent: Color::rgb(240, 240, 244),
    accent_foreground: Color::rgb(24, 24, 32),
    destructive: Color::rgb(200, 50, 50),
    border: Color::rgb(220, 220, 228),
    input: Color::rgb(220, 220, 228),
    ring: Color::rgb(140, 144, 160),
    radius: 10.0,
    sidebar: Color::rgb(255, 255, 255),
    sidebar_foreground: Color::rgb(24, 24, 32),
    sidebar_primary: Color::rgb(80, 120, 220),
    sidebar_primary_foreground: Color::rgb(255, 255, 255),
    sidebar_accent: Color::rgb(240, 240, 244),
    sidebar_accent_foreground: Color::rgb(24, 24, 32),
    sidebar_border: Color::rgb(220, 220, 228),
    sidebar_ring: Color::rgb(140, 144, 160),
    success: Color::rgb(34, 180, 80),
    error: Color::rgb(200, 50, 50),
    warning: Color::rgb(200, 160, 40),
    info: Color::rgb(60, 140, 220),
    ansi: [ /* light ANSI palette */ ],
};
```

Add similar for CATPUCCIN, TOKYO_NIGHT, NORD by converting their existing RGB values into the new Theme struct format.

- [ ] **Step 2: Update THEME_COUNT and get_theme**

```rust
pub const THEME_COUNT: usize = 5; // terax_dark, terax_light, catppuccin, tokyo_night, nord

pub fn get_theme(idx: usize) -> &'static Theme {
    match idx % THEME_COUNT {
        0 => &TERAX_DARK,
        1 => &TERAX_LIGHT,
        2 => &TERAX_CATPUCCIN,
        3 => &TERAX_TOKYO_NIGHT,
        _ => &TERAX_NORD,
    }
}

pub fn get_theme_name(idx: usize) -> &'static str {
    match idx % THEME_COUNT {
        0 => "Terax Dark",
        1 => "Terax Light",
        2 => "Catppuccin",
        3 => "Tokyo Night",
        _ => "Nord",
    }
}
```

- [ ] **Step 3: Build and verify**

Run: `cargo build --release --target x86_64-unknown-none`

---

## Phase 2: Widget Library

### Task 3: Create widget module with Button, Input, Badge

**Covers:** [S5]

**Files:**
- Create: `src/kernel/gpu/widgets/mod.rs`
- Create: `src/kernel/gpu/widgets/button.rs`
- Create: `src/kernel/gpu/widgets/input.rs`
- Create: `src/kernel/gpu/widgets/badge.rs`

**Interfaces:**
- Consumes: `Framebuffer`, `Color`, `Theme`, `font`, `draw::fill_rounded_rect`
- Produces: `Button::draw()`, `Input::draw()`, `Badge::draw()`

- [ ] **Step 1: Create widgets/mod.rs**

```rust
pub mod button;
pub mod input;
pub mod badge;

pub use button::Button;
pub use input::Input;
pub use badge::Badge;
```

- [ ] **Step 2: Create widgets/button.rs**

```rust
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::framebuffer::Framebuffer;
use crate::kernel::gpu::draw::fill_rounded_rect;
use crate::kernel::gpu::font;
use crate::kernel::gpu::theme::Theme;

#[derive(Clone, Copy, PartialEq)]
pub enum ButtonVariant {
    Filled,     // bg: primary, fg: primary_foreground
    Outline,    // border: primary, bg: transparent
    Ghost,      // bg: transparent, hover: muted
    Destructive,// bg: destructive, fg: white
}

#[derive(Clone, Copy, PartialEq)]
pub enum ButtonSize {
    Xs,     // h=24, text=8px
    Sm,     // h=32, text=8px
    Default,// h=36, text=8px
    Lg,     // h=40, text=8px
}

pub struct Button {
    pub x: f32,
    pub y: f32,
    pub text: &'static str,
    pub variant: ButtonVariant,
    pub size: ButtonSize,
    pub enabled: bool,
    pub hovered: bool,
}

impl Button {
    pub fn new(x: f32, y: f32, text: &'static str) -> Self {
        Button {
            x, y, text,
            variant: ButtonVariant::Filled,
            size: ButtonSize::Default,
            enabled: true,
            hovered: false,
        }
    }

    pub fn width(&self) -> f32 {
        let text_w = self.text.len() as f32 * font::GLYPH_W as f32;
        text_w + 16.0 // 8px padding each side
    }

    pub fn height(&self) -> f32 {
        match self.size {
            ButtonSize::Xs => 24.0,
            ButtonSize::Sm => 32.0,
            ButtonSize::Default => 36.0,
            ButtonSize::Lg => 40.0,
        }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.width()
            && py >= self.y && py < self.y + self.height()
    }

    pub fn draw(&self, fb: &mut Framebuffer, theme: &Theme) {
        let w = self.width();
        let h = self.height();
        let radius = h / 2.0; // fully rounded (pill shape)

        let (bg, fg, border_color) = match self.variant {
            ButtonVariant::Filled => {
                let bg = if self.hovered { theme.hover(theme.primary) } else { theme.primary };
                (bg, theme.primary_foreground, theme.primary)
            }
            ButtonVariant::Outline => {
                let bg = Color::TRANSPARENT;
                let border = if self.hovered { theme.primary } else { theme.border };
                (bg, theme.primary, border)
            }
            ButtonVariant::Ghost => {
                let bg = if self.hovered { theme.muted } else { Color::TRANSPARENT };
                (bg, theme.foreground, Color::TRANSPARENT)
            }
            ButtonVariant::Destructive => {
                let bg = if self.hovered { theme.hover(theme.destructive) } else { theme.destructive };
                (bg, Color::WHITE, theme.destructive)
            }
        };

        // Fill
        if bg.a > 0 {
            fill_rounded_rect(fb, self.x, self.y, w, h, radius, bg);
        }

        // Border (outline variant)
        if self.variant == ButtonVariant::Outline && border_color.a > 0 {
            // Draw 1px border around rounded rect
            // Simplified: just draw the filled bg with border color for now
            fill_rounded_rect(fb, self.x, self.y, w, h, radius, Color::TRANSPARENT);
            // Inner fill
            fill_rounded_rect(fb, self.x + 1.0, self.y + 1.0, w - 2.0, h - 2.0, (radius - 1.0).max(0.0), theme.background);
        }

        // Text centered
        let text_x = self.x + (w - self.text.len() as f32 * font::GLYPH_W as f32) / 2.0;
        let text_y = self.y + (h - font::GLYPH_H as f32) / 2.0;
        font::draw_string(fb, self.text, text_x as u32, text_y as u32, fg, Color::TRANSPARENT);
    }
}
```

- [ ] **Step 3: Create widgets/input.rs**

```rust
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::framebuffer::Framebuffer;
use crate::kernel::gpu::draw::fill_rounded_rect;
use crate::kernel::gpu::font;
use crate::kernel::gpu::theme::Theme;

pub struct Input {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub placeholder: &'static str,
    pub value: [u8; 128],
    pub value_len: usize,
    pub focused: bool,
    pub cursor_pos: usize,
}

impl Input {
    pub fn new(x: f32, y: f32, w: f32, placeholder: &'static str) -> Self {
        Input {
            x, y, w, placeholder,
            value: [0u8; 128],
            value_len: 0,
            focused: false,
            cursor_pos: 0,
        }
    }

    pub fn height(&self) -> f32 { 36.0 }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w
            && py >= self.y && py < self.y + self.height()
    }

    pub fn draw(&self, fb: &mut Framebuffer, theme: &Theme) {
        let h = self.height();
        let radius = h / 2.0; // rounded-3xl (18px)

        // Background
        fill_rounded_rect(fb, self.x, self.y, self.w, h, radius, theme.input);

        // Border/focus ring
        if self.focused {
            fill_rounded_rect(fb, self.x - 1.0, self.y - 1.0, self.w + 2.0, h + 2.0, radius + 1.0, Color::TRANSPARENT);
            // Simplified: draw focus indicator as a colored bottom border
            crate::kernel::gpu::draw::hline(fb, self.x + radius, self.y + h - 1.0, self.w - radius * 2.0, theme.ring);
        }

        // Text or placeholder
        let text_x = self.x + 12.0;
        let text_y = self.y + (h - font::GLYPH_H as f32) / 2.0;

        if self.value_len > 0 {
            let text = core::str::from_utf8(&self.value[..self.value_len]).unwrap_or("");
            font::draw_string(fb, text, text_x as u32, text_y as u32, theme.foreground, Color::TRANSPARENT);
        } else {
            font::draw_string(fb, self.placeholder, text_x as u32, text_y as u32, theme.muted_foreground, Color::TRANSPARENT);
        }

        // Cursor
        if self.focused {
            let cursor_x = text_x + self.cursor_pos as f32 * font::GLYPH_W as f32;
            crate::kernel::gpu::draw::vline(fb, cursor_x, self.y + 6.0, h - 12.0, theme.foreground);
        }
    }

    pub fn insert_char(&mut self, ch: u8) {
        if self.value_len < self.value.len() {
            // Shift right
            for i in (self.cursor_pos..self.value_len).rev() {
                self.value[i + 1] = self.value[i];
            }
            self.value[self.cursor_pos] = ch;
            self.value_len += 1;
            self.cursor_pos += 1;
        }
    }

    pub fn backspace(&mut self) {
        if self.cursor_pos > 0 && self.value_len > 0 {
            for i in self.cursor_pos..self.value_len {
                self.value[i - 1] = self.value[i];
            }
            self.value_len -= 1;
            self.cursor_pos -= 1;
        }
    }

    pub fn clear(&mut self) {
        self.value_len = 0;
        self.cursor_pos = 0;
    }
}
```

- [ ] **Step 4: Create widgets/badge.rs**

```rust
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::framebuffer::Framebuffer;
use crate::kernel::gpu::draw::fill_rounded_rect;
use crate::kernel::gpu::font;
use crate::kernel::gpu::theme::Theme;

#[derive(Clone, Copy, PartialEq)]
pub enum BadgeVariant {
    Default,     // bg: primary, fg: primary_foreground
    Secondary,   // bg: secondary, fg: secondary_foreground
    Destructive, // bg: destructive, fg: white
    Outline,     // border: border, bg: transparent
}

pub struct Badge {
    pub text: &'static str,
    pub variant: BadgeVariant,
}

impl Badge {
    pub fn new(text: &'static str, variant: BadgeVariant) -> Self {
        Badge { text, variant }
    }

    pub fn width(&self) -> f32 {
        self.text.len() as f32 * font::GLYPH_W as f32 + 8.0
    }

    pub fn height(&self) -> f32 { 20.0 }

    pub fn draw(&self, fb: &mut Framebuffer, x: f32, y: f32, theme: &Theme) {
        let w = self.width();
        let h = self.height();
        let radius = h / 2.0;

        let (bg, fg) = match self.variant {
            BadgeVariant::Default => (theme.primary, theme.primary_foreground),
            BadgeVariant::Secondary => (theme.secondary, theme.secondary_foreground),
            BadgeVariant::Destructive => (theme.destructive, Color::WHITE),
            BadgeVariant::Outline => (Color::TRANSPARENT, theme.foreground),
        };

        fill_rounded_rect(fb, x, y, w, h, radius, bg);

        let text_x = x + 4.0;
        let text_y = y + (h - font::GLYPH_H as f32) / 2.0;
        font::draw_string(fb, self.text, text_x as u32, text_y as u32, fg, Color::TRANSPARENT);
    }
}
```

- [ ] **Step 5: Add `pub mod widgets;` to gpu/mod.rs**

- [ ] **Step 6: Build and verify**

---

### Task 4: Create Dropdown, Tooltip, Scrollbar widgets

**Covers:** [S5]

**Files:**
- Create: `src/kernel/gpu/widgets/dropdown.rs`
- Create: `src/kernel/gpu/widgets/tooltip.rs`
- Create: `src/kernel/gpu/widgets/scrollbar.rs`
- Modify: `src/kernel/gpu/widgets/mod.rs`

**Interfaces:**
- Consumes: same as Task 3
- Produces: `Dropdown::draw()`, `Tooltip::draw()`, `Scrollbar::draw()`

- [ ] **Step 1: Create widgets/dropdown.rs**

```rust
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::framebuffer::Framebuffer;
use crate::kernel::gpu::draw::fill_rounded_rect;
use crate::kernel::gpu::font;
use crate::kernel::gpu::theme::Theme;

pub struct DropdownItem {
    pub label: &'static str,
    pub selected: bool,
}

pub struct Dropdown {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub items: [DropdownItem; 16],
    pub item_count: usize,
    pub open: bool,
    pub selected: usize,
    pub hover_idx: Option<usize>,
}

impl Dropdown {
    pub fn new(x: f32, y: f32, w: f32) -> Self {
        Dropdown {
            x, y, w,
            items: [DropdownItem { label: "", selected: false }; 16],
            item_count: 0,
            open: false,
            selected: 0,
            hover_idx: None,
        }
    }

    pub fn add_item(&mut self, label: &'static str) {
        if self.item_count < 16 {
            self.items[self.item_count] = DropdownItem { label, selected: false };
            self.item_count += 1;
        }
    }

    pub fn item_height(&self) -> f32 { 32.0 }

    pub fn total_height(&self) -> f32 {
        self.item_count as f32 * self.item_height() + 8.0
    }

    pub fn draw(&self, fb: &mut Framebuffer, theme: &Theme) {
        if !self.open { return; }

        let total_h = self.total_height();
        let radius = theme.radius * 1.8; // rounded-3xl

        // Shadow (simplified: dark border)
        fill_rounded_rect(fb, self.x - 1.0, self.y - 1.0, self.w + 2.0, total_h + 2.0, radius, Color::new(0, 0, 0, 60));

        // Background
        fill_rounded_rect(fb, self.x, self.y, self.w, total_h, radius, theme.popover);

        // Items
        for i in 0..self.item_count {
            let item_y = self.y + 4.0 + i as f32 * self.item_height();
            let is_hovered = self.hover_idx == Some(i);
            let is_selected = i == self.selected;

            if is_hovered {
                fill_rounded_rect(fb, self.x + 4.0, item_y, self.w - 8.0, self.item_height() - 2.0, 8.0, theme.accent);
            }

            let fg = if is_selected { theme.sidebar_primary } else { theme.foreground };
            font::draw_string(fb, self.items[i].label, (self.x + 12.0) as u32, (item_y + 8.0) as u32, fg, Color::TRANSPARENT);
        }
    }

    pub fn hit_test(&self, px: f32, py: f32) -> Option<usize> {
        if !self.open { return None; }
        for i in 0..self.item_count {
            let item_y = self.y + 4.0 + i as f32 * self.item_height();
            if px >= self.x && px < self.x + self.w && py >= item_y && py < item_y + self.item_height() {
                return Some(i);
            }
        }
        None
    }
}
```

- [ ] **Step 2: Create widgets/tooltip.rs**

```rust
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::framebuffer::Framebuffer;
use crate::kernel::gpu::draw::fill_rounded_rect;
use crate::kernel::gpu::font;
use crate::kernel::gpu::theme::Theme;

pub struct Tooltip {
    pub text: &'static str,
    pub visible: bool,
    pub x: f32,
    pub y: f32,
}

impl Tooltip {
    pub fn new(text: &'static str) -> Self {
        Tooltip { text, visible: false, x: 0.0, y: 0.0 }
    }

    pub fn show_at(&mut self, x: f32, y: f32) {
        self.x = x;
        self.y = y - 28.0; // above the element
        self.visible = true;
    }

    pub fn hide(&mut self) { self.visible = false; }

    pub fn draw(&self, fb: &mut Framebuffer, theme: &Theme) {
        if !self.visible { return; }

        let w = self.text.len() as f32 * font::GLYPH_W as f32 + 12.0;
        let h = 24.0;
        let radius = theme.radius; // 10px

        fill_rounded_rect(fb, self.x, self.y, w, h, radius, theme.foreground);

        let text_x = self.x + 6.0;
        let text_y = self.y + (h - font::GLYPH_H as f32) / 2.0;
        font::draw_string(fb, self.text, text_x as u32, text_y as u32, theme.background, Color::TRANSPARENT);
    }
}
```

- [ ] **Step 3: Create widgets/scrollbar.rs**

```rust
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::framebuffer::Framebuffer;
use crate::kernel::gpu::draw::fill_rounded_rect;
use crate::kernel::gpu::theme::Theme;

pub struct Scrollbar {
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub content_height: f32,
    pub viewport_height: f32,
    pub scroll_offset: f32,
    pub thumb_hover: bool,
}

impl Scrollbar {
    pub fn new(x: f32, y: f32, h: f32) -> Self {
        Scrollbar { x, y, h, content_height: h, viewport_height: h, scroll_offset: 0.0, thumb_hover: false }
    }

    pub fn thumb_height(&self) -> f32 {
        if self.content_height <= self.viewport_height { return 0.0; }
        let ratio = self.viewport_height / self.content_height;
        (self.h * ratio).max(20.0)
    }

    pub fn thumb_y(&self) -> f32 {
        if self.content_height <= self.viewport_height { return self.y; }
        let max_scroll = self.content_height - self.viewport_height;
        let scroll_ratio = self.scroll_offset / max_scroll;
        let track = self.h - self.thumb_height();
        self.y + scroll_ratio * track
    }

    pub fn draw(&self, fb: &mut Framebuffer, theme: &Theme) {
        if self.content_height <= self.viewport_height { return; }

        let thumb_h = self.thumb_height();
        let ty = self.thumb_y();
        let radius = 3.0;
        let thumb_color = if self.thumb_hover { theme.muted_foreground } else { theme.border };

        fill_rounded_rect(fb, self.x, ty, 6.0, thumb_h, radius, thumb_color);
    }
}
```

- [ ] **Step 4: Update widgets/mod.rs with new modules**

- [ ] **Step 5: Build and verify**

---

## Phase 3: Layout System

### Task 5: Create layout module for header/statusbar/sidebar/workspace

**Covers:** [S3, S6, S7, S8]

**Files:**
- Create: `src/kernel/gpu/ui_layout.rs`

**Interfaces:**
- Consumes: `Framebuffer`, `Theme`, `Color`, `draw`, `font`
- Produces: `Layout::new()`, `Layout::draw_header()`, `Layout::draw_statusbar()`, `Layout::draw_sidebar()`, `Layout::workspace_area()`

- [ ] **Step 1: Create ui_layout.rs**

```rust
//! UI Layout — terax-ai inspired screen layout
//!
//! Defines the fixed chrome (header, statusbar, sidebar) and the
//! flexible workspace area.

use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::framebuffer::Framebuffer;
use crate::kernel::gpu::draw::{fill_rounded_rect, hline, vline};
use crate::kernel::gpu::font;
use crate::kernel::gpu::theme::Theme;

pub const HEADER_HEIGHT: f32 = 40.0;
pub const STATUSBAR_HEIGHT: f32 = 32.0;
pub const SIDEBAR_RAIL_WIDTH: f32 = 48.0;
pub const INPUT_BAR_HEIGHT: f32 = 56.0;

/// Screen regions computed from framebuffer dimensions
pub struct Layout {
    pub screen_w: f32,
    pub screen_h: f32,
    pub sidebar_open: bool,
    pub sidebar_width: f32,
    pub input_bar_open: bool,
}

impl Layout {
    pub fn new(screen_w: u32, screen_h: u32) -> Self {
        Layout {
            screen_w: screen_w as f32,
            screen_h: screen_h as f32,
            sidebar_open: true,
            sidebar_width: 240.0,
            input_bar_open: true,
        }
    }

    /// Header area (top 40px, full width)
    pub fn header_rect(&self) -> (f32, f32, f32, f32) {
        (0.0, 0.0, self.screen_w, HEADER_HEIGHT)
    }

    /// Status bar area (bottom 32px, full width)
    pub fn statusbar_rect(&self) -> (f32, f32, f32, f32) {
        (0.0, self.screen_h - STATUSBAR_HEIGHT, self.screen_w, STATUSBAR_HEIGHT)
    }

    /// Sidebar rail (left 48px, between header and statusbar)
    pub fn sidebar_rail_rect(&self) -> (f32, f32, f32, f32) {
        (0.0, HEADER_HEIGHT, SIDEBAR_RAIL_WIDTH, self.screen_h - HEADER_HEIGHT - STATUSBAR_HEIGHT)
    }

    /// Sidebar content (right of rail, when open)
    pub fn sidebar_content_rect(&self) -> (f32, f32, f32, f32) {
        if !self.sidebar_open { return (0.0, 0.0, 0.0, 0.0); }
        let x = SIDEBAR_RAIL_WIDTH;
        let h = self.screen_h - HEADER_HEIGHT - STATUSBAR_HEIGHT;
        (x, HEADER_HEIGHT, self.sidebar_width - SIDEBAR_RAIL_WIDTH, h)
    }

    /// Workspace area (remaining space)
    pub fn workspace_rect(&self) -> (f32, f32, f32, f32) {
        let x = if self.sidebar_open { SIDEBAR_RAIL_WIDTH + self.sidebar_width - SIDEBAR_RAIL_WIDTH } else { 0.0 };
        let y = HEADER_HEIGHT;
        let w = self.screen_w - x;
        let h = self.screen_h - HEADER_HEIGHT - STATUSBAR_HEIGHT;
        (x, y, w, h)
    }

    /// Input bar area (bottom of workspace, above statusbar)
    pub fn input_bar_rect(&self) -> (f32, f32, f32, f32) {
        if !self.input_bar_open { return (0.0, 0.0, 0.0, 0.0); }
        let ws = self.workspace_rect();
        let h = INPUT_BAR_HEIGHT;
        (ws.0, ws.1 + ws.3 - h, ws.2, h)
    }

    /// Terminal/content area (workspace minus input bar)
    pub fn content_rect(&self) -> (f32, f32, f32, f32) {
        let ws = self.workspace_rect();
        let ib = self.input_bar_rect();
        if ib.3 > 0.0 {
            (ws.0, ws.1, ws.2, ws.3 - ib.3)
        } else {
            ws
        }
    }
}

/// Draw the header bar
pub fn draw_header(fb: &mut Framebuffer, theme: &Theme, title: &str, tab_names: &[&str], active_tab: usize) {
    let (x, y, w, h) = (0.0f32, 0.0f32, fb.width as f32, HEADER_HEIGHT);

    // Background
    fill_rounded_rect(fb, x, y, w, h, 0.0, theme.card);

    // Bottom border
    hline(fb, x, y + h - 1.0, w, theme.border);

    // Sidebar toggle (≡)
    let toggle_x = 8.0;
    let toggle_y = y + (h - 16.0) / 2.0;
    font::draw_string(fb, "=", toggle_x as u32, toggle_y as u32, theme.muted_foreground, Color::TRANSPARENT);

    // Separator
    vline(fb, 32.0, y + 8.0, h - 16.0, theme.border);

    // Tab bar
    let mut tab_x = 40.0;
    let tab_h = 28.0;
    let tab_y = y + (h - tab_h) / 2.0;

    for (i, name) in tab_names.iter().enumerate() {
        let tab_w = name.len() as f32 * font::GLYPH_W as f32 + 16.0;

        if i == active_tab {
            // Active pill
            fill_rounded_rect(fb, tab_x, tab_y, tab_w, tab_h, tab_h / 2.0, theme.muted);
        }

        let text_y = tab_y + (tab_h - font::GLYPH_H as f32) / 2.0;
        let fg = if i == active_tab { theme.foreground } else { theme.muted_foreground };
        font::draw_string(fb, name, (tab_x + 8.0) as u32, text_y as u32, fg, Color::TRANSPARENT);

        tab_x += tab_w + 4.0;
    }

    // New tab button (+)
    font::draw_string(fb, "+", tab_x as u32, (tab_y + 6.0) as u32, theme.muted_foreground, Color::TRANSPARENT);

    // Right side: settings gear placeholder
    let gear_x = w - 40.0;
    font::draw_string(fb, "*", gear_x as u32, (y + 12.0) as u32, theme.muted_foreground, Color::TRANSPARENT);
}

/// Draw the status bar
pub fn draw_statusbar(fb: &mut Framebuffer, theme: &Theme, cwd: &str, version: &str) {
    let (x, y, w, h) = (0.0f32, fb.height as f32 - STATUSBAR_HEIGHT, fb.width as f32, STATUSBAR_HEIGHT);

    // Background
    fill_rounded_rect(fb, x, y, w, h, 0.0, theme.card);

    // Top border
    hline(fb, x, y, w, theme.border);

    // Left: OS icon + cwd
    font::draw_string(fb, "ANKH", (x + 8.0) as u32, (y + 8.0) as u32, theme.sidebar_primary, Color::TRANSPARENT);
    font::draw_string(fb, cwd, (x + 56.0) as u32, (y + 8.0) as u32, theme.muted_foreground, Color::TRANSPARENT);

    // Right: version
    let vx = w - version.len() as f32 * font::GLYPH_W as f32 - 8.0;
    font::draw_string(fb, version, vx as u32, (y + 8.0) as u32, theme.muted_foreground, Color::TRANSPARENT);
}

/// Draw the sidebar rail
pub fn draw_sidebar_rail(fb: &mut Framebuffer, theme: &Theme, active_panel: usize) {
    let (x, y, w, h) = (0.0f32, HEADER_HEIGHT, SIDEBAR_RAIL_WIDTH, fb.height as f32 - HEADER_HEIGHT - STATUSBAR_HEIGHT);

    // Background
    fill_rounded_rect(fb, x, y, w, h, 0.0, theme.sidebar);

    // Right border
    vline(fb, x + w - 1.0, y, h, theme.sidebar_border);

    // Rail buttons
    let buttons = ["[F]", "[G]", "[A]"]; // Files, Git, Agents
    let btn_h = 36.0;
    let mut btn_y = y + 8.0;

    for (i, icon) in buttons.iter().enumerate() {
        let is_active = i == active_panel;
        if is_active {
            fill_rounded_rect(fb, x + 4.0, btn_y, w - 8.0, btn_h, 6.0, theme.sidebar_accent);
        }
        let fg = if is_active { theme.sidebar_foreground } else { theme.sidebar_accent_foreground };
        font::draw_string(fb, icon, (x + 14.0) as u32, (btn_y + 10.0) as u32, fg, Color::TRANSPARENT);
        btn_y += btn_h + 4.0;
    }
}
```

- [ ] **Step 2: Add `pub mod ui_layout;` to gpu/mod.rs**

- [ ] **Step 3: Build and verify**

---

### Task 6: Create AI Chat floating window

**Covers:** [S9]

**Files:**
- Create: `src/kernel/gpu/widgets/chat_window.rs`
- Modify: `src/kernel/gpu/widgets/mod.rs`

**Interfaces:**
- Consumes: `Framebuffer`, `Theme`, `Color`, `font`, `draw`, `Button`, `Input`
- Produces: `ChatWindow::draw()`, `ChatWindow::handle_key()`

- [ ] **Step 1: Create widgets/chat_window.rs**

```rust
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::framebuffer::Framebuffer;
use crate::kernel::gpu::draw::fill_rounded_rect;
use crate::kernel::gpu::font;
use crate::kernel::gpu::theme::Theme;
use crate::kernel::gpu::widgets::input::Input;

const MAX_MESSAGES: usize = 32;
const MAX_MSG_LEN: usize = 128;

pub enum MessageRole {
    User,
    Assistant,
}

pub struct ChatMessage {
    pub role: MessageRole,
    pub text: [u8; MAX_MSG_LEN],
    pub text_len: usize,
}

pub struct ChatWindow {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub visible: bool,
    pub messages: [ChatMessage; MAX_MESSAGES],
    pub message_count: usize,
    pub input: Input,
    pub drag_offset: (f32, f32),
    pub dragging: bool,
}

impl ChatWindow {
    pub fn new(screen_w: f32, screen_h: f32) -> Self {
        let w = 380.0;
        let h = 480.0;
        let x = screen_w - w - 16.0;
        let y = screen_h - h - 48.0;

        ChatWindow {
            x, y, w, h,
            visible: false,
            messages: [ChatMessage {
                role: MessageRole::Assistant,
                text: [0u8; MAX_MSG_LEN],
                text_len: 0,
            }; MAX_MESSAGES],
            message_count: 0,
            input: Input::new(x + 8.0, y + h - 44.0, w - 16.0, "Ask anything..."),
            drag_offset: (0.0, 0.0),
            dragging: false,
        }
    }

    pub fn toggle(&mut self) { self.visible = !self.visible; }

    pub fn add_message(&mut self, role: MessageRole, text: &str) {
        if self.message_count >= MAX_MESSAGES { return; }
        let msg = &mut self.messages[self.message_count];
        msg.role = role;
        let bytes = text.as_bytes();
        let len = bytes.len().min(MAX_MSG_LEN);
        msg.text[..len].copy_from_slice(&bytes[..len]);
        msg.text_len = len;
        self.message_count += 1;
    }

    pub fn draw(&self, fb: &mut Framebuffer, theme: &Theme) {
        if !self.visible { return; }

        let radius = theme.radius * 1.8; // rounded-2xl = 18px

        // Shadow (simplified: dark border)
        fill_rounded_rect(fb, self.x - 2.0, self.y - 2.0, self.w + 4.0, self.h + 4.0, radius + 2.0, Color::new(0, 0, 0, 80));

        // Window background
        fill_rounded_rect(fb, self.x, self.y, self.w, self.h, radius, theme.card);

        // Top gradient overlay (first 32px)
        for row in 0..32u32 {
            let alpha = ((32 - row) as f32 / 32.0 * 8.0) as u8;
            let y = self.y as u32 + row;
            if alpha > 0 {
                crate::kernel::gpu::draw::hline(fb, self.x + radius, y as f32, self.w - radius * 2.0, Color::new(255, 255, 255, alpha));
            }
        }

        // Header
        font::draw_string(fb, "AI Chat", (self.x + 12.0) as u32, (self.y + 10.0) as u32, theme.foreground, Color::TRANSPARENT);

        // Close button
        font::draw_string(fb, "x", (self.x + self.w - 20.0) as u32, (self.y + 10.0) as u32, theme.muted_foreground, Color::TRANSPARENT);

        // Separator
        crate::kernel::gpu::draw::hline(fb, self.x + 8.0, self.y + 32.0, self.w - 16.0, theme.border);

        // Messages
        let mut msg_y = self.y + 40.0;
        let max_msg_y = self.y + self.h - 52.0;

        for i in 0..self.message_count {
            if msg_y > max_msg_y { break; }
            let msg = &self.messages[i];
            let text = core::str::from_utf8(&msg.text[..msg.text_len]).unwrap_or("");

            match msg.role {
                MessageRole::User => {
                    // User bubble: right-aligned, bg: muted
                    let bubble_w = text.len() as f32 * font::GLYPH_W as f32 + 12.0;
                    let bubble_x = self.x + self.w - bubble_w - 12.0;
                    fill_rounded_rect(fb, bubble_x, msg_y, bubble_w, 22.0, 8.0, theme.muted);
                    font::draw_string(fb, text, (bubble_x + 6.0) as u32, (msg_y + 4.0) as u32, theme.foreground, Color::TRANSPARENT);
                }
                MessageRole::Assistant => {
                    // Assistant: left-aligned, full width
                    font::draw_string(fb, text, (self.x + 12.0) as u32, (msg_y + 4.0) as u32, theme.foreground, Color::TRANSPARENT);
                }
            }
            msg_y += 28.0;
        }

        // Input bar
        self.input.draw(fb, theme);
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }

    pub fn header_contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + 32.0
    }

    pub fn close_button_contains(&self, px: f32, py: f32) -> bool {
        px >= self.x + self.w - 24.0 && px < self.x + self.w - 8.0
            && py >= self.y + 4.0 && py < self.y + 28.0
    }
}
```

- [ ] **Step 2: Add to widgets/mod.rs**

- [ ] **Step 3: Build and verify**

---

## Phase 4: Command Palette

### Task 7: Create command palette widget

**Covers:** [S10]

**Files:**
- Create: `src/kernel/gpu/widgets/command_palette.rs`
- Modify: `src/kernel/gpu/widgets/mod.rs`

**Interfaces:**
- Consumes: `Framebuffer`, `Theme`, `Color`, `font`, `draw`, `Input`
- Produces: `CommandPalette::draw()`, `CommandPalette::handle_key()`

- [ ] **Step 1: Create widgets/command_palette.rs**

```rust
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::framebuffer::Framebuffer;
use crate::kernel::gpu::draw::fill_rounded_rect;
use crate::kernel::gpu::font;
use crate::kernel::gpu::theme::Theme;
use crate::kernel::gpu::widgets::input::Input;

const MAX_ENTRIES: usize = 32;

pub struct PaletteEntry {
    pub name: [u8; 24],
    pub name_len: usize,
    pub desc: [u8; 48],
    pub desc_len: usize,
}

pub struct CommandPalette {
    pub visible: bool,
    pub input: Input,
    pub entries: [PaletteEntry; MAX_ENTRIES],
    pub entry_count: usize,
    pub filtered: [usize; MAX_ENTRIES],
    pub filtered_count: usize,
    pub selected: usize,
    pub scroll: usize,
}

impl CommandPalette {
    pub fn new(screen_w: f32, screen_h: f32) -> Self {
        let w = 448.0;
        let h = 320.0;
        let x = (screen_w - w) / 2.0;
        let y = (screen_h - h) / 3.0;

        CommandPalette {
            visible: false,
            input: Input::new(x + 12.0, y + 12.0, w - 24.0, "Type a command..."),
            entries: [PaletteEntry { name: [0; 24], name_len: 0, desc: [0; 48], desc_len: 0 }; MAX_ENTRIES],
            entry_count: 0,
            filtered: [0; MAX_ENTRIES],
            filtered_count: 0,
            selected: 0,
            scroll: 0,
        }
    }

    pub fn toggle(&mut self) {
        self.visible = !self.visible;
        if self.visible {
            self.input.clear();
            self.selected = 0;
            self.scroll = 0;
            self.update_filter();
        }
    }

    pub fn add_entry(&mut self, name: &[u8], desc: &[u8]) {
        if self.entry_count >= MAX_ENTRIES { return; }
        let e = &mut self.entries[self.entry_count];
        let nlen = name.len().min(23);
        let dlen = desc.len().min(47);
        e.name[..nlen].copy_from_slice(&name[..nlen]);
        e.name_len = nlen;
        e.desc[..dlen].copy_from_slice(&desc[..dlen]);
        e.desc_len = dlen;
        self.entry_count += 1;
    }

    fn update_filter(&mut self) {
        self.filtered_count = 0;
        let filter = core::str::from_utf8(&self.input.value[..self.input.value_len]).unwrap_or("");

        for i in 0..self.entry_count {
            let name = core::str::from_utf8(&self.entries[i].name[..self.entries[i].name_len]).unwrap_or("");
            if filter.is_empty() || name.contains(filter) {
                if self.filtered_count < MAX_ENTRIES {
                    self.filtered[self.filtered_count] = i;
                    self.filtered_count += 1;
                }
            }
        }
        self.selected = 0;
        self.scroll = 0;
    }

    pub fn handle_key(&mut self, key: u8) -> Option<usize> {
        match key {
            0x1B => { self.visible = false; None } // ESC
            0x0D => { // Enter
                self.visible = false;
                if self.selected < self.filtered_count {
                    Some(self.filtered[self.selected])
                } else {
                    None
                }
            }
            0x48 => { // Up
                if self.selected > 0 { self.selected -= 1; }
                None
            }
            0x50 => { // Down
                if self.selected + 1 < self.filtered_count { self.selected += 1; }
                None
            }
            0x08 => { // Backspace
                self.input.backspace();
                self.update_filter();
                None
            }
            0x20..=0x7E => { // Printable
                self.input.insert_char(key);
                self.update_filter();
                None
            }
            _ => None,
        }
    }

    pub fn draw(&self, fb: &mut Framebuffer, theme: &Theme) {
        if !self.visible { return; }

        let ws_x = 0.0f32;
        let ws_y = HEADER_HEIGHT;
        let ws_w = fb.width as f32;
        let ws_h = fb.height as f32 - HEADER_HEIGHT - STATUSBAR_HEIGHT;

        let w = 448.0;
        let h = 320.0;
        let x = (ws_w - w) / 2.0;
        let y = ws_y + (ws_h - h) / 3.0;

        // Backdrop
        fill_rounded_rect(fb, ws_x, ws_y, ws_w, ws_h, 0.0, Color::new(0, 0, 0, 76));

        // Dialog
        let radius = theme.radius * 1.8;
        fill_rounded_rect(fb, x, y, w, h, radius, theme.popover);

        // Border ring
        crate::kernel::gpu::draw::stroke_rect(fb, x, y, w, h, theme.border);

        // Input
        self.input.draw(fb, theme);

        // Separator
        crate::kernel::gpu::draw::hline(fb, x + 12.0, y + 52.0, w - 24.0, theme.border);

        // Results
        let item_h = 32.0;
        let mut item_y = y + 58.0;
        let max_y = y + h - 8.0;

        for i in 0..self.filtered_count {
            if item_y + item_h > max_y { break; }
            let idx = self.filtered[i];
            let e = &self.entries[idx];

            if i == self.selected {
                fill_rounded_rect(fb, x + 8.0, item_y, w - 16.0, item_h, 8.0, theme.accent);
            }

            let name = core::str::from_utf8(&e.name[..e.name_len]).unwrap_or("");
            let desc = core::str::from_utf8(&e.desc[..e.desc_len]).unwrap_or("");

            let fg = if i == self.selected { theme.foreground } else { theme.muted_foreground };
            font::draw_string(fb, name, (x + 16.0) as u32, (item_y + 8.0) as u32, fg, Color::TRANSPARENT);
            font::draw_string(fb, desc, (x + 200.0) as u32, (item_y + 8.0) as u32, theme.muted_foreground, Color::TRANSPARENT);

            item_y += item_h;
        }
    }
}

use super::super::layout::{HEADER_HEIGHT, STATUSBAR_HEIGHT};
```

- [ ] **Step 2: Add to widgets/mod.rs**

- [ ] **Step 3: Build and verify**

---

## Phase 5: Shell App Rewrite

### Task 8: Rewrite shell_app.rs with new layout model

**Covers:** [S3, S6, S7, S8, S9, S10, S11]

**Files:**
- Modify: `src/kernel/gpu/shell_app.rs` (major rewrite)
- Modify: `src/kernel/gpu/mod.rs`

**Interfaces:**
- Consumes: all widgets, ui_layout, theme, animation, font, framebuffer, double_buffer
- Produces: rewritten `Model` struct, `update()`, `view()` functions

- [ ] **Step 1: Rewrite Model struct**

```rust
pub struct Model {
    // Layout
    pub layout: Layout,
    pub theme_idx: usize,
    pub frame: Buffer,
    pub needs_redraw: bool,

    // Tabs
    pub tab_names: [[u8; 24]; 8],
    pub tab_name_lens: [usize; 8],
    pub tab_count: usize,
    pub active_tab: usize,

    // Sidebar
    pub sidebar_open: bool,
    pub sidebar_panel: usize, // 0=files, 1=git, 2=agents

    // Terminal (active tab content)
    pub terminal: TerminalWidget,

    // Command palette
    pub palette: CommandPalette,

    // AI Chat
    pub chat: ChatWindow,

    // Input
    pub input_bar: Input,
    pub input_mode: InputMode, // Shell or AI

    // Animation
    pub anim: AnimationSystem,

    // Shell state
    pub cmd_buf: [u8; 256],
    pub cmd_len: usize,
    pub running: bool,
    pub cwd: [u8; 64],
    pub scroll_offset: usize,
}
```

- [ ] **Step 2: Rewrite update() to handle new messages**

New message types:

```rust
pub enum Msg {
    Key(u8),
    Tick,
    TabSelect(usize),
    TabClose(usize),
    TabNew,
    SidebarToggle,
    SidebarPanel(usize),
    PaletteToggle,
    PaletteNavUp,
    PaletteNavDown,
    PaletteSelect,
    ChatToggle,
    ChatSend,
    ThemeNext,
    InputModeToggle,
    Nop,
}
```

- [ ] **Step 3: Rewrite view() to use new layout**

The view function draws in this order (back to front):
1. Background (theme.background)
2. Sidebar rail
3. Sidebar content (if open)
4. Workspace content (terminal/editor/active tab)
5. Input bar (at bottom of workspace)
6. Header bar
7. Status bar
8. Command palette (overlay, if visible)
9. AI Chat window (floating, if visible)
10. Tooltips (topmost)

- [ ] **Step 4: Wire up animation transitions**

On tab switch:
- Spring animate tab pill position
- Fade old content out, new content in (160ms)

On sidebar toggle:
- Spring animate sidebar width (0→240px)
- Content area smoothly resizes

On palette open:
- Scale from 0.95→1.0 with fade (100ms)

On chat open:
- Slide from bottom with fade (200ms)

- [ ] **Step 5: Build and verify**

---

### Task 9: Integrate with main render loop

**Covers:** [S3]

**Files:**
- Modify: `src/main.rs` (update `run_program()` call)

**Interfaces:**
- Consumes: `Model` from Task 8
- Produces: updated render loop

- [ ] **Step 1: Update main.rs render loop**

The existing `run_program()` in main.rs needs to:
1. Create `Model` with screen dimensions from display
2. In the main loop: receive input → update model → render → present
3. Use timer ticks for animation dt

- [ ] **Step 2: Build and verify**

---

## Phase 6: Polish & Animation Integration

### Task 10: Add spring animations to tab pill and sidebar

**Covers:** [S11]

**Files:**
- Modify: `src/kernel/gpu/shell_app.rs`

**Interfaces:**
- Consumes: `AnimationSystem`, `SpringState` from animation.rs
- Produces: animated tab pill, animated sidebar width

- [ ] **Step 1: Add spring state to Model**

```rust
pub tab_pill_x: SpringState,     // animated x position of active tab pill
pub tab_pill_w: SpringState,     // animated width of active tab pill
pub sidebar_w: SpringState,      // animated sidebar width
pub chat_y: SpringState,         // animated chat window y position
pub palette_scale: SpringState,  // animated palette scale (0.95→1.0)
```

- [ ] **Step 2: Initialize springs in Model::new()**

```rust
tab_pill_x: SpringState::new(0.0, 300.0, 30.0, 1.0),
tab_pill_w: SpringState::new(80.0, 300.0, 30.0, 1.0),
sidebar_w: SpringState::new(240.0, 250.0, 25.0, 1.0),
chat_y: SpringState::new(screen_h, 300.0, 30.0, 1.0),
palette_scale: SpringState::new(0.95, 400.0, 30.0, 1.0),
```

- [ ] **Step 3: Set targets on state changes**

When switching tabs:
```rust
self.tab_pill_x.set_target(target_x);
self.tab_pill_w.set_target(target_w);
```

When toggling sidebar:
```rust
self.sidebar_w.set_target(if open { 240.0 } else { 0.0 });
```

- [ ] **Step 4: Tick springs in update, read values in view**

In update:
```rust
let dt = 0.01; // 10ms tick
self.tab_pill_x.tick(dt);
self.tab_pill_w.tick(dt);
self.sidebar_w.tick(dt);
// etc.
```

In view, use `self.tab_pill_x.value` instead of static position.

- [ ] **Step 5: Build and verify**

---

### Task 11: Add hover state tracking

**Covers:** [S5]

**Files:**
- Modify: `src/kernel/gpu/shell_app.rs`
- Modify: `src/kernel/gpu/keyboard.rs` (add mouse support if PS/2 mouse available)

**Interfaces:**
- Consumes: mouse events (if available) or keyboard-based hover
- Produces: hover states on buttons, tabs, dropdown items

- [ ] **Step 1: Add mouse position tracking to Model**

```rust
pub mouse_x: f32,
pub mouse_y: f32,
pub mouse_pressed: bool,
```

- [ ] **Step 2: Add hover detection in view**

Before drawing each interactive element, check if mouse position is within bounds and set hovered state.

- [ ] **Step 3: Build and verify**

---

### Task 12: Add tab close buttons and new tab

**Covers:** [S6]

**Files:**
- Modify: `src/kernel/gpu/shell_app.rs`

- [ ] **Step 1: Implement TabClose message handler**

When tab is closed:
- Remove from tab_names array
- Shift remaining tabs left
- If active_tab >= tab_count, set active_tab = tab_count - 1
- Animate remaining tabs sliding left

- [ ] **Step 2: Implement TabNew message handler**

- [ ] **Step 3: Build and verify**

---

## Verification

After all tasks, run:
```bash
cargo build --release --target x86_64-unknown-none
```

Expected: Clean build, no errors.

Test in QEMU:
```bash
qemu-system-x86_64 -cdrom ankh.iso -m 256M -nographic -serial stdio
```

Verify:
1. Dark theme matches terax-ai colors
2. Header bar visible with tabs
3. Status bar visible with cwd
4. Sidebar rail with icons
5. Tab switching animates smoothly
6. Command palette opens with Ctrl+P
7. AI chat window toggles
8. All widgets render correctly
