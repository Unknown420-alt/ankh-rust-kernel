//! Readline-style Line Editor — command buffer, cursor, history, navigation
//!
//! Provides:
//! - Buffer management with cursor movement
//! - History navigation with persistent ring buffer
//! - Common Emacs-style keybindings (Ctrl+A/E/U/K/W/L)
//! - Tab completion integration
//!
//! Designed for no_std use with fixed-size buffers.

use super::completer::{Completer, Completion};

const BUF_SIZE: usize = 256;
const HISTORY_SIZE: usize = 64;

/// Actions returned by the line editor to the shell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineAction {
    /// Continue editing (no submission).
    Continue,
    /// Submit the current line for execution.
    Submit,
    /// Interrupt (Ctrl+C).
    Interrupt,
    /// EOF (Ctrl+D on empty line).
    Eof,
    /// Clear the screen.
    Clear,
}

/// Search direction for history navigation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SearchDirection {
    Forward,
    Backward,
}

// ── Command History ────────────────────────────────────────────────────────

/// Ring buffer of past commands.
pub struct CommandHistory {
    entries: [[u8; BUF_SIZE]; HISTORY_SIZE],
    entry_lens: [usize; HISTORY_SIZE],
    count: usize,
    max: usize,
    head: usize, // next write position
}

impl CommandHistory {
    pub const fn new() -> Self {
        CommandHistory {
            entries: [[0; BUF_SIZE]; HISTORY_SIZE],
            entry_lens: [0; HISTORY_SIZE],
            count: 0,
            max: HISTORY_SIZE,
            head: 0,
        }
    }

    /// Add a command to history (deduplicates against last entry).
    pub fn push(&mut self, cmd: &[u8]) {
        if cmd.is_empty() { return; }
        // Don't duplicate last entry
        if self.count > 0 {
            let last_idx = if self.head == 0 { self.max - 1 } else { self.head - 1 };
            if self.entry_lens[last_idx] == cmd.len() {
                let mut same = true;
                for i in 0..cmd.len() {
                    if self.entries[last_idx][i] != cmd[i] { same = false; break; }
                }
                if same { return; }
            }
        }
        let len = cmd.len().min(BUF_SIZE - 1);
        self.entries[self.head][..len].copy_from_slice(&cmd[..len]);
        self.entry_lens[self.head] = len;
        self.head = (self.head + 1) % self.max;
        if self.count < self.max { self.count += 1; }
    }

    /// Get entry at `index` (0 = most recent).
    pub fn get(&self, index: usize) -> Option<(&[u8], usize)> {
        if index >= self.count { return None; }
        let idx = if self.head == 0 {
            self.max - 1 - index
        } else {
            let raw = self.head.wrapping_sub(1).wrapping_sub(index);
            raw % self.max
        };
        let len = self.entry_lens[idx];
        Some((&self.entries[idx][..len], idx))
    }

    /// Number of entries in history.
    pub fn len(&self) -> usize { self.count }

    /// Search backwards for a matching prefix.
    pub fn search(&self, query: &[u8], start: usize, dir: SearchDirection) -> Option<(usize, usize)> {
        let max_look = self.count.min(256);
        for offset in 0..max_look {
            let idx = match dir {
                SearchDirection::Backward => start + offset,
                SearchDirection::Forward => {
                    if start >= offset + 1 { start - offset - 1 } else { continue; }
                }
            };
            if idx >= self.count { continue; }
            if let Some((entry, _)) = self.get(idx) {
                let min_len = query.len().min(entry.len());
                let mut matches = true;
                for i in 0..min_len {
                    if query[i] != entry[i] { matches = false; break; }
                }
                if matches && query.len() <= entry.len() { return Some((idx, entry.len())); }
            }
        }
        None
    }
}

// ── Line Editor ────────────────────────────────────────────────────────────

/// Readline-style line editor with full keybinding support.
pub struct LineEditor {
    /// Command buffer
    pub buffer: [u8; BUF_SIZE],
    /// Current cursor position (byte offset in buffer)
    pub cursor: usize,
    /// Current length of buffer content
    pub len: usize,

    /// Command history
    history: CommandHistory,
    /// Index in history we're currently viewing (None = fresh line)
    history_idx: Option<usize>,
    /// Snapshot of the current line before browsing history
    saved_line: [u8; BUF_SIZE],
    saved_len: usize,

    /// Tab completion state
    completions: [Completion; 32],
    completion_count: usize,
    completion_idx: usize,
}

