//! Git UI — Simulated git integration for the ANKH kernel shell
//!
//! Provides git status display, log viewer, diff viewer, and branch info.
//! Since this is a bare-metal kernel, git data is simulated from RAMFS state.

use crate::kernel::gpu::buffer::{Buffer, Cell};
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::layout::Rect;
use crate::kernel::gpu::theme::{self, Theme};

// ── Constants ────────────────────────────────────────────────

const MAX_FILES: usize = 16;
const MAX_FILE_NAME: usize = 64;
const MAX_LOG_ENTRIES: usize = 8;
const MAX_COMMIT_MSG: usize = 128;
const MAX_BRANCH_NAME: usize = 32;

// ── File Status ──────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FileStatus {
    Modified,
    Added,
    Deleted,
    Renamed,
    Untracked,
}

impl FileStatus {
    pub fn symbol(&self) -> char {
        match self {
            FileStatus::Modified => 'M',
            FileStatus::Added => 'A',
            FileStatus::Deleted => 'D',
            FileStatus::Renamed => 'R',
            FileStatus::Untracked => '?',
        }
    }

    pub fn color(&self, theme: &Theme) -> Color {
        match self {
            FileStatus::Modified => theme.warning,
            FileStatus::Added => theme.success,
            FileStatus::Deleted => theme.error,
            FileStatus::Renamed => theme.info,
            FileStatus::Untracked => theme.muted_foreground,
        }
    }
}

#[derive(Clone, Copy)]
pub struct GitFile {
    pub name: [u8; MAX_FILE_NAME],
    pub name_len: usize,
    pub status: FileStatus,
    pub staged: bool,
}

impl GitFile {
    pub fn new(name: &str, status: FileStatus, staged: bool) -> Self {
        let bytes = name.as_bytes();
        let len = if bytes.len() < MAX_FILE_NAME { bytes.len() } else { MAX_FILE_NAME - 1 };
        let mut buf = [0u8; MAX_FILE_NAME];
        let mut i = 0;
        while i < len { buf[i] = bytes[i]; i += 1; }
        GitFile { name: buf, name_len: len, status, staged }
    }

    pub fn name_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.name[..self.name_len]) }
    }
}

// ── Commit Entry ─────────────────────────────────────────────

#[derive(Clone, Copy)]
pub struct CommitEntry {
    pub hash: [u8; 8],
    pub message: [u8; MAX_COMMIT_MSG],
    pub message_len: usize,
    pub author: [u8; 32],
    pub author_len: usize,
    pub timestamp: u64,
    pub files_changed: u32,
}

impl CommitEntry {
    pub fn new(hash: &str, message: &str, author: &str, files_changed: u32, timestamp: u64) -> Self {
        let hash_bytes = hash.as_bytes();
        let mut h = [0u8; 8];
        let hlen = if hash_bytes.len() < 8 { hash_bytes.len() } else { 8 };
        let mut i = 0;
        while i < hlen { h[i] = hash_bytes[i]; i += 1; }

        let msg_bytes = message.as_bytes();
        let mut msg = [0u8; MAX_COMMIT_MSG];
        let mlen = if msg_bytes.len() < MAX_COMMIT_MSG { msg_bytes.len() } else { MAX_COMMIT_MSG - 1 };
        i = 0;
        while i < mlen { msg[i] = msg_bytes[i]; i += 1; }

        let auth_bytes = author.as_bytes();
        let mut auth = [0u8; 32];
        let alen = if auth_bytes.len() < 32 { auth_bytes.len() } else { 31 };
        i = 0;
        while i < alen { auth[i] = auth_bytes[i]; i += 1; }

        CommitEntry {
            hash: h, message: msg, message_len: mlen,
            author: auth, author_len: alen,
            timestamp, files_changed,
        }
    }

    pub fn hash_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.hash[..8]) }
    }

    pub fn message_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.message[..self.message_len]) }
    }

    pub fn author_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.author[..self.author_len]) }
    }
}

// ── Git State ────────────────────────────────────────────────

