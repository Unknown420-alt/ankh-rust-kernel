//! Code Editor Widget
//!
//! A minimal text editor with line numbers and basic editing.

use crate::kernel::gpu::buffer::{Buffer, Cell};
use crate::kernel::gpu::theme::Theme;

const MAX_LINES: usize = 128;
const MAX_LINE_LEN: usize = 100;

/// Editor mode
#[derive(Clone, Copy, PartialEq)]
pub enum EditorMode {
    Normal,
    Insert,
    Visual,
    Command,
}

/// Code editor state
pub struct Editor {
    pub lines: [[u8; MAX_LINE_LEN]; MAX_LINES],
    pub line_lens: [usize; MAX_LINES],
    pub line_count: usize,
    pub cursor_row: usize,
    pub cursor_col: usize,
    pub scroll_top: usize,
    pub mode: EditorMode,
    pub filename: [u8; 64],
    pub filename_len: usize,
    pub modified: bool,
    pub status_msg: [u8; 64],
    pub status_msg_len: usize,
    pub width: usize,
    pub height: usize,
}

impl Editor {
    pub fn new(width: usize, height: usize) -> Self {
        let mut lines = [[0u8; MAX_LINE_LEN]; MAX_LINES];
        let mut line_lens = [0usize; MAX_LINES];

        let welcome = b"Welcome to ANKH Editor";
        lines[0][..welcome.len()].copy_from_slice(welcome);
        line_lens[0] = welcome.len();

        let help1 = b"Press 'i' for insert mode";
        lines[1][..help1.len()].copy_from_slice(help1);
        line_lens[1] = help1.len();

        let help2 = b"Press ':w' to save, ':q' to quit";
        lines[2][..help2.len()].copy_from_slice(help2);
        line_lens[2] = help2.len();

        Editor {
            lines,
            line_lens,
            line_count: 3,
            cursor_row: 0,
            cursor_col: 0,
            scroll_top: 0,
            mode: EditorMode::Normal,
            filename: [0; 64],
            filename_len: 0,
            modified: false,
            status_msg: [0; 64],
            status_msg_len: 0,
            width,
            height,
        }
    }

    pub fn load_file(&mut self, name: &str) -> bool {
        if let Some((start, end)) = crate::kernel::ramfs::read_file_by_name(name) {
            if let Some(data) = crate::kernel::ramfs::get_file_data(start, end) {
                self.line_count = 0;
                let mut line_start = 0;
                for i in 0..data.len() {
                    if data[i] == b'\n' || i == data.len() - 1 {
                        let line_end = if data[i] == b'\n' { i } else { i + 1 };
                        if self.line_count < MAX_LINES {
                            let len = (line_end - line_start).min(MAX_LINE_LEN - 1);
                            self.lines[self.line_count][..len].copy_from_slice(&data[line_start..line_start + len]);
                            self.line_lens[self.line_count] = len;
                            self.line_count += 1;
                        }
                        line_start = i + 1;
                    }
                }
                if self.line_count == 0 { self.line_count = 1; }

                let name_bytes = name.as_bytes();
                let copy_len = name_bytes.len().min(63);
                self.filename[..copy_len].copy_from_slice(&name_bytes[..copy_len]);
                self.filename_len = copy_len;
                self.modified = false;
                self.set_status("File loaded");
                return true;
            }
        }
        self.set_status("File not found");
        false
    }

    pub fn save_file(&mut self) -> bool {
        if self.filename_len == 0 {
            self.set_status("No filename");
            return false;
        }
        let mut content = [0u8; 8192];
        let mut pos = 0;
        for i in 0..self.line_count {
            let len = self.line_lens[i];
            for j in 0..len {
                if pos < content.len() {
                    content[pos] = self.lines[i][j];
                    pos += 1;
                }
            }
            if i < self.line_count - 1 && pos < content.len() {
                content[pos] = b'\n';
                pos += 1;
            }
        }
        let filename = unsafe { core::str::from_utf8_unchecked(&self.filename[..self.filename_len]) };
        if crate::kernel::ramfs::create_file(filename, &content[..pos]).is_some() {
            self.modified = false;
            self.set_status("Saved");
            true
        } else {
            self.set_status("Save failed");
            false
        }
    }