impl LineEditor {
    pub const fn new() -> Self {
        LineEditor {
            buffer: [0; BUF_SIZE],
            cursor: 0,
            len: 0,
            history: CommandHistory::new(),
            history_idx: None,
            saved_line: [0; BUF_SIZE],
            saved_len: 0,
            completions: [Completion {
                text: [0; 64],
                len: 0,
                kind: 0,
            }; 32],
            completion_count: 0,
            completion_idx: 0,
        }
    }

    /// Reset the buffer for a new line.
    pub fn reset(&mut self) {
        self.len = 0;
        self.cursor = 0;
        self.history_idx = None;
        self.completion_count = 0;
    }

    /// Get the current command line as bytes.
    pub fn line(&self) -> &[u8] {
        &self.buffer[..self.len]
    }

    /// Set the line content (e.g. from history restore).
    fn set_line(&mut self, data: &[u8]) {
        let n = data.len().min(BUF_SIZE - 1);
        self.buffer[..n].copy_from_slice(&data[..n]);
        self.len = n;
        self.cursor = n;
    }

    /// Insert a byte at the cursor position.
    fn insert(&mut self, ch: u8) {
        if self.len >= BUF_SIZE - 1 { return; }
        // Shift bytes right
        let mut i = self.len;
        while i > self.cursor {
            self.buffer[i] = self.buffer[i - 1];
            i -= 1;
        }
        self.buffer[self.cursor] = ch;
        self.len += 1;
        self.cursor += 1;
    }

    /// Delete the character at cursor - 1 (Backspace).
    fn delete_before(&mut self) {
        if self.cursor == 0 || self.len == 0 { return; }
        // Shift bytes left
        for i in self.cursor..self.len {
            self.buffer[i - 1] = self.buffer[i];
        }
        self.len -= 1;
        self.cursor -= 1;
    }

    /// Delete the character at cursor (Delete).
    fn delete_at(&mut self) {
        if self.cursor >= self.len { return; }
        for i in self.cursor..self.len - 1 {
            self.buffer[i] = self.buffer[i + 1];
        }
        self.len -= 1;
    }

    /// Delete from cursor to beginning of line.
    fn delete_to_start(&mut self) {
        let n = self.cursor;
        for i in 0..self.len - self.cursor {
            self.buffer[i] = self.buffer[self.cursor + i];
        }
        self.len -= n;
        self.cursor = 0;
    }

    /// Delete from cursor to end of line.
    fn delete_to_end(&mut self) {
        self.len = self.cursor;
    }

    /// Delete word backward (until previous space or start).
    fn delete_word_back(&mut self) {
        if self.cursor == 0 { return; }
        let mut end = self.cursor;
        // Skip whitespace
        while end > 0 && self.buffer[end - 1] == b' ' { end -= 1; }
        // Skip word characters
        while end > 0 && self.buffer[end - 1] != b' ' { end -= 1; }
        let n = self.cursor - end;
        for i in 0..self.len - self.cursor {
            self.buffer[end + i] = self.buffer[self.cursor + i];
        }
        self.len -= n;
        self.cursor = end;
    }

    /// Find word boundary to the left.
    fn word_left(&mut self) {
        let mut pos = self.cursor;
        if pos == 0 { return; }
        pos -= 1;
        while pos > 0 && self.buffer[pos] == b' ' { pos -= 1; }
        while pos > 0 && self.buffer[pos - 1] != b' ' { pos -= 1; }
        self.cursor = pos;
    }

    /// Find word boundary to the right.
    fn word_right(&mut self) {
        let mut pos = self.cursor;
        if pos >= self.len { return; }
        while pos < self.len && self.buffer[pos] == b' ' { pos += 1; }
        while pos < self.len && self.buffer[pos] != b' ' { pos += 1; }
        self.cursor = pos;
    }

    /// Navigate history backward (up arrow).
    fn history_prev(&mut self) {
        // First press: save current line
        if self.history_idx.is_none() {
            self.saved_line = self.buffer;
            self.saved_len = self.len;
        }

        let next_idx = match self.history_idx {
            None => 0,
            Some(i) => i + 1,
        };

        if let Some((entry, _entry_len)) = self.history.get(next_idx) {
            // Copy to local to release borrow on self.history
            let mut entry_buf = [0u8; 256];
            let mut e_len = 0;
            for &b in entry.iter() {
                if e_len < 256 { entry_buf[e_len] = b; e_len += 1; }
            }
            self.set_line(&entry_buf[..e_len]);
            self.history_idx = Some(next_idx);
        }
    }

