//! Settings Panel — GPU-rendered modal for kernel UI configuration
//!
//! Sections: General, Appearance, AI, Keybindings, About
//! Live preview of changes. Persistent storage via RAMFS.

use crate::kernel::gpu::buffer::{Buffer, Cell};
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::layout::Rect;
use crate::kernel::gpu::theme::{self, Theme};

// ── Constants ────────────────────────────────────────────────

const MAX_LABEL: usize = 32;
const MAX_VALUE: usize = 32;

// ── Setting Value Types ──────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SettingKind {
    Toggle,
    Select,
    Range,
}

#[derive(Clone, Copy)]
pub struct SettingOption {
    pub label: [u8; MAX_LABEL],
    pub label_len: usize,
}

impl SettingOption {
    pub fn new(label: &str) -> Self {
        let bytes = label.as_bytes();
        let len = if bytes.len() < MAX_LABEL { bytes.len() } else { MAX_LABEL - 1 };
        let mut buf = [0u8; MAX_LABEL];
        let mut i = 0;
        while i < len { buf[i] = bytes[i]; i += 1; }
        SettingOption { label: buf, label_len: len }
    }

    pub fn label_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.label[..self.label_len]) }
    }
}

// ── Setting Entry ────────────────────────────────────────────

#[derive(Clone, Copy)]
pub struct SettingEntry {
    pub label: [u8; MAX_LABEL],
    pub label_len: usize,
    pub kind: SettingKind,
    pub value: u32,
    pub default: u32,
    pub min_val: u32,
    pub max_val: u32,
    pub options: [SettingOption; 8],
    pub option_count: usize,
}

fn copy_label(label: &str) -> ([u8; MAX_LABEL], usize) {
    let bytes = label.as_bytes();
    let len = if bytes.len() < MAX_LABEL { bytes.len() } else { MAX_LABEL - 1 };
    let mut buf = [0u8; MAX_LABEL];
    let mut i = 0;
    while i < len { buf[i] = bytes[i]; i += 1; }
    (buf, len)
}

impl SettingEntry {
    pub fn toggle(label: &str, default: bool) -> Self {
        let (buf, len) = copy_label(label);
        SettingEntry {
            label: buf, label_len: len,
            kind: SettingKind::Toggle,
            value: if default { 1 } else { 0 },
            default: if default { 1 } else { 0 },
            min_val: 0, max_val: 1,
            options: [SettingOption::new(""); 8], option_count: 0,
        }
    }

    pub fn select(label: &str, options: &[&str], default_idx: usize) -> Self {
        let (buf, len) = copy_label(label);
        let mut opts = [SettingOption::new(""); 8];
        let opt_count = if options.len() < 8 { options.len() } else { 8 };
        for j in 0..opt_count {
            opts[j] = SettingOption::new(options[j]);
        }
        SettingEntry {
            label: buf, label_len: len,
            kind: SettingKind::Select,
            value: default_idx as u32,
            default: default_idx as u32,
            min_val: 0,
            max_val: if opt_count > 0 { (opt_count - 1) as u32 } else { 0 },
            options: opts, option_count: opt_count,
        }
    }

    pub fn range(label: &str, min: u32, max: u32, default: u32) -> Self {
        let (buf, len) = copy_label(label);
        SettingEntry {
            label: buf, label_len: len,
            kind: SettingKind::Range,
            value: default, default,
            min_val: min, max_val: max,
            options: [SettingOption::new(""); 8], option_count: 0,
        }
    }

    pub fn label_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.label[..self.label_len]) }
    }

    pub fn value_str(&self, buf: &mut [u8; MAX_VALUE]) -> usize {
        match self.kind {
            SettingKind::Toggle => {
                if self.value != 0 {
                    buf[..2].copy_from_slice(b"On");
                    2
                } else {
                    buf[..3].copy_from_slice(b"Off");
                    3
                }
            }
            SettingKind::Select => {
                if (self.value as usize) < self.option_count {
                    let opt = &self.options[self.value as usize];
                    let len = if opt.label_len < MAX_VALUE { opt.label_len } else { MAX_VALUE - 1 };
                    buf[..len].copy_from_slice(&opt.label[..len]);
                    len
                } else {
                    buf[0] = b'?';
                    1
                }
            }
            SettingKind::Range => {
                u32_to_buf(self.value, buf)
            }
        }
    }
}