pub struct GitState {
    pub branch: [u8; MAX_BRANCH_NAME],
    pub branch_len: usize,
    pub files: [Option<GitFile>; MAX_FILES],
    pub file_count: usize,
    pub commits: [Option<CommitEntry>; MAX_LOG_ENTRIES],
    pub commit_count: usize,
    pub ahead: u32,
    pub behind: u32,
    pub dirty: bool,
    pub view_mode: GitViewMode,
    pub selected: usize,
    pub scroll: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GitViewMode {
    Status,
    Log,
    Diff,
    Branch,
}

impl GitState {
    /// In-place initialization — avoids allocating on the stack.
    pub fn init(state: &mut GitState) {
        state.branch = [0u8; MAX_BRANCH_NAME];
        state.branch_len = 0;
        let mut i = 0;
        while i < MAX_FILES { state.files[i] = None; i += 1; }
        state.file_count = 0;
        i = 0;
        while i < MAX_LOG_ENTRIES { state.commits[i] = None; i += 1; }
        state.commit_count = 0;
        state.ahead = 0;
        state.behind = 0;
        state.dirty = false;
        state.view_mode = GitViewMode::Status;
        state.selected = 0;
        state.scroll = 0;
        let b = b"main";
        state.branch[..b.len()].copy_from_slice(b);
        state.branch_len = b.len();
    }

    /// Kept for compatibility — prefer init() to avoid stack overflow.
    pub fn new() -> Self {
        let mut state = GitState {
            branch: [0u8; MAX_BRANCH_NAME],
            branch_len: 0,
            files: [const { None }; MAX_FILES],
            file_count: 0,
            commits: [const { None }; MAX_LOG_ENTRIES],
            commit_count: 0,
            ahead: 0,
            behind: 0,
            dirty: false,
            view_mode: GitViewMode::Status,
            selected: 0,
            scroll: 0,
        };
        let b = b"main";
        state.branch[..b.len()].copy_from_slice(b);
        state.branch_len = b.len();
        state
    }

    pub fn branch_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.branch[..self.branch_len]) }
    }

    pub fn set_branch(&mut self, name: &str) {
        let bytes = name.as_bytes();
        let len = if bytes.len() < MAX_BRANCH_NAME { bytes.len() } else { MAX_BRANCH_NAME - 1 };
        self.branch[..len].copy_from_slice(&bytes[..len]);
        self.branch_len = len;
    }

    pub fn add_file(&mut self, name: &str, status: FileStatus, staged: bool) -> bool {
        if self.file_count >= MAX_FILES { return false; }
        self.files[self.file_count] = Some(GitFile::new(name, status, staged));
        self.file_count += 1;
        self.dirty = true;
        true
    }

    pub fn clear_files(&mut self) {
        self.files = [const { None }; MAX_FILES];
        self.file_count = 0;
    }

    pub fn add_commit(&mut self, hash: &str, message: &str, author: &str, files_changed: u32, timestamp: u64) -> bool {
        if self.commit_count >= MAX_LOG_ENTRIES { return false; }
        self.commits[self.commit_count] = Some(CommitEntry::new(hash, message, author, files_changed, timestamp));
        self.commit_count += 1;
        true
    }

    pub fn stage_all(&mut self) {
        for i in 0..self.file_count {
            if let Some(ref mut f) = self.files[i] {
                f.staged = true;
            }
        }
    }

    pub fn unstage_all(&mut self) {
        for i in 0..self.file_count {
            if let Some(ref mut f) = self.files[i] {
                f.staged = false;
            }
        }
    }

    pub fn stage_file(&mut self, idx: usize) -> bool {
        if idx < self.file_count {
            if let Some(ref mut f) = self.files[idx] {
                f.staged = true;
                return true;
            }
        }
        false
    }

    pub fn unstage_file(&mut self, idx: usize) -> bool {
        if idx < self.file_count {
            if let Some(ref mut f) = self.files[idx] {
                f.staged = false;
                return true;
            }
        }
        false
    }

    pub fn commit(&mut self, message: &str) -> bool {
        if self.file_count == 0 { return false; }

        // Generate a fake hash
        let tick = crate::kernel::time::get_ticks();
        let mut hash_buf = [0u8; 8];
        let mut v = tick;
        for i in 0..8 {
            hash_buf[i] = b'a' + ((v & 0xF) as u8);
            v >>= 4;
            if v == 0 { v = tick.wrapping_add(7); }
        }
        let hash = unsafe { core::str::from_utf8_unchecked(&hash_buf) };

        let staged_count = self.file_count as u32;
        self.add_commit(hash, message, "root", staged_count, tick);

        // Clear working tree
        self.clear_files();
        self.dirty = false;
        true
    }

    pub fn switch_branch(&mut self, name: &str) {
        self.set_branch(name);
        self.clear_files();
        self.dirty = false;
    }
}