    pub fn set_status(&mut self, msg: &str) {
        let bytes = msg.as_bytes();
        let len = bytes.len().min(63);
        self.status_msg[..len].copy_from_slice(&bytes[..len]);
        self.status_msg_len = len;
    }

    pub fn handle_key(&mut self, key: u8) -> bool {
        match self.mode {
            EditorMode::Normal => self.handle_normal_key(key),
            EditorMode::Insert => self.handle_insert_key(key),
            _ => { self.mode = EditorMode::Normal; false }
        }
    }

    fn handle_normal_key(&mut self, key: u8) -> bool {
        match key {
            b'i' => { self.mode = EditorMode::Insert; self.set_status("-- INSERT --"); }
            b'I' => { self.cursor_col = 0; self.mode = EditorMode::Insert; self.set_status("-- INSERT --"); }
            b'a' => {
                if self.cursor_col < self.line_lens[self.cursor_row] { self.cursor_col += 1; }
                self.mode = EditorMode::Insert;
                self.set_status("-- INSERT --");
            }
            b'A' => { self.cursor_col = self.line_lens[self.cursor_row]; self.mode = EditorMode::Insert; self.set_status("-- INSERT --"); }
            b'h' => { if self.cursor_col > 0 { self.cursor_col -= 1; } }
            b'j' => {
                if self.cursor_row + 1 < self.line_count {
                    self.cursor_row += 1;
                    self.cursor_col = self.cursor_col.min(self.line_lens[self.cursor_row]);
                }
            }
            b'k' => {
                if self.cursor_row > 0 {
                    self.cursor_row -= 1;
                    self.cursor_col = self.cursor_col.min(self.line_lens[self.cursor_row]);
                }
            }
            b'l' => { if self.cursor_col < self.line_lens[self.cursor_row] { self.cursor_col += 1; } }
            b'0' => { self.cursor_col = 0; }
            b'$' => { self.cursor_col = self.line_lens[self.cursor_row]; }
            b'x' => {
                if self.cursor_col < self.line_lens[self.cursor_row] {
                    let len = self.line_lens[self.cursor_row];
                    for i in self.cursor_col..len-1 {
                        self.lines[self.cursor_row][i] = self.lines[self.cursor_row][i+1];
                    }
                    self.line_lens[self.cursor_row] -= 1;
                    self.modified = true;
                }
            }
            b'd' => {
                if self.line_count > 1 {
                    for i in self.cursor_row..self.line_count-1 {
                        self.lines[i] = self.lines[i+1];
                        self.line_lens[i] = self.line_lens[i+1];
                    }
                    self.line_count -= 1;
                    if self.cursor_row >= self.line_count { self.cursor_row = self.line_count - 1; }
                    self.cursor_col = 0;
                    self.modified = true;
                }
            }
            b'o' => {
                if self.line_count < MAX_LINES {
                    for i in (self.cursor_row+1..=self.line_count).rev() {
                        if i < MAX_LINES { self.lines[i] = self.lines[i-1]; self.line_lens[i] = self.line_lens[i-1]; }
                    }
                    self.lines[self.cursor_row+1] = [0; MAX_LINE_LEN];
                    self.line_lens[self.cursor_row+1] = 0;
                    self.line_count += 1;
                    self.cursor_row += 1;
                    self.cursor_col = 0;
                    self.mode = EditorMode::Insert;
                    self.modified = true;
                }
            }
            b'O' => {
                if self.line_count < MAX_LINES {
                    for i in (self.cursor_row..self.line_count).rev() {
                        if i < MAX_LINES-1 { self.lines[i+1] = self.lines[i]; self.line_lens[i+1] = self.line_lens[i]; }
                    }
                    self.lines[self.cursor_row] = [0; MAX_LINE_LEN];
                    self.line_lens[self.cursor_row] = 0;
                    self.line_count += 1;
                    self.cursor_col = 0;
                    self.mode = EditorMode::Insert;
                    self.modified = true;
                }
            }
            b':' => { self.mode = EditorMode::Command; self.set_status(":"); }
            b'G' => { self.cursor_row = self.line_count - 1; self.cursor_col = 0; }
            b'g' => { self.cursor_row = 0; self.cursor_col = 0; }
            _ => {}
        }
        self.update_scroll();
        false
    }