fn u32_to_buf(n: u32, buf: &mut [u8]) -> usize {
    if n == 0 { buf[0] = b'0'; return 1; }
    let mut tmp = [0u8; 10];
    let mut pos = 10;
    let mut v = n;
    while v > 0 { pos -= 1; tmp[pos] = b'0' + (v % 10) as u8; v /= 10; }
    let len = 10 - pos;
    buf[..len].copy_from_slice(&tmp[pos..]);
    len
}

// ── Section Info ─────────────────────────────────────────────

pub const SECTION_COUNT: usize = 5;

pub fn section_name(idx: usize) -> &'static str {
    match idx {
        0 => "General",
        1 => "Appearance",
        2 => "AI",
        3 => "Keybindings",
        4 => "About",
        _ => "?",
    }
}

// ── Settings Panel Widget ────────────────────────────────────

pub struct SettingsPanel {
    pub active: bool,
    pub current_section: usize,
    pub current_setting: usize,
    pub general: [SettingEntry; 4],
    pub general_count: usize,
    pub appearance: [SettingEntry; 4],
    pub appearance_count: usize,
    pub ai: [SettingEntry; 4],
    pub ai_count: usize,
    pub keybindings: [SettingEntry; 4],
    pub keybinding_count: usize,
}

impl SettingsPanel {
    pub fn new() -> Self {
        SettingsPanel {
            active: false,
            current_section: 0,
            current_setting: 0,

            general: [
                SettingEntry::toggle("Show Welcome Message", true),
                SettingEntry::toggle("Enable Notifications", true),
                SettingEntry::toggle("Auto-save Settings", false),
                SettingEntry::range("History Size", 16, 256, 64),
            ],
            general_count: 4,

            appearance: [
                SettingEntry::select("Theme", &["Mocha", "Dracula", "Nord", "Tokyo Night", "Rose Pine", "Gruvbox", "Solarized", "One Dark", "Monokai", "Cyberpunk"], 0),
                SettingEntry::toggle("Show Status Bar", true),
                SettingEntry::toggle("Show Header", true),
                SettingEntry::range("Font Scale", 1, 3, 1),
            ],
            appearance_count: 4,

            ai: [
                SettingEntry::toggle("AI Chat Enabled", true),
                SettingEntry::toggle("Auto-approve Safe Tools", false),
                SettingEntry::select("AI Personality", &["Helpful", "Concise", "Detailed", "Creative"], 0),
                SettingEntry::range("Max Context", 1, 32, 8),
            ],
            ai_count: 4,

            keybindings: [
                SettingEntry::toggle("Ctrl+A: AI Chat", true),
                SettingEntry::toggle("Ctrl+P: Palette", true),
                SettingEntry::toggle("Ctrl+E: Editor", true),
                SettingEntry::toggle("Ctrl+F: Explorer", true),
            ],
            keybinding_count: 4,
        }
    }

    pub fn open(&mut self) {
        self.active = true;
        self.current_section = 0;
        self.current_setting = 0;
    }

    pub fn close(&mut self) {
        self.active = false;
    }

    fn section_count(&self) -> usize {
        match self.current_section {
            0 => self.general_count,
            1 => self.appearance_count,
            2 => self.ai_count,
            3 => self.keybinding_count,
            _ => 0,
        }
    }

    pub fn handle_key(&mut self, ch: u8) -> SettingsAction {
        match ch {
            0x1B => {
                self.close();
                SettingsAction::Close
            }
            b'1'..=b'5' => {
                let idx = (ch - b'1') as usize;
                if idx < SECTION_COUNT {
                    self.current_section = idx;
                    self.current_setting = 0;
                    SettingsAction::Redraw
                } else {
                    SettingsAction::None
                }
            }
            0x41 => { // Up
                if self.current_setting > 0 {
                    self.current_setting -= 1;
                    SettingsAction::Redraw
                } else {
                    SettingsAction::None
                }
            }
            0x42 => { // Down
                let count = self.section_count();
                if count > 0 && self.current_setting < count - 1 {
                    self.current_setting += 1;
                    SettingsAction::Redraw
                } else {
                    SettingsAction::None
                }
            }
            0x43 => self.adjust(1),   // Right
            0x44 => self.adjust(-1),  // Left
            b'+' | b'=' => self.adjust(1),
            b'-' => self.adjust(-1),
            b' ' | b'\r' | b'\n' => self.toggle(),
            _ => SettingsAction::None,
        }
    }

