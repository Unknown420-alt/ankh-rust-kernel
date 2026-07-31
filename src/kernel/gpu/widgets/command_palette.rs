use super::input::Input;
use super::super::color::Color;
use super::super::framebuffer::Framebuffer;
use super::super::draw;
use super::super::font;
use super::super::theme::Theme;
use super::super::ui_layout::{HEADER_HEIGHT, STATUSBAR_HEIGHT};

#[derive(Clone, Copy)]
pub struct PaletteEntry {
    pub name: [u8; 24],
    pub name_len: usize,
    pub desc: [u8; 48],
    pub desc_len: usize,
}

pub struct CommandPalette {
    pub visible: bool,
    pub input: Input,
    pub entries: [PaletteEntry; 32],
    pub entry_count: usize,
    pub filtered: [usize; 32],
    pub filtered_count: usize,
    pub selected: usize,
    pub scroll: usize,
    pub screen_w: f32,
    pub screen_h: f32,
    pub dialog_x: f32,
    pub dialog_y: f32,
    pub dialog_w: f32,
    pub dialog_h: f32,
}

impl CommandPalette {
    pub fn new(screen_w: f32, screen_h: f32) -> Self {
        let dialog_w = 448.0;
        let dialog_h = 320.0;
        let dialog_x = (screen_w - dialog_w) / 2.0;
        let dialog_y = (screen_h - dialog_h) / 3.0;
        
        let input_x = dialog_x + 16.0;
        let input_y = dialog_y + 16.0;
        let input_w = dialog_w - 32.0;
        
        let mut entries: [PaletteEntry; 32] = [PaletteEntry { name: [0; 24], name_len: 0, desc: [0; 48], desc_len: 0 }; 32];
        let _ = &mut entries; // ensure it's initialized

        CommandPalette {
            visible: false,
            input: Input::new(input_x, input_y, input_w, "Type a command..."),
            entries,
            entry_count: 0,
            filtered: [0; 32],
            filtered_count: 0,
            selected: 0,
            scroll: 0,
            screen_w,
            screen_h,
            dialog_x,
            dialog_y,
            dialog_w,
            dialog_h,
        }
    }
    
    pub fn toggle(&mut self) {
        self.visible = !self.visible;
        if self.visible {
            self.input.clear();
            self.input.focused = true;
            self.selected = 0;
            self.scroll = 0;
            self.update_filter();
        }
    }
    
    pub fn add_entry(&mut self, name: &[u8], desc: &[u8]) {
        if self.entry_count >= 32 {
            return;
        }
        
        let entry = &mut self.entries[self.entry_count];
        let name_len = name.len().min(24);
        entry.name[..name_len].copy_from_slice(&name[..name_len]);
        entry.name_len = name_len;
        
        let desc_len = desc.len().min(48);
        entry.desc[..desc_len].copy_from_slice(&desc[..desc_len]);
        entry.desc_len = desc_len;
        
        self.entry_count += 1;
        self.update_filter();
    }
    
    pub fn update_filter(&mut self) {
        self.filtered_count = 0;
        
        if self.input.value_len == 0 {
            // Show all entries when input is empty
            for i in 0..self.entry_count {
                self.filtered[self.filtered_count] = i;
                self.filtered_count += 1;
            }
        } else {
            let query = &self.input.value[..self.input.value_len];
            
            for i in 0..self.entry_count {
                let entry = &self.entries[i];
                let name = &entry.name[..entry.name_len];
                
                // Simple substring match (case-insensitive would be better but keeping it simple)
                if name.windows(query.len()).any(|window| window == query) {
                    self.filtered[self.filtered_count] = i;
                    self.filtered_count += 1;
                }
            }
        }
        
        // Ensure selected is within bounds
        if self.selected >= self.filtered_count && self.filtered_count > 0 {
            self.selected = self.filtered_count - 1;
        }
    }
    