    fn handle_insert_key(&mut self, key: u8) -> bool {
        match key {
            0x1B => { self.mode = EditorMode::Normal; if self.cursor_col > 0 { self.cursor_col -= 1; } self.set_status(""); }
            0x08 => {
                // H54: Backspace — check len > 0 to avoid usize underflow
                if self.cursor_col > 0 {
                    let len = self.line_lens[self.cursor_row];
                    if len > 0 {
                        for i in self.cursor_col-1..len-1 { self.lines[self.cursor_row][i] = self.lines[self.cursor_row][i+1]; }
                    }
                    self.line_lens[self.cursor_row] = self.line_lens[self.cursor_row].saturating_sub(1);
                    self.cursor_col -= 1;
                    self.modified = true;
                } else if self.cursor_row > 0 {
                    let prev_len = self.line_lens[self.cursor_row-1];
                    let cur_len = self.line_lens[self.cursor_row];
                    let total = prev_len + cur_len;
                    if total < MAX_LINE_LEN {
                        for i in 0..cur_len { self.lines[self.cursor_row-1][prev_len+i] = self.lines[self.cursor_row][i]; }
                        self.line_lens[self.cursor_row-1] = total;
                        for i in self.cursor_row..self.line_count-1 { self.lines[i] = self.lines[i+1]; self.line_lens[i] = self.line_lens[i+1]; }
                        self.line_count -= 1;
                        self.cursor_row -= 1;
                        self.cursor_col = prev_len;
                        self.modified = true;
                    }
                }
            }
            b'\r' | b'\n' => {
                if self.line_count < MAX_LINES {
                    let split = self.cursor_col;
                    let cur_len = self.line_lens[self.cursor_row];
                    for i in (self.cursor_row+1..=self.line_count).rev() {
                        if i < MAX_LINES { self.lines[i] = self.lines[i-1]; self.line_lens[i] = self.line_lens[i-1]; }
                    }
                    let after_len = cur_len - split;
                    let mut after = [0u8; MAX_LINE_LEN];
                    after[..after_len].copy_from_slice(&self.lines[self.cursor_row][split..cur_len]);
                    self.lines[self.cursor_row+1] = after;
                    self.line_lens[self.cursor_row+1] = after_len;
                    self.lines[self.cursor_row][split..cur_len].copy_from_slice(&[0; MAX_LINE_LEN][..cur_len-split]);
                    self.line_lens[self.cursor_row] = split;
                    self.line_count += 1;
                    self.cursor_row += 1;
                    self.cursor_col = 0;
                    self.modified = true;
                }
            }
            b'\t' => {
                let line = &mut self.lines[self.cursor_row];
                let len = self.line_lens[self.cursor_row];
                if len + 4 < MAX_LINE_LEN {
                    for i in (self.cursor_col..len).rev() { line[i+4] = line[i]; }
                    for i in 0..4 { line[self.cursor_col+i] = b' '; }
                    self.line_lens[self.cursor_row] = len + 4;
                    self.cursor_col += 4;
                    self.modified = true;
                }
            }
            c if c >= 0x20 && c < 0x7F => {
                let len = self.line_lens[self.cursor_row];
                if len < MAX_LINE_LEN - 1 {
                    let line = &mut self.lines[self.cursor_row];
                    for i in (self.cursor_col..len).rev() { line[i+1] = line[i]; }
                    line[self.cursor_col] = c;
                    self.line_lens[self.cursor_row] = len + 1;
                    self.cursor_col += 1;
                    self.modified = true;
                }
            }
            _ => {}
        }
        self.update_scroll();
        false
    }