    fn adjust(&mut self, delta: i32) -> SettingsAction {
        if self.current_section >= 4 { return SettingsAction::None; }
        let idx = self.current_setting;
        let count = self.section_count();
        if idx >= count { return SettingsAction::None; }

        // Get current value and kind, then modify
        let (kind, value, min, max, opt_count) = match self.current_section {
            0 => { let e = &self.general[idx]; (e.kind, e.value, e.min_val, e.max_val, e.option_count) }
            1 => { let e = &self.appearance[idx]; (e.kind, e.value, e.min_val, e.max_val, e.option_count) }
            2 => { let e = &self.ai[idx]; (e.kind, e.value, e.min_val, e.max_val, e.option_count) }
            3 => { let e = &self.keybindings[idx]; (e.kind, e.value, e.min_val, e.max_val, e.option_count) }
            _ => return SettingsAction::None,
        };

        let new_val = match kind {
            SettingKind::Toggle => if value != 0 { 0 } else { 1 },
            SettingKind::Select => {
                let v = (value as i32 + delta).max(0).min(max as i32);
                let oc = if opt_count > 0 { opt_count as i32 } else { 1 };
                ((v % oc + oc) % oc) as u32
            }
            SettingKind::Range => {
                let v = (value as i32 + delta).max(min as i32).min(max as i32);
                v as u32
            }
        };

        match self.current_section {
            0 => self.general[idx].value = new_val,
            1 => self.appearance[idx].value = new_val,
            2 => self.ai[idx].value = new_val,
            3 => self.keybindings[idx].value = new_val,
            _ => {}
        }
        SettingsAction::SettingChanged
    }

    fn toggle(&mut self) -> SettingsAction {
        if self.current_section >= 4 { return SettingsAction::None; }
        let idx = self.current_setting;
        let count = self.section_count();
        if idx >= count { return SettingsAction::None; }

        let entry = match self.current_section {
            0 => &mut self.general[idx],
            1 => &mut self.appearance[idx],
            2 => &mut self.ai[idx],
            3 => &mut self.keybindings[idx],
            _ => return SettingsAction::None,
        };

        match entry.kind {
            SettingKind::Toggle => {
                entry.value = if entry.value != 0 { 0 } else { 1 };
            }
            SettingKind::Select => {
                entry.value = (entry.value + 1) % (entry.option_count as u32);
            }
            SettingKind::Range => {
                entry.value = entry.value.wrapping_add(1);
                if entry.value > entry.max_val { entry.value = entry.min_val; }
            }
        }
        SettingsAction::SettingChanged
    }

    pub fn get_theme_index(&self) -> usize {
        self.appearance[0].value as usize
    }