    /// Navigate history forward (down arrow).
    fn history_next(&mut self) {
        match self.history_idx {
            None => {} // Already at bottom
            Some(0) => {
                // Restore saved line
                self.buffer = self.saved_line;
                self.len = self.saved_len;
                self.cursor = self.saved_len;
                self.history_idx = None;
            }
            Some(i) => {
                let prev_idx = i - 1;
                if let Some((entry, _entry_len)) = self.history.get(prev_idx) {
                    let mut entry_buf = [0u8; 256];
                    let mut e_len = 0;
                    for &b in entry.iter() {
                        if e_len < 256 { entry_buf[e_len] = b; e_len += 1; }
                    }
                    self.set_line(&entry_buf[..e_len]);
                    self.history_idx = Some(prev_idx);
                } else {
                    // Fall back to saved line
                    self.buffer = self.saved_line;
                    self.len = self.saved_len;
                    self.cursor = self.saved_len;
                    self.history_idx = None;
                }
            }
        }
    }

    /// Attempt to complete the current word using the provided completer.
    pub fn complete(&mut self, completer: &Completer) -> bool {
        // Copy line to local to release borrow on self before mutable self operation
        let line_src = self.line();
        let mut line_buf = [0u8; 256];
        let mut lc_len = 0;
        for &b in line_src.iter() {
            if lc_len < 256 { line_buf[lc_len] = b; lc_len += 1; }
        }
        let cursor = self.cursor;
        if self.completion_count == 0 {
            // First Tab press — generate completions
            self.completions = [Completion {
                text: [0; 64],
                len: 0,
                kind: 0,
            }; 32];
            self.completion_count = completer.complete(&line_buf[..lc_len], cursor, &mut self.completions);
            self.completion_idx = 0;
            if self.completion_count == 0 { return false; }
        }

        if self.completion_count == 0 { return false; }

        // Apply the current completion
        let comp = &self.completions[self.completion_idx];
        // Find the start of the word being completed (use local copies)
        let word_start = completer.word_start(&line_buf[..lc_len], cursor);
        // Build new line = prefix + completion + suffix
        let prefix = &line_buf[..word_start];
        let suffix = &line_buf[cursor..];
        let mut new_line = [0u8; BUF_SIZE];
        let mut pos = 0;
        for &b in prefix { if pos < BUF_SIZE - 1 { new_line[pos] = b; pos += 1; } }
        for &b in &comp.text[..comp.len] { if pos < BUF_SIZE - 1 { new_line[pos] = b; pos += 1; } }
        // Add trailing space for commands, / for directories
        if comp.kind == 1 || comp.kind == 2 { // Command or directory
            if pos < BUF_SIZE - 1 { new_line[pos] = b' '; pos += 1; }
        }
        for &b in suffix { if pos < BUF_SIZE - 1 { new_line[pos] = b; pos += 1; } }
        self.buffer = new_line;
        self.len = pos;
        self.cursor = word_start + comp.len;
        if comp.kind == 1 || comp.kind == 2 { self.cursor += 1; }

        // Cycle to next completion
        self.completion_idx = (self.completion_idx + 1) % self.completion_count;
        true
    }

    /// Reset completion state (called when line is modified).
    fn reset_completion(&mut self) {
        self.completion_count = 0;
        self.completion_idx = 0;
    }