    pub fn handle_key(&mut self, key: u8) -> Option<usize> {
        if !self.visible {
            return None;
        }
        
        match key {
            0x1B => { // ESC
                self.visible = false;
                None
            }
            0x0D => { // Enter
                let result = self.selected;
                self.visible = false;
                Some(result)
            }
            0x48 => { // Up
                if self.selected > 0 {
                    self.selected -= 1;
                    // Adjust scroll if needed
                    if self.selected < self.scroll {
                        self.scroll = self.selected;
                    }
                }
                None
            }
            0x50 => { // Down
                if self.selected + 1 < self.filtered_count {
                    self.selected += 1;
                    // Adjust scroll if needed (show 8 items max in viewport)
                    let visible_items = 8;
                    if self.selected >= self.scroll + visible_items {
                        self.scroll = self.selected - visible_items + 1;
                    }
                }
                None
            }
            0x08 => { // Backspace
                self.input.backspace();
                self.update_filter();
                None
            }
            0x20..=0x7E => { // Printable ASCII
                self.input.insert_char(key);
                self.update_filter();
                None
            }
            _ => None,
        }
    }
    
    pub fn draw(&self, fb: &mut Framebuffer, theme: &Theme) {
        if !self.visible {
            return;
        }
        
        // Backdrop: full workspace area with semi-transparent black
        let backdrop_color = Color::new(0, 0, 0, 76);
        draw::fill_rounded_rect(fb, 0.0, HEADER_HEIGHT, self.screen_w, self.screen_h - HEADER_HEIGHT - STATUSBAR_HEIGHT, 0.0, backdrop_color);
        
        // Dialog background
        draw::fill_rounded_rect(fb, self.dialog_x, self.dialog_y, self.dialog_w, self.dialog_h, theme.radius * 1.8, theme.popover);
        
        // Dialog border
        draw::stroke_rect(fb, self.dialog_x, self.dialog_y, self.dialog_w, self.dialog_h, theme.border);
        
        // Input widget
        self.input.draw(fb, theme);
        
        // Separator line below input
        let sep_y = self.dialog_y + 16.0 + self.input.height() + 8.0;
        draw::hline(fb, self.dialog_x + 16.0, sep_y, self.dialog_w - 32.0, theme.border);
        
        // Results list
        let item_h = 32.0;
        let start_y = sep_y + 8.0;
        let max_visible = 8;
        
        for i in 0..max_visible {
            let idx = self.scroll + i;
            if idx >= self.filtered_count {
                break;
            }
            
            let entry_idx = self.filtered[idx];
            let entry = &self.entries[entry_idx];
            
            let item_y = start_y + i as f32 * item_h;
            
            // Check if this item is selected
            if idx == self.selected {
                // Selected item background
                draw::fill_rounded_rect(fb, self.dialog_x + 8.0, item_y, self.dialog_w - 16.0, item_h, 4.0, theme.accent);
            }
            
            // Draw entry name
            if let Ok(name) = core::str::from_utf8(&entry.name[..entry.name_len]) {
                let name_x = self.dialog_x + 16.0;
                let name_y = item_y + 6.0;
                let name_color = if idx == self.selected { theme.accent_foreground } else { theme.foreground };
                font::draw_string(fb, name, name_x as u32, name_y as u32, name_color, Color::TRANSPARENT);
            }
            
            // Draw entry description
            if let Ok(desc) = core::str::from_utf8(&entry.desc[..entry.desc_len]) {
                let desc_x = self.dialog_x + 16.0 + 200.0;
                let desc_y = item_y + 6.0;
                let desc_color = if idx == self.selected { theme.accent_foreground } else { theme.muted_foreground };
                font::draw_string(fb, desc, desc_x as u32, desc_y as u32, desc_color, Color::TRANSPARENT);
            }
        }
        
        // Scroll indicators if needed
        if self.filtered_count > max_visible {
            if self.scroll > 0 {
                // Up arrow
                font::draw_string(fb, "^", (self.dialog_x + self.dialog_w - 20.0) as u32, (start_y - 8.0) as u32, theme.muted_foreground, Color::TRANSPARENT);
            }
            if self.scroll + max_visible < self.filtered_count {
                // Down arrow
                font::draw_string(fb, "v", (self.dialog_x + self.dialog_w - 20.0) as u32, (start_y + max_visible as f32 * item_h + 4.0) as u32, theme.muted_foreground, Color::TRANSPARENT);
            }
        }
    }
}