    pub fn render(&self, buffer: &mut Buffer, area: Rect, theme: &Theme) {
        let w = area.w;
        let h = area.h;
        if w < 20 || h < 8 { return; }

        // Dim background
        for y in area.y..area.y + area.h {
            for x in area.x..area.x + area.w {
                let cell = buffer.get_cell(x, y);
                buffer.set_cell(x, y, Cell::new(cell.ch, theme::ansi_color(theme, 0x08), cell.bg));
            }
        }

        // Modal box
        let mw = if w - 4 < 60 { w - 4 } else { 60 };
        let mh = if h - 2 < 24 { h - 2 } else { 24 };
        let mx = area.x + (w - mw) / 2;
        let my = area.y + (h - mh) / 2;

        // Shadow
        for y in (my + 1)..(my + mh + 1) {
            if y >= area.y + area.h { break; }
            for x in (mx + 1)..(mx + mw + 1) {
                if x >= area.x + area.w { break; }
                buffer.set_cell(x, y, Cell::new(b' ', theme.foreground, Color::rgb(10, 10, 10)));
            }
        }

        // Background
        for y in my..(my + mh) {
            if y >= area.y + area.h { break; }
            for x in mx..(mx + mw) {
                if x >= area.x + area.w { break; }
                buffer.set_cell(x, y, Cell::new(b' ', theme.foreground, theme.popover));
            }
        }

        // Border
        let bc = theme.ring;
        let bg = theme.popover;
        for x in mx..(mx + mw) {
            if x >= area.x + area.w { break; }
            buffer.set_cell(x, my, Cell::new(b'-', bc, bg));
            if my + mh - 1 < area.y + area.h {
                buffer.set_cell(x, my + mh - 1, Cell::new(b'-', bc, bg));
            }
        }
        for y in my..(my + mh) {
            if y >= area.y + area.h { break; }
            buffer.set_cell(mx, y, Cell::new(b'|', bc, bg));
            if mx + mw - 1 < area.x + area.w {
                buffer.set_cell(mx + mw - 1, y, Cell::new(b'|', bc, bg));
            }
        }
        buffer.set_cell(mx, my, Cell::new(b'+', bc, bg));
        if mx + mw - 1 < area.x + area.w {
            buffer.set_cell(mx + mw - 1, my, Cell::new(b'+', bc, bg));
        }
        if my + mh - 1 < area.y + area.h {
            buffer.set_cell(mx, my + mh - 1, Cell::new(b'+', bc, bg));
        }
        if mx + mw - 1 < area.x + area.w && my + mh - 1 < area.y + area.h {
            buffer.set_cell(mx + mw - 1, my + mh - 1, Cell::new(b'+', bc, bg));
        }

        // Title
        let title = " SETTINGS ";
        let tx = mx + (mw - title.len()) / 2;
        buffer.set_str(tx, my, title, theme.accent, bg);

        // Section tabs
        let tab_y = my + 2;
        let mut tab_x = mx + 2;
        for i in 0..SECTION_COUNT {
            let name = section_name(i);
            let is_active = i == self.current_section;
            let name_bytes = name.as_bytes();

            if is_active {
                for x in tab_x..tab_x + name_bytes.len() + 2 {
                    if x < mx + mw - 1 && x < buffer.width {
                        buffer.set_cell(x, tab_y, Cell::new(b' ', theme.popover, theme.accent));
                    }
                }
                if tab_x + 1 < buffer.width {
                    buffer.set_str(tab_x + 1, tab_y, name, theme.popover, theme.accent);
                }
            } else {
                if tab_x < buffer.width {
                    buffer.set_str(tab_x, tab_y, name, theme.muted_foreground, bg);
                }
            }

            tab_x += name_bytes.len() + 3;
            if tab_x > mx + mw - 5 { break; }
        }

        // Divider
        let div_y = tab_y + 1;
        for x in (mx + 1)..(mx + mw - 1) {
            if x < area.x + area.w {
                buffer.set_cell(x, div_y, Cell::new(b'-', theme.border, bg));
            }
        }

        // Content
        let content_y = div_y + 1;
        let content_h = mh.saturating_sub(content_y - my + 2);

        if self.current_section == 4 {
            self.render_about(buffer, mx + 2, content_y, mw - 4, content_h, theme);
        } else {
            self.render_settings_list(buffer, mx + 2, content_y, mw - 4, content_h, theme);
        }

        // Footer
        if my + mh - 2 >= area.y && my + mh - 2 < area.y + area.h {
            let hint = b"1-5:Section  Up/Down:Move  Left/Right:Change  Esc:Close";
            let hx = mx + 1;
            for (i, &b) in hint.iter().enumerate() {
                if i >= mw - 2 { break; }
                if hx + i < area.x + area.w {
                    buffer.set_cell(hx + i, my + mh - 2, Cell::new(b, theme.muted_foreground, bg));
                }
            }
        }
    }