    fn update_scroll(&mut self) {
        let vis = self.height.saturating_sub(2);
        if self.cursor_row < self.scroll_top { self.scroll_top = self.cursor_row; }
        else if self.cursor_row >= self.scroll_top + vis { self.scroll_top = self.cursor_row - vis + 1; }
    }

    pub fn render(&self, buffer: &mut Buffer, x: usize, y: usize, w: usize, h: usize, theme: &Theme) {
        let lnw = 4; // line number width

        // Title bar
        for col in 0..w { buffer.set_cell(x + col, y, Cell::new(b' ', theme.foreground, theme.card)); }
        let title = if self.filename_len > 0 { unsafe { core::str::from_utf8_unchecked(&self.filename[..self.filename_len]) } } else { "[No Name]" };
        buffer.set_str(x + 2, y, title, theme.accent, theme.card);
        if self.modified { buffer.set_cell(x + title.len() + 3, y, Cell::new(b'*', theme.warning, theme.card)); }
        let mode_str = match self.mode { EditorMode::Normal => "NORMAL", EditorMode::Insert => "INSERT", _ => "VISUAL" };
        let mode_color = match self.mode { EditorMode::Normal => theme.foreground, EditorMode::Insert => theme.success, _ => theme.warning };
        buffer.set_str(x + w.saturating_sub(mode_str.len() + 2), y, mode_str, mode_color, theme.card);

        // Content
        let vis = h.saturating_sub(2);
        for row in 0..vis {
            let idx = self.scroll_top + row;
            let sy = y + 1 + row;
            if idx < self.line_count {
                // Line number
                let mut nb = [0u8; 4];
                let num = idx + 1;
                let mut nl = 0;
                let mut v = num;
                if v == 0 { nb[0] = b'0'; nl = 1; }
                else { while v > 0 && nl < 4 { nb[nl] = b'0' + (v % 10) as u8; v /= 10; nl += 1; } for i in 0..nl/2 { let t = nb[i]; nb[i] = nb[nl-1-i]; nb[nl-1-i] = t; } }
                for i in nl..lnw { buffer.set_cell(x+i, sy, Cell::new(b' ', theme.muted_foreground, theme.background)); }
                for i in 0..nl { buffer.set_cell(x+lnw-nl+i, sy, Cell::new(nb[i], theme.muted_foreground, theme.background)); }
                buffer.set_cell(x+lnw, sy, Cell::new(b' ', theme.foreground, theme.background));
                // Content
                let len = self.line_lens[idx];
                let cw = w.saturating_sub(lnw + 1);
                for col in 0..cw {
                    let ch = if col < len { self.lines[idx][col] } else { b' ' };
                    let (fg, bg) = if idx == self.cursor_row && col == self.cursor_col { (theme.background, theme.accent) } else { (theme.foreground, theme.background) };
                    buffer.set_cell(x+lnw+1+col, sy, Cell::new(ch, fg, bg));
                }
            } else {
                buffer.set_cell(x, sy, Cell::new(b'~', theme.muted_foreground, theme.background));
                for col in 1..w { buffer.set_cell(x+col, sy, Cell::new(b' ', theme.foreground, theme.background)); }
            }
        }

        // Status line
        let sy = y + h - 1;
        for col in 0..w { buffer.set_cell(x+col, sy, Cell::new(b' ', theme.foreground, theme.card)); }
        if self.status_msg_len > 0 {
            let s = unsafe { core::str::from_utf8_unchecked(&self.status_msg[..self.status_msg_len]) };
            buffer.set_str(x+1, sy, s, theme.muted_foreground, theme.card);
        }
    }

    pub fn is_command_mode(&self) -> bool { self.mode == EditorMode::Command }
}
