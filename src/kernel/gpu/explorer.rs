//! File Explorer Widget
//!
//! Tree view of the RAMFS filesystem with keyboard navigation.

use crate::kernel::gpu::buffer::{Buffer, Cell};
use crate::kernel::gpu::theme::Theme;

const MAX_ENTRIES: usize = 32;
const MAX_NAME_LEN: usize = 24;

/// File entry type
#[derive(Clone, Copy, PartialEq)]
pub enum EntryType {
    File,
    Directory,
}

/// File explorer state
pub struct Explorer {
    pub names: [[u8; MAX_NAME_LEN]; MAX_ENTRIES],
    pub name_lens: [usize; MAX_ENTRIES],
    pub entry_types: [EntryType; MAX_ENTRIES],
    pub depths: [usize; MAX_ENTRIES],
    pub expanded: [bool; MAX_ENTRIES],
    pub entry_count: usize,
    pub cursor: usize,
    pub scroll_top: usize,
    pub width: usize,
    pub height: usize,
}

impl Explorer {
    pub fn new(width: usize, height: usize) -> Self {
        Explorer {
            names: [[0; MAX_NAME_LEN]; MAX_ENTRIES],
            name_lens: [0; MAX_ENTRIES],
            entry_types: [EntryType::File; MAX_ENTRIES],
            depths: [0; MAX_ENTRIES],
            expanded: [false; MAX_ENTRIES],
            entry_count: 0,
            cursor: 0,
            scroll_top: 0,
            width,
            height,
        }
    }

    pub fn refresh(&mut self) {
        self.entry_count = 0;
        self.scan_directory("/");
    }

    fn scan_directory(&mut self, path: &str) {
        crate::kernel::ramfs::for_each_file_in_dir(path, |name, is_dir| {
            if self.entry_count >= MAX_ENTRIES { return; }
            let i = self.entry_count;
            let etype = if is_dir { EntryType::Directory } else { EntryType::File };
            let bytes = name.as_bytes();
            let len = bytes.len().min(MAX_NAME_LEN - 1);
            self.names[i][..len].copy_from_slice(&bytes[..len]);
            self.name_lens[i] = len;
            self.entry_types[i] = etype;
            self.depths[i] = 0;
            self.expanded[i] = false;
            self.entry_count += 1;
        });
    }

    pub fn handle_key(&mut self, key: u8) -> Option<ExplorerAction> {
        match key {
            0x1B => { return Some(ExplorerAction::Close); }
            b'j' => { if self.cursor + 1 < self.entry_count { self.cursor += 1; } }
            b'k' => { if self.cursor > 0 { self.cursor -= 1; } }
            b'l' | b'\r' => {
                if self.cursor < self.entry_count {
                    if self.entry_types[self.cursor] == EntryType::File {
                        let mut name_buf = [0u8; 64];
                        let len = self.name_lens[self.cursor].min(63);
                        name_buf[..len].copy_from_slice(&self.names[self.cursor][..len]);
                        return Some(ExplorerAction::OpenFile(name_buf, len));
                    }
                }
            }
            b'h' => {}
            b'g' => { self.cursor = 0; }
            b'G' => { if self.entry_count > 0 { self.cursor = self.entry_count - 1; } }
            b'r' => { self.refresh(); }
            _ => {}
        }
        let vis = self.height.saturating_sub(2);
        if self.cursor < self.scroll_top { self.scroll_top = self.cursor; }
        else if self.cursor >= self.scroll_top + vis { self.scroll_top = self.cursor - vis + 1; }
        None
    }

    pub fn render(&self, buffer: &mut Buffer, x: usize, y: usize, w: usize, h: usize, theme: &Theme) {
        // Title
        for col in 0..w { buffer.set_cell(x+col, y, Cell::new(b' ', theme.foreground, theme.card)); }
        buffer.set_str(x+2, y, "Explorer", theme.accent, theme.card);

        let vis = h.saturating_sub(2);
        let mut shown = 0;
        for i in 0..self.entry_count {
            if shown >= vis { break; }
            let row = y + 1 + shown;
            let indent = self.depths[i].min(4) * 2;
            for col in 0..indent.min(w-1) { buffer.set_cell(x+col, row, Cell::new(b' ', theme.foreground, theme.background)); }
            let icon = if self.entry_types[i] == EntryType::Directory { b'>' } else { b' ' };
            if indent < w {
                let ic = if self.entry_types[i] == EntryType::Directory { theme.accent } else { theme.muted_foreground };
                buffer.set_cell(x+indent, row, Cell::new(icon, ic, theme.background));
            }
            let ns = indent + 1;
            if ns < w {
                let nw = w.saturating_sub(ns);
                let name = unsafe { core::str::from_utf8_unchecked(&self.names[i][..self.name_lens[i]]) };
                let nb = name.as_bytes();
                let cl = nb.len().min(nw);
                let (fg, bg) = if i == self.cursor { (theme.background, theme.accent) } else {
                    if self.entry_types[i] == EntryType::Directory { (theme.accent, theme.background) } else { (theme.foreground, theme.background) }
                };
                for col in 0..nw { let ch = if col < cl { nb[col] } else { b' ' }; buffer.set_cell(x+ns+col, row, Cell::new(ch, fg, bg)); }
            }
            shown += 1;
        }
        for row in shown..vis { for col in 0..w { buffer.set_cell(x+col, y+1+row, Cell::new(b' ', theme.foreground, theme.background)); } }

        // Status
        let sy = y + h - 1;
        for col in 0..w { buffer.set_cell(x+col, sy, Cell::new(b' ', theme.foreground, theme.card)); }
        buffer.set_str(x+1, sy, "j/k=navigate l=open r=refresh", theme.muted_foreground, theme.card);
    }
}

pub enum ExplorerAction {
    OpenFile([u8; 64], usize),
    Close,
}