    fn render_settings_list(&self, buffer: &mut Buffer, x: usize, y: usize, w: usize, h: usize, theme: &Theme) {
        let bg = theme.popover;

        // Get settings for current section
        let settings: &[SettingEntry] = match self.current_section {
            0 => &self.general[..self.general_count],
            1 => &self.appearance[..self.appearance_count],
            2 => &self.ai[..self.ai_count],
            3 => &self.keybindings[..self.keybinding_count],
            _ => &[],
        };

        for i in 0..h {
            if i >= settings.len() { break; }
            let setting_y = y + i;
            if setting_y >= y + h { break; }

            let entry = &settings[i];
            let is_selected = i == self.current_setting;

            if is_selected {
                for dx in 0..w {
                    if x + dx < buffer.width {
                        buffer.set_cell(x + dx, setting_y, Cell::new(b' ', theme.foreground, theme.secondary));
                    }
                }
                if x < buffer.width {
                    buffer.set_cell(x, setting_y, Cell::new(b'>', theme.accent, theme.secondary));
                }
            }

            // Label
            let label = entry.label_str();
            let label_color = if is_selected { theme.foreground } else { theme.muted_foreground };
            let label_bg = if is_selected { theme.secondary } else { bg };
            let max_label = if w / 2 < label.len() { w / 2 } else { label.len() };
            for j in 0..max_label {
                if x + 1 + j < buffer.width {
                    let b = label.as_bytes()[j];
                    buffer.set_cell(x + 1 + j, setting_y, Cell::new(b, label_color, label_bg));
                }
            }

            // Value
            let mut val_buf = [0u8; MAX_VALUE];
            let val_len = entry.value_str(&mut val_buf);

            let val_x = if w > val_len + 2 { x + w - val_len - 2 } else { x + 1 };
            let val_color = match entry.kind {
                SettingKind::Toggle => if entry.value != 0 { theme.success } else { theme.muted_foreground },
                SettingKind::Select => theme.accent,
                SettingKind::Range => theme.info,
            };

            if entry.kind == SettingKind::Range && val_x >= 1 {
                buffer.set_cell(val_x - 1, setting_y, Cell::new(b'[', theme.muted_foreground, label_bg));
            }
            for j in 0..val_len {
                if val_x + j < buffer.width {
                    let b = val_buf[j];
                    buffer.set_cell(val_x + j, setting_y, Cell::new(b, val_color, label_bg));
                }
            }
            if entry.kind == SettingKind::Range && val_x + val_len < x + w {
                buffer.set_cell(val_x + val_len, setting_y, Cell::new(b']', theme.muted_foreground, label_bg));
            }
        }
    }

    fn render_about(&self, buffer: &mut Buffer, x: usize, y: usize, w: usize, h: usize, theme: &Theme) {
        let bg = theme.popover;
        let lines: [(&str, Color); 14] = [
            ("ANKH OS v0.1.0", theme.accent),
            ("", theme.foreground),
            ("AI-Native Capability-Secure", theme.muted_foreground),
            ("Microkernel Operating System", theme.muted_foreground),
            ("", theme.foreground),
            ("Written in Rust (no_std)", theme.foreground),
            ("Target: x86_64 bare-metal", theme.foreground),
            ("", theme.foreground),
            ("Features:", theme.warning),
            ("  Capability-based security", theme.muted_foreground),
            ("  Neural memory scheduler", theme.muted_foreground),
            ("  AI-mediated decisions", theme.muted_foreground),
            ("  Intent-based syscalls", theme.muted_foreground),
            ("  Self-healing kernel", theme.muted_foreground),
        ];

        for (i, &(line, color)) in lines.iter().enumerate() {
            if i >= h { break; }
            if line.is_empty() { continue; }
            let line_bytes = line.as_bytes();
            let len = if line_bytes.len() < w { line_bytes.len() } else { w };
            for j in 0..len {
                if x + j < buffer.width {
                    buffer.set_cell(x + j, y + i, Cell::new(line_bytes[j], color, bg));
                }
            }
        }
    }
}

// ── Actions ──────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    None,
    Redraw,
    Close,
    SettingChanged,
}

pub fn init() {
    crate::kernel::io::early_print("[GPU_SETTINGS] Settings panel initialized\n");
}