// ── Git UI Widget ────────────────────────────────────────────

pub struct GitUi {
    pub active: bool,
    pub state: GitState,
}

impl GitUi {
    /// In-place initialization
    pub fn init(git: &mut GitUi) {
        git.active = false;
        git.state.branch_len = 4;
    }

    pub fn new() -> Self {
        GitUi {
            active: false,
            state: GitState::new(),
        }
    }

    pub fn open(&mut self) {
        self.active = true;
        self.state.view_mode = GitViewMode::Status;
        self.state.selected = 0;
        self.state.scroll = 0;
        self.populate_demo_data();
    }

    pub fn close(&mut self) {
        self.active = false;
    }

    fn populate_demo_data(&mut self) {
        if self.state.file_count > 0 { return; }

        // Demo files
        self.state.add_file("src/main.rs", FileStatus::Modified, true);
        self.state.add_file("src/kernel/mod.rs", FileStatus::Modified, false);
        self.state.add_file("src/gpu/new_widget.rs", FileStatus::Added, false);
        self.state.add_file("docs/README.md", FileStatus::Modified, true);
        self.state.add_file("old_file.rs", FileStatus::Deleted, true);
        self.state.add_file("src/kernel/ai_chat.rs", FileStatus::Modified, false);

        // Demo commits
        let tick = crate::kernel::time::get_ticks();
        self.state.add_commit("a1b2c3d4", "feat: add AI chat panel with streaming", "root", 3, tick - 1000);
        self.state.add_commit("e5f6a7b8", "feat: expand theme system to 10 themes", "root", 2, tick - 2000);
        self.state.add_commit("c9d0e1f2", "feat: add settings panel modal", "root", 4, tick - 3000);
        self.state.add_commit("a3b4c5d6", "fix: resolve delimiter issues in shell_app", "root", 1, tick - 4000);
        self.state.add_commit("e7f8a9b0", "feat: implement Phase 3 AI tools integration", "root", 6, tick - 5000);

        self.state.ahead = 2;
    }

    pub fn handle_key(&mut self, ch: u8) -> GitAction {
        match ch {
            0x1B => { // Escape
                self.close();
                GitAction::Close
            }
            b'1' => {
                self.state.view_mode = GitViewMode::Status;
                self.state.selected = 0;
                self.state.scroll = 0;
                GitAction::Redraw
            }
            b'2' => {
                self.state.view_mode = GitViewMode::Log;
                self.state.selected = 0;
                self.state.scroll = 0;
                GitAction::Redraw
            }
            b'3' => {
                self.state.view_mode = GitViewMode::Diff;
                self.state.selected = 0;
                self.state.scroll = 0;
                GitAction::Redraw
            }
            b'4' => {
                self.state.view_mode = GitViewMode::Branch;
                self.state.selected = 0;
                self.state.scroll = 0;
                GitAction::Redraw
            }
            0x41 => { // Up
                if self.state.selected > 0 {
                    self.state.selected -= 1;
                    GitAction::Redraw
                } else {
                    GitAction::None
                }
            }
            0x42 => { // Down
                let max = match self.state.view_mode {
                    GitViewMode::Status => self.state.file_count,
                    GitViewMode::Log => self.state.commit_count,
                    _ => 0,
                };
                if max > 0 && self.state.selected < max - 1 {
                    self.state.selected += 1;
                    GitAction::Redraw
                } else {
                    GitAction::None
                }
            }
            b's' | b'S' => {
                // Stage selected file
                if self.state.view_mode == GitViewMode::Status {
                    self.state.stage_file(self.state.selected);
                    GitAction::Redraw
                } else {
                    GitAction::None
                }
            }
            b'u' | b'U' => {
                // Unstage selected file
                if self.state.view_mode == GitViewMode::Status {
                    self.state.unstage_file(self.state.selected);
                    GitAction::Redraw
                } else {
                    GitAction::None
                }
            }
            b'a' => {
                // Stage all
                self.state.stage_all();
                GitAction::Redraw
            }
            b'r' => {
                // Unstage all
                self.state.unstage_all();
                GitAction::Redraw
            }
            _ => GitAction::None,
        }
    }