    /// Process a keyboard event. Returns the action the shell should take.
    ///
    /// `ch` is the ASCII byte from the keyboard (or 0 for special keys like arrows).
    /// `is_special` indicates if this is an extended scancode (arrow keys, etc.).
    pub fn handle_key(&mut self, ch: u8, is_special: bool, completer: Option<&Completer>) -> LineAction {
        // Any non-completion key resets completion state
        if ch != b'\t' || !is_special { self.reset_completion(); }

        // Special keys (arrow keys, etc.)
        if is_special {
            return match ch {
                0x48 => { // Up arrow
                    self.history_prev();
                    LineAction::Continue
                }
                0x50 => { // Down arrow
                    self.history_next();
                    LineAction::Continue
                }
                0x4B => { // Left arrow
                    if self.cursor > 0 { self.cursor -= 1; }
                    LineAction::Continue
                }
                0x4D => { // Right arrow
                    if self.cursor < self.len { self.cursor += 1; }
                    LineAction::Continue
                }
                0x47 => { // Home
                    self.cursor = 0;
                    LineAction::Continue
                }
                0x4F => { // End
                    self.cursor = self.len;
                    LineAction::Continue
                }
                0x53 => { // Delete
                    self.delete_at();
                    LineAction::Continue
                }
                _ => LineAction::Continue,
            };
        }

        // Ctrl-key combinations and regular keys
        match ch {
            b'\r' | b'\n' => {
                // Submit: save to history
                if self.len > 0 {
                    let line = &self.buffer[..self.len];
                    // Trim trailing spaces
                    let mut trimmed_len = self.len;
                    while trimmed_len > 0 && self.buffer[trimmed_len - 1] == b' ' {
                        trimmed_len -= 1;
                    }
                    self.history.push(&self.buffer[..trimmed_len]);
                }
                self.reset();
                LineAction::Submit
            }
            0x08 | 0x7F => { // Backspace
                self.delete_before();
                LineAction::Continue
            }
            b'\t' => { // Tab — autocomplete
                if let Some(c) = completer {
                    self.complete(c);
                }
                LineAction::Continue
            }
            0x01 => { // Ctrl+A — beginning of line
                self.cursor = 0;
                LineAction::Continue
            }
            0x02 => { // Ctrl+B — backward char
                if self.cursor > 0 { self.cursor -= 1; }
                LineAction::Continue
            }
            0x03 => { // Ctrl+C — interrupt
                self.reset();
                LineAction::Interrupt
            }
            0x04 => { // Ctrl+D — delete / EOF
                if self.len == 0 {
                    self.reset();
                    LineAction::Eof
                } else {
                    self.delete_at();
                    LineAction::Continue
                }
            }
            0x05 => { // Ctrl+E — end of line
                self.cursor = self.len;
                LineAction::Continue
            }
            0x06 => { // Ctrl+F — forward char
                if self.cursor < self.len { self.cursor += 1; }
                LineAction::Continue
            }
            0x08 => { // Ctrl+H — backspace
                self.delete_before();
                LineAction::Continue
            }
            0x09 => { // Ctrl+I — tab (already handled above, but keep for safety)
                LineAction::Continue
            }
            0x0B => { // Ctrl+K — kill to end of line
                self.delete_to_end();
                LineAction::Continue
            }
            0x0C => { // Ctrl+L — clear screen
                LineAction::Clear
            }
            0x0E => { // Ctrl+N — next history
                self.history_next();
                LineAction::Continue
            }
            0x0F => { // Ctrl+O — (not used, just continue)
                LineAction::Continue
            }
            0x10 => { // Ctrl+P — previous history
                self.history_prev();
                LineAction::Continue
            }
            0x15 => { // Ctrl+U — kill to start of line
                self.delete_to_start();
                LineAction::Continue
            }
            0x16 => { // Ctrl+V — (not used)
                LineAction::Continue
            }
            0x17 => { // Ctrl+W — delete word backward
                self.delete_word_back();
                LineAction::Continue
            }
            0x1B => { // Escape
                LineAction::Continue
            }
            c if c >= 0x20 && c <= 0x7E => { // Printable ASCII
                self.insert(c);
                LineAction::Continue
            }
            _ => LineAction::Continue,
        }
    }

    /// Render the prompt + line content into the terminal.
    /// Returns the length of the prompt for cursor positioning.
    pub fn render_into(&self, terminal: &mut super::terminal::TerminalWidget, prompt: &[u8], prompt_fg: u8) -> usize {
        // Write prompt
        terminal.write_bytes(prompt, prompt_fg);

        // Write buffer with syntax highlighting
        let line = self.line();
        let mut i = 0;
        while i < line.len() {
            let ch = line[i];
            // Simple syntax highlighting for commands
            let fg = if i == 0 && ch != b' ' {
                0x0A // First word = command → green
            } else if ch >= 0x20 {
                0x07 // Normal text → light grey
            } else {
                0x08 // Control chars → dark grey
            };
            terminal.write_byte(ch, fg);
            i += 1;
        }
        prompt.len()
    }

    /// Get the current buffer line (trimmed) as bytes.
    pub fn line_trimmed(&self) -> &[u8] {
        let line = self.line();
        let mut end = line.len();
        while end > 0 && line[end - 1] == b' ' { end -= 1; }
        &line[..end]
    }
}