    pub fn render(&self, buffer: &mut Buffer, area: Rect, theme: &Theme) {
        let w = area.w;
        let h = area.h;
        if w < 10 || h < 5 { return; }

        // Dim background
        for y in area.y..area.y + area.h {
            for x in area.x..area.x + area.w {
                let cell = buffer.get_cell(x, y);
                buffer.set_cell(x, y, Cell::new(cell.ch, theme::ansi_color(theme, 0x08), cell.bg));
            }
        }

        // Modal box
        let mw = if w - 2 < 60 { w - 2 } else { 60 };
        let mh = if h - 2 < 22 { h - 2 } else { 22 };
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

        // Title with branch
        let title = " GIT ";
        let tx = mx + 2;
        buffer.set_str(tx, my, title, theme.accent, bg);
        let branch = self.state.branch_str();
        let bx = tx + title.len() + 1;
        if bx + branch.len() < mx + mw - 1 {
            buffer.set_cell(bx - 1, my, Cell::new(b'(', theme.muted_foreground, bg));
            buffer.set_str(bx, my, branch, theme.success, bg);
            buffer.set_cell(bx + branch.len(), my, Cell::new(b')', theme.muted_foreground, bg));
        }

        // Ahead/behind indicator
        if self.state.ahead > 0 || self.state.behind > 0 {
            let indicator_y = my;
            let ix = mx + mw - 8;
            if self.state.ahead > 0 && ix + 3 < mx + mw {
                buffer.set_str(ix, indicator_y, " ^ ", theme.success, bg);
            }
        }

        // Tab bar
        let tab_y = my + 2;
        let tabs: [(&str, GitViewMode); 4] = [
            ("Status", GitViewMode::Status),
            ("Log", GitViewMode::Log),
            ("Diff", GitViewMode::Diff),
            ("Branch", GitViewMode::Branch),
        ];
        let mut tab_x = mx + 2;
        for (name, mode) in tabs.iter() {
            let is_active = self.state.view_mode == *mode;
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

        match self.state.view_mode {
            GitViewMode::Status => self.render_status(buffer, mx + 1, content_y, mw - 2, content_h, theme),
            GitViewMode::Log => self.render_log(buffer, mx + 1, content_y, mw - 2, content_h, theme),
            GitViewMode::Diff => self.render_diff(buffer, mx + 1, content_y, mw - 2, content_h, theme),
            GitViewMode::Branch => self.render_branch(buffer, mx + 1, content_y, mw - 2, content_h, theme),
        }

        // Footer
        if my + mh - 2 >= area.y && my + mh - 2 < area.y + area.h {
            let hint = b"1-4:View  Up/Down:Move  s:Stage u:Unstage a:All r:Reset  Esc:Close";
            let hx = mx + 1;
            for (i, &b) in hint.iter().enumerate() {
                if i >= mw - 2 { break; }
                if hx + i < area.x + area.w {
                    buffer.set_cell(hx + i, my + mh - 2, Cell::new(b, theme.muted_foreground, bg));
                }
            }
        }
    }

    fn render_status(&self, buffer: &mut Buffer, x: usize, y: usize, w: usize, h: usize, theme: &Theme) {
        let bg = theme.popover;

        if self.state.file_count == 0 {
            let msg = b"No changes";
            if msg.len() < w {
                for (i, &b) in msg.iter().enumerate() {
                    if x + i < buffer.width {
                        buffer.set_cell(x + i, y, Cell::new(b, theme.muted_foreground, bg));
                    }
                }
            }
            return;
        }

        // Header
        let header = b"Staged:";
        for (i, &b) in header.iter().enumerate() {
            if x + i < buffer.width {
                buffer.set_cell(x + i, y, Cell::new(b, theme.success, bg));
            }
        }

        let mut row = y + 1;
        for i in 0..self.state.file_count {
            if row >= y + h { break; }
            if let Some(ref file) = self.state.files[i] {
                if !file.staged { continue; }
                let is_sel = i == self.state.selected;

                if is_sel {
                    for dx in 0..w {
                        if x + dx < buffer.width {
                            buffer.set_cell(x + dx, row, Cell::new(b' ', theme.foreground, theme.secondary));
                        }
                    }
                }

                // Status symbol
                let sym = file.status.symbol();
                let sym_color = file.status.color(theme);
                let sym_bg = if is_sel { theme.secondary } else { bg };
                if x < buffer.width {
                    buffer.set_cell(x, row, Cell::new(sym as u8, sym_color, sym_bg));
                }

                // Filename
                let name = file.name_str();
                for (j, &b) in name.as_bytes().iter().enumerate() {
                    if x + 2 + j >= x + w { break; }
                    if x + 2 + j < buffer.width {
                        buffer.set_cell(x + 2 + j, row, Cell::new(b, theme.foreground, sym_bg));
                    }
                }
                row += 1;
            }
        }

        // Unstaged header
        row += 1;
        if row >= y + h { return; }
        let header2 = b"Unstaged:";
        for (i, &b) in header2.iter().enumerate() {
            if x + i < buffer.width {
                buffer.set_cell(x + i, row, Cell::new(b, theme.warning, bg));
            }
        }
        row += 1;

        for i in 0..self.state.file_count {
            if row >= y + h { break; }
            if let Some(ref file) = self.state.files[i] {
                if file.staged { continue; }
                let is_sel = i == self.state.selected;

                if is_sel {
                    for dx in 0..w {
                        if x + dx < buffer.width {
                            buffer.set_cell(x + dx, row, Cell::new(b' ', theme.foreground, theme.secondary));
                        }
                    }
                }

                let sym = file.status.symbol();
                let sym_color = file.status.color(theme);
                let sym_bg = if is_sel { theme.secondary } else { bg };
                if x < buffer.width {
                    buffer.set_cell(x, row, Cell::new(sym as u8, sym_color, sym_bg));
                }

                let name = file.name_str();
                for (j, &b) in name.as_bytes().iter().enumerate() {
                    if x + 2 + j >= x + w { break; }
                    if x + 2 + j < buffer.width {
                        buffer.set_cell(x + 2 + j, row, Cell::new(b, theme.foreground, sym_bg));
                    }
                }
                row += 1;
            }
        }
    }

    fn render_log(&self, buffer: &mut Buffer, x: usize, y: usize, w: usize, h: usize, theme: &Theme) {
        let bg = theme.popover;

        if self.state.commit_count == 0 {
            let msg = b"No commits yet";
            for (i, &b) in msg.iter().enumerate() {
                if i >= w { break; }
                if x + i < buffer.width {
                    buffer.set_cell(x + i, y, Cell::new(b, theme.muted_foreground, bg));
                }
            }
            return;
        }

        for i in 0..h.min(self.state.commit_count) {
            if let Some(ref commit) = self.state.commits[i] {
                let row = y + i;
                let is_sel = i == self.state.selected;
                let row_bg = if is_sel { theme.secondary } else { bg };

                if is_sel {
                    for dx in 0..w {
                        if x + dx < buffer.width {
                            buffer.set_cell(x + dx, row, Cell::new(b' ', theme.foreground, theme.secondary));
                        }
                    }
                }

                // Graph line
                if x < buffer.width {
                    let graph_ch = if i == 0 { b'*' } else { b'|' };
                    buffer.set_cell(x, row, Cell::new(graph_ch, theme.muted_foreground, row_bg));
                }

                // Hash
                let hash = commit.hash_str();
                for (j, &b) in hash.as_bytes().iter().enumerate() {
                    if x + 2 + j >= x + w { break; }
                    if x + 2 + j < buffer.width {
                        buffer.set_cell(x + 2 + j, row, Cell::new(b, theme.warning, row_bg));
                    }
                }

                // Message
                let msg = commit.message_str();
                let msg_x = x + 11;
                for (j, &b) in msg.as_bytes().iter().enumerate() {
                    if msg_x + j >= x + w { break; }
                    if msg_x + j < buffer.width {
                        buffer.set_cell(msg_x + j, row, Cell::new(b, theme.foreground, row_bg));
                    }
                }
            }
        }
    }

    fn render_diff(&self, buffer: &mut Buffer, x: usize, y: usize, w: usize, h: usize, theme: &Theme) {
        let bg = theme.popover;

        // Show diff for selected file
        if self.state.file_count == 0 || self.state.selected >= self.state.file_count {
            let msg = b"Select a file in Status view";
            for (i, &b) in msg.iter().enumerate() {
                if i >= w { break; }
                if x + i < buffer.width {
                    buffer.set_cell(x + i, y, Cell::new(b, theme.muted_foreground, bg));
                }
            }
            return;
        }

        if let Some(ref file) = self.state.files[self.state.selected] {
            // File header
            let name = file.name_str();
            let header_color = file.status.color(theme);
            for (j, &b) in name.as_bytes().iter().enumerate() {
                if x + j >= x + w { break; }
                if x + j < buffer.width {
                    buffer.set_cell(x + j, y, Cell::new(b, header_color, bg));
                }
            }

            // Simulated diff lines
            let diff_lines: [&str; 6] = [
                "@@ -10,6 +10,8 @@",
                " struct Widget {",
                "-    old_field: u32,",
                "+    new_field: u32,",
                "+    extra: bool,",
                " }",
            ];

            for (i, line) in diff_lines.iter().enumerate() {
                if i + 2 >= h { break; }
                let row = y + 2 + i;
                let line_bytes = line.as_bytes();
                let color = if line_bytes.first() == Some(&b'-') {
                    theme.error
                } else if line_bytes.first() == Some(&b'+') {
                    theme.success
                } else if line.starts_with("@@") {
                    theme.info
                } else {
                    theme.foreground
                };

                for (j, &b) in line_bytes.iter().enumerate() {
                    if j >= w { break; }
                    if x + j < buffer.width {
                        buffer.set_cell(x + j, row, Cell::new(b, color, bg));
                    }
                }
            }
        }
    }

    fn render_branch(&self, buffer: &mut Buffer, x: usize, y: usize, w: usize, h: usize, theme: &Theme) {
        let bg = theme.popover;
        let branch = self.state.branch_str();

        // Current branch
        let label = b"Current branch: ";
        for (i, &b) in label.iter().enumerate() {
            if x + i >= x + w { break; }
            if x + i < buffer.width {
                buffer.set_cell(x + i, y, Cell::new(b, theme.muted_foreground, bg));
            }
        }
        let lx = x + label.len();
        for (j, &b) in branch.as_bytes().iter().enumerate() {
            if lx + j >= x + w { break; }
            if lx + j < buffer.width {
                buffer.set_cell(lx + j, y, Cell::new(b, theme.success, bg));
            }
        }

        // Ahead/behind
        if self.state.ahead > 0 || self.state.behind > 0 {
            let row = y + 2;
            if self.state.ahead > 0 {
                let ahead_msg = b"  ahead of remote: ";
                for (i, &b) in ahead_msg.iter().enumerate() {
                    if x + i < buffer.width {
                        buffer.set_cell(x + i, row, Cell::new(b, theme.muted_foreground, bg));
                    }
                }
                let num = self.state.ahead;
                let mut num_buf = [0u8; 4];
                let num_str = u32_to_str(num, &mut num_buf);
                for (j, b) in num_str.iter().enumerate() {
                    if x + ahead_msg.len() + j < buffer.width {
                        buffer.set_cell(x + ahead_msg.len() + j, row, Cell::new(*b, theme.success, bg));
                    }
                }
            }
        }

        // Available branches
        let row = y + 4;
        let branches_header = b"Branches:";
        for (i, &b) in branches_header.iter().enumerate() {
            if x + i < buffer.width {
                buffer.set_cell(x + i, row, Cell::new(b, theme.warning, bg));
            }
        }

        let branches: [&str; 4] = ["main", "develop", "feature/ai-chat", "feature/themes"];
        for (i, &name) in branches.iter().enumerate() {
            if row + 1 + i >= y + h { break; }
            let brow = row + 1 + i;
            let is_current = name == branch;
            let prefix = if is_current { "* " } else { "  " };
            let prefix_bytes = prefix.as_bytes();
            for (j, &b) in prefix_bytes.iter().enumerate() {
                if x + j < buffer.width {
                    let c = if is_current { theme.success } else { theme.muted_foreground };
                    buffer.set_cell(x + j, brow, Cell::new(b, c, bg));
                }
            }
            let name_bytes = name.as_bytes();
            for (j, &b) in name_bytes.iter().enumerate() {
                if x + 2 + j >= x + w { break; }
                if x + 2 + j < buffer.width {
                    let c = if is_current { theme.success } else { theme.foreground };
                    buffer.set_cell(x + 2 + j, brow, Cell::new(b, c, bg));
                }
            }
        }
    }
}

fn u32_to_str(n: u32, buf: &mut [u8]) -> &[u8] {
    if n == 0 { buf[0] = b'0'; return &buf[..1]; }
    let mut tmp = [0u8; 10];
    let mut pos = 10;
    let mut v = n;
    while v > 0 { pos -= 1; tmp[pos] = b'0' + (v % 10) as u8; v /= 10; }
    let len = 10 - pos;
    buf[..len].copy_from_slice(&tmp[pos..]);
    &buf[..len]
}

// ── Actions ──────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GitAction {
    None,
    Redraw,
    Close,
}

pub fn init() {
    crate::kernel::io::early_print("[GPU_GIT] Git UI initialized\n");
}
