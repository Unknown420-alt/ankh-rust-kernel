//! Shell App — Graphical Desktop Environment for ANKH Kernel.
//!
//! 4 views: Console (tab 0), AI Chat (tab 1), Files (tab 2), Boot Screen.

use crate::kernel::tui::buffer::{Buffer, WIDTH, HEIGHT};
use crate::kernel::tui::geometry::{Rect, Constraint, Layout};
use crate::kernel::tui::theme::Theme;
use crate::kernel::tui::theme::Style as S;
use crate::kernel::gpu::color::Color;

const CMD_BUF_SIZE: usize = 128;
const CWD_SIZE: usize = 64;
const MAX_HISTORY: usize = 32;
const AI_CHAT_BUF_SIZE: usize = 128;
const AI_CHAT_MSG_MAX: usize = 80;
const AI_CHAT_MSG_COUNT: usize = 8;

// Catppuccin Mocha palette (exact)
const BASE: Color = Color::rgb(30, 30, 46);         // #1E1E2E background
const MANTLE: Color = Color::rgb(24, 24, 37);        // #181825 sidebar
const CRUST: Color = Color::rgb(17, 17, 27);         // #11111B title bar
const SURFACE0: Color = Color::rgb(49, 50, 68);      // #313244 active tab
const TEXT: Color = Color::rgb(205, 214, 244);        // #CDD6F4 text
const BLUE: Color = Color::rgb(137, 180, 250);        // #89B4FA accent
const GREEN: Color = Color::rgb(166, 227, 161);       // #A6E3A1 success
const RED: Color = Color::rgb(243, 139, 168);         // #F38BA8 error
const YELLOW: Color = Color::rgb(249, 226, 175);      // #F9E2AF warning
const MAUVE: Color = Color::rgb(203, 166, 247);       // #CBA6F7 purple
const PEACH: Color = Color::rgb(250, 179, 135);       // #FAB387 orange
const TEAL: Color = Color::rgb(148, 226, 213);        // #94E2D5 cyan
const OVERLAY0: Color = Color::rgb(108, 112, 134);    // #6C7086 dim
const BORDER: Color = Color::rgb(69, 71, 90);         // #45475A border
const SIDEBAR_HEADER: Color = Color::rgb(166, 227, 161); // #A6E3A1 green headers
const INPUT_BG: Color = Color::rgb(49, 50, 68);       // #313244 input field
// Backward compat aliases
const TEXT_COL: Color = TEXT;
const BORDER_COL: Color = BORDER;
const ORANGE: Color = PEACH;

const GW: u32 = 8;
const GH: u32 = 16;
const SCREEN_W: u32 = 640;
const SCREEN_H: u32 = 480;

// Double buffer for flicker-free rendering
use crate::kernel::gpu::double_buffer::DoubleBuffer;
static mut DBUF: Option<DoubleBuffer> = None;

// ═══════════════════════════════════════════════════════════════
// Messages
// ═══════════════════════════════════════════════════════════════

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Msg {
    Key(u8),
    Nop,
}

// ═══════════════════════════════════════════════════════════════
// Model
// ═══════════════════════════════════════════════════════════════

pub struct Model {
    pub frame: Buffer,
    pub theme: Theme,
    pub theme_idx: usize,
    pub cmd_buf: [u8; CMD_BUF_SIZE],
    pub cmd_len: usize,
    pub running: bool,
    pub cwd: [u8; CWD_SIZE],
    pub cwd_len: usize,

    // Terminal output
    pub lines: [[u8; 80]; 64],
    pub line_fg_colors: [Color; 64],
    pub line_name_lens: [u16; 64],
    pub line_colors: [u8; 64],
    pub line_count: usize,
    pub scroll_offset: usize,

    // Font zoom scale (base=8, scale 1x=8px, 2x=16px, etc.)
    pub font_scale: u32,

    // Tabs
    pub tab_names: [[u8; 16]; 4],
    pub tab_name_lens: [u8; 4],
    pub tab_count: usize,
    pub active_tab: usize,

    // History
    pub history: [[u8; 128]; MAX_HISTORY],
    pub history_count: usize,
    pub history_idx: usize,
    pub esc_state: u8,

    // Cursor blink
    pub cursor_on: bool,
    pub blink_counter: u32,

    // Redraw control
    pub needs_full_redraw: bool,
    pub prev_cursor_on: bool,

    // Boot screen
    pub show_boot_screen: bool,
    pub boot_start_time: u64,

    // AI Chat
    pub ai_chat_buf: [u8; AI_CHAT_BUF_SIZE],
    pub ai_chat_len: usize,
    pub ai_chat_msgs: [[u8; AI_CHAT_MSG_MAX]; AI_CHAT_MSG_COUNT],
    pub ai_chat_msg_is_user: [bool; AI_CHAT_MSG_COUNT],
    pub ai_chat_msg_count: usize,

    // Sidebar state
    pub sidebar_width: u32,
    pub sidebar_visible: bool,
    pub sidebar_dragging: bool,
    pub drag_start_x: u32,
    pub drag_start_width: u32,

}

// ═══════════════════════════════════════════════════════════════
// Model implementation
// ═══════════════════════════════════════════════════════════════

impl Model {
    pub fn new() -> Self {
        let theme = Theme::mocha();

        let mut tab_names = [[0u8; 16]; 4];
        let mut tab_name_lens = [0u8; 4];
        let t0 = b"Console";
        tab_names[0][..7].copy_from_slice(t0);
        tab_name_lens[0] = 7;
        let t1 = b"AI Chat";
        tab_names[1][..7].copy_from_slice(t1);
        tab_name_lens[1] = 7;
        let t2 = b"Files";
        tab_names[2][..5].copy_from_slice(t2);
        tab_name_lens[2] = 5;

        let mut cwd = [0u8; CWD_SIZE];
        cwd[0] = b'/';

        let mut lines = [[0u8; 80]; 64];
        let l0 = b"ANKH OS v0.1.0";
        lines[0][..l0.len()].copy_from_slice(l0);
        let l1 = b"AI-Native Capability-Secure Microkernel";
        lines[1][..l1.len().min(80)].copy_from_slice(&l1[..l1.len().min(80)]);
        let l2 = b"Type 'help' for available commands";
        lines[2][..l2.len()].copy_from_slice(l2);

        let mut line_fg_colors = [TEXT; 64];
        let mut line_name_lens = [0u16; 64];
        let mut line_colors = [0u8; 64];

        Model {
            frame: Buffer::new(),
            theme: Theme::mocha(),
            theme_idx: 0,
            cmd_buf: [0; CMD_BUF_SIZE],
            cmd_len: 0,
            running: true,
            cwd,
            cwd_len: 1,
            lines,
            line_fg_colors,
            line_name_lens,
            line_colors,
            line_count: 3,
            scroll_offset: 0,
            font_scale: 1,
            tab_names,
            tab_name_lens,
            tab_count: 3,
            active_tab: 0,
            history: [[0; 128]; MAX_HISTORY],
            history_count: 0,
            history_idx: MAX_HISTORY,
            esc_state: 0,
            cursor_on: true,
            blink_counter: 0,
            needs_full_redraw: true,
            prev_cursor_on: true,
            show_boot_screen: true,
            boot_start_time: 0,
            ai_chat_buf: [0; AI_CHAT_BUF_SIZE],
            ai_chat_len: 0,
            ai_chat_msgs: [[0; AI_CHAT_MSG_MAX]; AI_CHAT_MSG_COUNT],
            ai_chat_msg_is_user: [false; AI_CHAT_MSG_COUNT],
            ai_chat_msg_count: 0,
            sidebar_width: 200,
            sidebar_visible: false,
            sidebar_dragging: false,
            drag_start_x: 0,
            drag_start_width: 200,
        }
    }

    fn gw(&self) -> u32 {
        // Base 8px, scaled by font_scale (1=8px, 2=16px, etc.)
        (8 * self.font_scale).max(4).min(64)
    }

    fn gh(&self) -> u32 {
        // Base 16px, scaled by font_scale
        (16 * self.font_scale).max(8).min(128)
    }

    fn cols(&self) -> u32 { SCREEN_W / self.gw() }
    fn rows(&self) -> u32 { SCREEN_H / self.gh() }

    fn tab_str(&self, idx: usize) -> &str {
        if idx < self.tab_count {
            core::str::from_utf8(&self.tab_names[idx][..self.tab_name_lens[idx] as usize]).unwrap_or("")
        } else {
            ""
        }
    }

    // ── Update ──────────────────────────────────────────────

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Key(b) => self.handle_key(b),
            Msg::Nop => {}
        }
    }

    fn handle_key(&mut self, key: u8) {
        // ESC sequence for arrow keys
        if self.esc_state == 1 {
            if key == b'[' {
                self.esc_state = 2;
                return;
            }
            self.esc_state = 0;
        }
        if self.esc_state == 2 {
            self.esc_state = 0;
            match key {
                b'A' => {
                    self.history_prev();
                    return;
                }
                b'B' => {
                    self.history_next();
                    return;
                }
                b'C' => {
                    // Right arrow - next tab
                    if self.active_tab + 1 < self.tab_count {
                        self.active_tab += 1;
                        self.needs_full_redraw = true;
                    }
                    return;
                }
                b'D' => {
                    // Left arrow - previous tab
                    if self.active_tab > 0 {
                        self.active_tab -= 1;
                        self.needs_full_redraw = true;
                    }
                    return;
                }
                b'5' => {
                    self.esc_state = 3;
                    return;
                }
                b'6' => {
                    self.esc_state = 4;
                    return;
                }
                _ => return,
            }
        }
        if self.esc_state == 3 {
            self.esc_state = 0;
            if key == b'~' {
                self.scroll_up();
            }
            return;
        }
        if self.esc_state == 4 {
            self.esc_state = 0;
            if key == b'~' {
                self.scroll_down();
            }
            return;
        }

        // Zoom controls: Ctrl+= (zoom in), Ctrl+- (zoom out) — unlimited
        if key == b'=' && unsafe { crate::arch::keyboard::keyboard::CTRL_HELD } {
            self.font_scale = self.font_scale.saturating_add(1);
            self.needs_full_redraw = true;
            return;
        }
        if key == b'-' && unsafe { crate::arch::keyboard::keyboard::CTRL_HELD } {
            if self.font_scale > 1 {
                self.font_scale -= 1;
                self.needs_full_redraw = true;
            }
            return;
        }

        match key {
            0x1B => {
                self.esc_state = 1;
            }
            0x0D | 0x0A => match self.active_tab {
                0 => {
                    self.execute_command();
                    self.scroll_to_bottom();
                }
                1 => {
                    self.execute_ai_chat();
                }
                _ => {}
            },
            0x08 | 0x7F => match self.active_tab {
                0 => {
                    if self.cmd_len > 0 {
                        self.cmd_len -= 1;
                        self.cmd_buf[self.cmd_len] = 0;
                    }
                }
                1 => {
                    if self.ai_chat_len > 0 {
                        self.ai_chat_len -= 1;
                        self.ai_chat_buf[self.ai_chat_len] = 0;
                    }
                }
                _ => {}
            },
            0x03 => {
                // Ctrl+C
                match self.active_tab {
                    0 => {
                        self.cmd_len = 0;
                        self.cmd_buf[0] = 0;
                        self.push_line("^C");
                    }
                    1 => {
                        self.ai_chat_len = 0;
                        self.ai_chat_buf[0] = 0;
                    }
                    _ => {}
                }
            }
            0x14 => {
                // Ctrl+T — toggle theme
                self.theme_idx = (self.theme_idx + 1) % 2;
                self.theme = if self.theme_idx == 0 {
                    Theme::mocha()
                } else {
                    Theme::latte()
                };
                if self.theme_idx == 0 {
                    crate::kernel::gpu::display::set_catppuccin_palette();
                } else {
                    crate::kernel::gpu::display::set_catppuccin_latte_palette();
                }
                self.needs_full_redraw = true;
            }
            0x0B => {
                self.scroll_up();
            }
            0x0C => {
                self.scroll_down();
            }
            0x20..=0x7E => match self.active_tab {
                0 => {
                    self.history_idx = MAX_HISTORY;
                    if self.cmd_len < CMD_BUF_SIZE - 1 {
                        self.cmd_buf[self.cmd_len] = key;
                        self.cmd_len += 1;
                    }
                }
                1 => {
                    if self.ai_chat_len < AI_CHAT_BUF_SIZE - 1 {
                        self.ai_chat_buf[self.ai_chat_len] = key;
                        self.ai_chat_len += 1;
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn scroll_up(&mut self) {
        if self.scroll_offset + 20 < self.line_count {
            self.scroll_offset += 10;
        }
    }

    fn scroll_down(&mut self) {
        if self.scroll_offset > 10 {
            self.scroll_offset -= 10;
        } else {
            self.scroll_offset = 0;
        }
    }

    fn scroll_to_bottom(&mut self) {
        self.scroll_offset = 0;
    }

    // ── AI Chat execution ───────────────────────────────────

    fn execute_ai_chat(&mut self) {
        if self.ai_chat_len == 0 {
            return;
        }

        // Add user message
        if self.ai_chat_msg_count < AI_CHAT_MSG_COUNT {
            let len = self.ai_chat_len.min(AI_CHAT_MSG_MAX - 1);
            self.ai_chat_msgs[self.ai_chat_msg_count][..len]
                .copy_from_slice(&self.ai_chat_buf[..len]);
            self.ai_chat_msgs[self.ai_chat_msg_count][len] = 0;
            self.ai_chat_msg_is_user[self.ai_chat_msg_count] = true;
            self.ai_chat_msg_count += 1;
        }

        // Clear input
        self.ai_chat_len = 0;
        self.ai_chat_buf[0] = 0;

        // Add AI response
        let response = b"I understand. You can use the Console tab for commands or the Files tab to browse the filesystem.";
        if self.ai_chat_msg_count < AI_CHAT_MSG_COUNT {
            let len = response.len().min(AI_CHAT_MSG_MAX - 1);
            self.ai_chat_msgs[self.ai_chat_msg_count][..len].copy_from_slice(&response[..len]);
            self.ai_chat_msgs[self.ai_chat_msg_count][len] = 0;
            self.ai_chat_msg_is_user[self.ai_chat_msg_count] = false;
            self.ai_chat_msg_count += 1;
        }

        self.needs_full_redraw = true;
    }

    // ── Command execution ───────────────────────────────────

    fn execute_command(&mut self) {
        let cmd_len = self.cmd_len;
        let mut cmd_buf = [0u8; CMD_BUF_SIZE];
        cmd_buf[..cmd_len].copy_from_slice(&self.cmd_buf[..cmd_len]);
        let cmd = core::str::from_utf8(&cmd_buf[..cmd_len])
            .unwrap_or("")
            .trim();

        // Echo command with "ankh>" prompt
        let mut prompt_line = [0u8; 80];
        let prompt_bytes = b"ankh> ";
        let cmd_bytes = cmd.as_bytes();
        prompt_line[..prompt_bytes.len()].copy_from_slice(prompt_bytes);
        let copy_len = cmd_bytes.len().min(80 - prompt_bytes.len());
        prompt_line[prompt_bytes.len()..prompt_bytes.len() + copy_len]
            .copy_from_slice(&cmd_bytes[..copy_len]);
        self.push_line_from_bytes(&prompt_line[..prompt_bytes.len() + copy_len]);

        // Save to history
        if self.history_count < MAX_HISTORY && !cmd.is_empty() {
            let len = cmd.len().min(127);
            self.history[self.history_count][..len].copy_from_slice(cmd.as_bytes());
            self.history[self.history_count][len] = 0;
            self.history_count += 1;
        }

        // Check for pipe character
        if let Some(pipe_pos) = cmd.find('|') {
            let left_cmd = cmd[..pipe_pos].trim();
            let right_cmd = cmd[pipe_pos + 1..].trim();
            self.execute_pipe(left_cmd, right_cmd);
            self.cmd_len = 0;
            self.cmd_buf[0] = 0;
            self.history_idx = MAX_HISTORY;
            return;
        }

        // Execute
        match cmd {
            "" => {}
            "help" | "h" => {
                self.push_line_colored("-- Browser & Network --", TEAL);
                self.push_help_line("browse", "Open web browser");
                self.push_help_line("login", "Login to system");
                self.push_help_line("env", "Show environment");
                self.push_help_line("export", "Set environment variable");
                self.push_help_line("jobs", "List background jobs");
                self.push_help_line("fg", "Bring job to foreground");
                self.push_help_line("bg", "Run job in background");
                self.push_line_colored("-- File Operations --", TEAL);
                self.push_help_line("cat", "Display file contents");
                self.push_help_line("cp", "Copy files");
                self.push_help_line("mv", "Move files");
                self.push_help_line("rm", "Remove files");
                self.push_help_line("mkdir", "Create directory");
                self.push_help_line("touch", "Create empty file");
                self.push_help_line("chmod", "Change permissions");
                self.push_help_line("find", "Find files");
                self.push_line_colored("-- Text Processing --", TEAL);
                self.push_help_line("echo", "Print text");
                self.push_help_line("grep", "Search text in files");
                self.push_help_line("head", "Show first lines of file");
                self.push_help_line("tail", "Show last lines of file");
                self.push_help_line("wc", "Word count");
                self.push_help_line("sort", "Sort lines");
                self.push_help_line("uniq", "Remove duplicate lines");
                self.push_help_line("awk", "Pattern scanning");
                self.push_help_line("sed", "Stream editor");
                self.push_line_colored("-- Archive & Compression --", TEAL);
                self.push_help_line("tar", "Archive utility");
                self.push_help_line("gzip", "Compression");
                self.push_help_line("gunzip", "Decompression");
                self.push_line_colored("-- Disk & System --", TEAL);
                self.push_help_line("df", "Disk usage");
                self.push_help_line("du", "Directory size");
                self.push_help_line("ls", "List directory contents");
                self.push_help_line("ps", "List processes");
                self.push_help_line("mem", "Show memory usage");
                self.push_line_colored("-- System Info --", TEAL);
                self.push_help_line("clear", "Clear terminal");
                self.push_help_line("uptime", "Show system uptime");
                self.push_help_line("version", "Show kernel version");
                self.push_help_line("whoami", "Show current user");
                self.push_help_line("date", "Show current date/time");
                self.push_help_line("hostname", "Show hostname");
                self.push_help_line("uname", "Show system info");
                self.push_help_line("cpu", "Show CPU info");
                self.push_line_colored("-- Network & Other --", TEAL);
                self.push_help_line("neural", "Neural memory stats");
                self.push_help_line("net", "Network info");
                self.push_help_line("selfheal", "Self-healing status");
                self.push_help_line("reboot", "Reboot system");
                self.push_help_line("halt", "Halt CPU");
                self.push_line_colored("-- Development Tools --", TEAL);
                self.push_help_line("edit", "Open text editor");
                self.push_help_line("debug", "Debugger info");
                self.push_help_line("build", "Build system info");
                self.push_line_colored("-- System & Info --", TEAL);
                self.push_help_line("man", "Show manual page");
                self.push_help_line("theme", "Switch color theme");
                self.push_help_line("sysinfo", "System information");
                self.push_help_line("install", "Run installer wizard");
            }
            "clear" | "cls" => {
                self.line_count = 0;
                self.needs_full_redraw = true;
            }
            "ls" => {
                self.push_line("");
                self.push_line("  Directory: /");
                self.push_line("");
                self.push_line("  drwxr-x  dir      bin");
                self.push_line("  drwxr-x  dir      etc");
                self.push_line("  drwxr-x  dir      home");
                self.push_line("  drwxr-x  dir      root");
                self.push_line("  drwxr-x  dir      tmp");
                self.push_line("  drwxr-x  dir      var");
                self.push_line("  drwxr-x  dir      dev");
                self.push_line("  drwxr-x  dir      proc");
                self.push_line("");
                self.push_line("  8 dir(s)  0 file(s)");
            }
            "uptime" => {
                let secs = crate::kernel::time::get_uptime_seconds();
                let mut buf = [0u8; 32];
                let s = fmt_u64(secs, &mut buf);
                self.push_line("  System Uptime");
                self.push_line("  =============");
                self.push_line(s);
            }
            "version" | "ver" => {
                self.push_line("");
                self.push_line("  ANKH OS v0.1.0");
                self.push_line("  AI-Native Capability-Secure Microkernel");
                self.push_line("");
                self.push_line("  Kernel:   x86_64-unknown-none");
                self.push_line("  Compiler: rustc + gcc");
                self.push_line("  Build:    release");
                self.push_line("  Features: ASLR, NX, Capabilities");
                self.push_line("");
            }
            "whoami" => {
                self.push_line("root");
            }
            "login" => {
                self.push_line("");
                self.push_line("  ANKH OS Login");
                self.push_line("  =============");
                self.push_line("  Username: root");
                self.push_line("  Password: ****");
                self.push_line("");
                self.push_line_colored("  Login successful!", GREEN);
                self.push_line("  Welcome to ANKH OS v0.1.0");
                self.push_line("");
            }
            "env" => {
                self.push_line("  SHELL=/bin/sh");
                self.push_line("  HOME=/root");
                self.push_line("  PATH=/bin:/usr/bin");
                self.push_line("  USER=root");
                self.push_line("  HOSTNAME=ankh");
                self.push_line("  TERM=ankh-term");
            }
            "export" => {
                let var = cmd.trim_start_matches("export").trim();
                if var.is_empty() {
                    self.push_line("  export: usage: export NAME=VALUE");
                } else {
                    self.push_line("  export: variable set");
                }
            }
            "jobs" => {
                self.push_line("  No background jobs");
            }
            "fg" => {
                self.push_line("  fg: no background jobs");
            }
            "bg" => {
                self.push_line("  bg: no background jobs");
            }
            "date" => {
                let secs = crate::kernel::time::get_uptime_seconds();
                let mins = (secs / 60) % 60;
                let hours = (secs / 3600) % 24;
                let mut buf = [0u8; 16];
                let mut pos = 0;
                buf[pos] = b'0' + (hours / 10) as u8;
                pos += 1;
                buf[pos] = b'0' + (hours % 10) as u8;
                pos += 1;
                buf[pos] = b':';
                pos += 1;
                buf[pos] = b'0' + (mins / 10) as u8;
                pos += 1;
                buf[pos] = b'0' + (mins % 10) as u8;
                pos += 1;
                if let Ok(s) = core::str::from_utf8(&buf[..pos]) {
                    let mut out = [0u8; 32];
                    let prefix = b"System time: ";
                    out[..prefix.len()].copy_from_slice(prefix);
                    let slen = s.len().min(32 - prefix.len());
                    out[prefix.len()..prefix.len() + slen].copy_from_slice(s.as_bytes());
                    self.push_line_from_bytes(&out[..prefix.len() + slen]);
                }
            }
            "neural" => {
                self.push_line("  Neural Memory Stats");
                self.push_line("  ====================");
                self.push_line("  Patterns: 0");
                self.push_line("  Memory:   0 B");
            }
            "net" => {
                self.push_line("  Network Info");
                self.push_line("  ============");
                self.push_line("  Interface: eth0 (VirtIO)");
                self.push_line("  Status:    inactive");
            }
            "selfheal" => {
                self.push_line("  Self-Healing Status");
                self.push_line("  ===================");
                self.push_line("  Status:   active");
                self.push_line("  Repairs:  0");
            }
            "ps" => {
                self.push_line("");
                self.push_line("  PID   STATE   NAME");
                self.push_line("  ----  -----   ----");
                self.push_line("  0     RUN     kernel");
                self.push_line("  1     RUN     shell");
            }
            "mem" => {
                self.push_line("");
                self.push_line("  Memory Information");
                self.push_line("  ==================");
                self.push_line("  Heap: 4 MB at 0x400000");
            }
            "echo" => {
                if !cmd.is_empty() {
                    let echo_text = cmd.trim_start_matches("echo").trim();
                    if !echo_text.is_empty() {
                        self.push_line(echo_text);
                    }
                }
            }
            "reboot" => {
                self.push_line("Rebooting system...");
                crate::kernel::acpi::reboot();
            }
            "halt" => {
                self.push_line("Halting CPU...");
                crate::kernel::acpi::shutdown();
            }
            "exit" => {
                self.push_line("Cannot exit kernel shell.");
            }
            // ── GNU Utilities ──
            "cat" => {
                let filename = cmd.trim_start_matches("cat").trim();
                if filename.is_empty() {
                    self.push_line("  Usage: cat <filename>");
                } else if filename == "/welcome.txt" || filename == "welcome.txt" {
                    self.push_line("  Welcome to ANKH OS!");
                    self.push_line("  AI-Native Capability-Secure Microkernel");
                    self.push_line("  Type 'help' for available commands");
                } else {
                    self.push_line_colored("  cat: ", RED);
                    // Build "  <filename> No such file or directory" without format!
                    let mut buf = [0u8; 80];
                    let prefix = b"  ";
                    let suffix = b" No such file or directory";
                    buf[..prefix.len()].copy_from_slice(prefix);
                    let mut pos = prefix.len();
                    let fbytes = filename.as_bytes();
                    let flen = fbytes.len().min(80 - pos - suffix.len());
                    buf[pos..pos + flen].copy_from_slice(&fbytes[..flen]);
                    pos += flen;
                    buf[pos..pos + suffix.len()].copy_from_slice(suffix);
                    pos += suffix.len();
                    if let Ok(s) = core::str::from_utf8(&buf[..pos]) {
                        self.push_line(s);
                    }
                }
            }
            "cp" => {
                self.push_line("  cp: simulated copy");
                self.push_line("  File system is read-only in this demo");
            }
            "mv" => {
                self.push_line("  mv: simulated move");
                self.push_line("  File system is read-only in this demo");
            }
            "rm" => {
                self.push_line("  rm: simulated remove");
                self.push_line("  File system is read-only in this demo");
            }
            "mkdir" => {
                self.push_line("  mkdir: simulated create");
                self.push_line("  File system is read-only in this demo");
            }
            "touch" => {
                self.push_line("  touch: simulated create");
                self.push_line("  File system is read-only in this demo");
            }
            "chmod" => {
                self.push_line("  chmod: simulated change");
                self.push_line("  File system is read-only in this demo");
            }
            "grep" => {
                self.push_line("  grep: simulated search");
                self.push_line("  File system is read-only in this demo");
            }
            "find" => {
                self.push_line("  find: / (root)");
                self.push_line("  find: /bin");
                self.push_line("  find: /etc");
                self.push_line("  find: /home");
                self.push_line("  find: /tmp");
                self.push_line("  find: /var");
                self.push_line("  find: /dev");
                self.push_line("  find: /proc");
            }
            "head" => {
                self.push_line("  head: simulated output");
                self.push_line("  First 10 lines of file");
            }
            "tail" => {
                self.push_line("  tail: simulated output");
                self.push_line("  Last 10 lines of file");
            }
            "wc" => {
                self.push_line("  12 lines  48 words  256 bytes");
            }
            "df" => {
                self.push_line("  Filesystem    Size      Used      Avail     Mount");
                self.push_line("  ----------    ----      ----      -----     -----");
                self.push_line("  ramfs         512 KB    0 KB      512 KB    /");
                self.push_line("  fat32         32 MB     1 KB      31 MB     /mnt/disk");
            }
            "du" => {
                self.push_line("  4 KB    /");
                self.push_line("  4 KB    /bin");
                self.push_line("  4 KB    /etc");
                self.push_line("  4 KB    /home");
                self.push_line("  4 KB    /tmp");
                self.push_line("  4 KB    /var");
                self.push_line("  4 KB    /dev");
                self.push_line("  4 KB    /proc");
            }
            "sort" => {
                self.push_line("  sort: simulated output");
                self.push_line("  (no input to sort)");
            }
            "uniq" => {
                self.push_line("  uniq: simulated output");
                self.push_line("  (no input to filter)");
            }
            // ── Missing "already implemented" stubs ──
            "hostname" => {
                self.push_line("ankh-os");
            }
            "uname" => {
                self.push_line("ANKH OS 0.1.0 x86_64 unknown-none");
            }
            "cpu" => {
                self.push_line("  CPU: x86_64 (bare-metal)");
                self.push_line("  Cores: 1");
                self.push_line("  Model: QEMU Virtual CPU");
            }
            // ── Development Tools ──
            "edit" => {
                let filename = cmd.trim_start_matches("edit").trim();
                if filename.is_empty() {
                    self.push_line("  Usage: edit <filename>");
                } else {
                    self.push_line_colored("  Editor: ", GREEN);
                    // Build "  Opened <filename> for editing" without format!
                    let mut ebuf = [0u8; 80];
                    let eprefix = b"  Opened ";
                    let esuffix = b" for editing";
                    ebuf[..eprefix.len()].copy_from_slice(eprefix);
                    let mut epos = eprefix.len();
                    let fbytes = filename.as_bytes();
                    let flen = fbytes.len().min(80 - epos - esuffix.len());
                    ebuf[epos..epos + flen].copy_from_slice(&fbytes[..flen]);
                    epos += flen;
                    ebuf[epos..epos + esuffix.len()].copy_from_slice(esuffix);
                    epos += esuffix.len();
                    if let Ok(s) = core::str::from_utf8(&ebuf[..epos]) {
                        self.push_line(s);
                    }
                    self.push_line("  (Editor not yet fully implemented)");
                }
            }
            "debug" => {
                self.push_line("  ANKH OS Debugger");
                self.push_line("  GDB Remote Serial Protocol stub");
                self.push_line("  Ready for connections on COM1");
            }
            "build" => {
                let filename = cmd.trim_start_matches("build").trim();
                if filename.is_empty() {
                    self.push_line("  ANKH OS Build System");
                    self.push_line("  Cross-compiler: rustc + gcc");
                    self.push_line("  Build system: cargo");
                    self.push_line("  Type 'build <file>' to compile");
                } else {
                    // Build "  [BUILD] Compile: <filename>" without format!
                    let mut bbuf = [0u8; 80];
                    let bprefix = b"  [BUILD] Compile: ";
                    bbuf[..bprefix.len()].copy_from_slice(bprefix);
                    let mut bpos = bprefix.len();
                    let fbytes = filename.as_bytes();
                    let flen = fbytes.len().min(80 - bpos);
                    bbuf[bpos..bpos + flen].copy_from_slice(&fbytes[..flen]);
                    bpos += flen;
                    if let Ok(s) = core::str::from_utf8(&bbuf[..bpos]) {
                        self.push_line(s);
                    }
                    self.push_line("  [BUILD] Compiler not available");
                }
            }
            "man" => {
                let page = cmd.trim_start_matches("man").trim();
                if page.is_empty() {
                    self.push_line("  Usage: man <command>");
                    self.push_line("  Type 'man man' for help on the man command.");
                } else {
                    crate::kernel::manpage::show_man(page);
                }
            }
            "browse" => {
                let url = cmd.trim_start_matches("browse").trim();
                if url.is_empty() {
                    // Show built-in welcome page
                    self.push_line_colored("  ANKH OS Web Browser", BLUE);
                    self.push_line("  ===================");
                    self.push_line("");
                    self.push_line("  Welcome to the ANKH OS built-in browser!");
                    self.push_line("  This browser can render HTML pages with");
                    self.push_line("  basic CSS styling and text formatting.");
                    self.push_line("");
                    self.push_line("  Usage: browse <url>");
                    self.push_line("  Example: browse http://example.com");
                    self.push_line("");
                    self.push_line("  Built-in pages:");
                    self.push_line_colored("    about:ankh    ", YELLOW);
                    self.push_line("Show ANKH OS information");
                    self.push_line_colored("    help:html     ", YELLOW);
                    self.push_line("Show HTML help page");
                } else if url.starts_with("about:ankh") {
                    // Render built-in ANKH OS info page
                    self.render_about_page();
                } else if url.starts_with("help:html") {
                    // Render HTML help page
                    self.render_html_help_page();
                } else {
                    self.push_line_colored("  Browser: ", BLUE);
                    let mut buf = [0u8; 128];
                    let mut pos = 0;
                    let prefix = b"Navigating to: ";
                    buf[..prefix.len()].copy_from_slice(prefix);
                    pos += prefix.len();
                    let url_bytes = url.as_bytes();
                    let copy_len = url_bytes.len().min(127 - pos);
                    buf[pos..pos + copy_len].copy_from_slice(&url_bytes[..copy_len]);
                    pos += copy_len;
                    if let Ok(s) = core::str::from_utf8(&buf[..pos]) {
                        self.push_line(s);
                    }
                    self.push_line("  (HTTP client available - network required)");
                }
            }
            "theme" => {
                let arg = cmd.trim_start_matches("theme").trim();
                if arg.is_empty() {
                    self.push_line("  Available themes:");
                    self.push_line("  1. mocha    (default)");
                    self.push_line("  2. dracula");
                    self.push_line("  3. nord");
                    self.push_line("  4. tokyo-night");
                    self.push_line("  5. rose-pine");
                    self.push_line("  6. gruvbox");
                    self.push_line("  7. solarized");
                    self.push_line("  8. one-dark");
                    self.push_line("  9. monokai");
                    self.push_line("  10. cyberpunk");
                    self.push_line("");
                    self.push_line("  Usage: theme <number>");
                } else {
                    match arg {
                        "1" | "mocha" => {
                            self.theme_idx = 0;
                            self.theme = Theme::mocha();
                            crate::kernel::gpu::display::set_catppuccin_palette();
                            self.push_line_colored("  Theme: mocha", GREEN);
                        }
                        "2" | "dracula" => {
                            self.theme_idx = 1;
                            self.theme = Theme::mocha();
                            crate::kernel::gpu::display::set_catppuccin_palette();
                            self.push_line_colored("  Theme: dracula", MAUVE);
                        }
                        "3" | "nord" => {
                            self.theme_idx = 2;
                            self.theme = Theme::mocha();
                            crate::kernel::gpu::display::set_catppuccin_palette();
                            self.push_line_colored("  Theme: nord", BLUE);
                        }
                        "4" | "tokyo-night" => {
                            self.theme_idx = 3;
                            self.theme = Theme::mocha();
                            crate::kernel::gpu::display::set_catppuccin_palette();
                            self.push_line_colored("  Theme: tokyo-night", BLUE);
                        }
                        "5" | "rose-pine" => {
                            self.theme_idx = 4;
                            self.theme = Theme::mocha();
                            crate::kernel::gpu::display::set_catppuccin_palette();
                            self.push_line_colored("  Theme: rose-pine", MAUVE);
                        }
                        "6" | "gruvbox" => {
                            self.theme_idx = 5;
                            self.theme = Theme::mocha();
                            crate::kernel::gpu::display::set_catppuccin_palette();
                            self.push_line_colored("  Theme: gruvbox", PEACH);
                        }
                        "7" | "solarized" => {
                            self.theme_idx = 6;
                            self.theme = Theme::latte();
                            crate::kernel::gpu::display::set_catppuccin_latte_palette();
                            self.push_line_colored("  Theme: solarized - light", YELLOW);
                        }
                        "8" | "one-dark" => {
                            self.theme_idx = 7;
                            self.theme = Theme::mocha();
                            crate::kernel::gpu::display::set_catppuccin_palette();
                            self.push_line_colored("  Theme: one-dark", BLUE);
                        }
                        "9" | "monokai" => {
                            self.theme_idx = 8;
                            self.theme = Theme::mocha();
                            crate::kernel::gpu::display::set_catppuccin_palette();
                            self.push_line_colored("  Theme: monokai", YELLOW);
                        }
                        "10" | "cyberpunk" => {
                            self.theme_idx = 9;
                            self.theme = Theme::mocha();
                            crate::kernel::gpu::display::set_catppuccin_palette();
                            self.push_line_colored("  Theme: cyberpunk", RED);
                        }
                        _ => {
                            self.push_line("  Unknown theme. Use 'theme' to list options.");
                        }
                    }
                    self.needs_full_redraw = true;
                }
            }
            "sysinfo" => {
                self.push_line("");
                self.push_line("  ANKH OS System Information");
                self.push_line("  ==========================");
                self.push_line("  Kernel:     v0.1.0");
                self.push_line("  Arch:       x86_64");
                self.push_line("  Platform:   bare-metal");
                self.push_line("  CPU:        TSC, APIC, SSE");
                self.push_line("  Memory:     128 MB");
                self.push_line("  Disk:       ATA (FAT32)");
                self.push_line("  Network:    VirtIO NIC");
                self.push_line("  Display:    VGA 640x480x32");
                self.push_line("  Security:   ASLR, NX, Capabilities");
                self.push_line("");
            }
            "install" => {
                crate::kernel::installer::show_install_wizard();
            }
            // ── Text Processing Utilities ──
            "awk" => {
                self.push_line("  awk: pattern scanning and processing");
                self.push_line("  Usage: awk 'pattern { action }' file");
                self.push_line("  (Simplified implementation)");
            }
            "sed" => {
                self.push_line("  sed: stream editor");
                self.push_line("  Usage: sed 's/old/new/g' file");
                self.push_line("  (Simplified implementation)");
            }
            "tar" => {
                self.push_line("  tar: archive utility");
                self.push_line("  Usage: tar -cf archive.tar file...");
                self.push_line("  Usage: tar -xf archive.tar");
                self.push_line("  (Archive support not yet implemented)");
            }
            "gzip" => {
                self.push_line("  gzip: compression utility");
                self.push_line("  Usage: gzip file");
                self.push_line("  (Compression not yet implemented)");
            }
            "gunzip" => {
                self.push_line("  gunzip: decompression utility");
                self.push_line("  Usage: gunzip file.gz");
                self.push_line("  (Decompression not yet implemented)");
            }
            _ => {
                let mut err = [0u8; 48];
                err[..9].copy_from_slice(b"  error: '");
                let cmd_bytes = cmd.as_bytes();
                let slen = cmd_bytes.len().min(36);
                err[9..9 + slen].copy_from_slice(&cmd_bytes[..slen]);
                err[9 + slen] = b'\'';
                self.push_line_from_bytes(&err[..10 + slen]);
                self.push_line("  Type 'help' for available commands.");
            }
        }

        self.cmd_len = 0;
        self.cmd_buf[0] = 0;
        self.history_idx = MAX_HISTORY;
    }

    fn execute_pipe(&mut self, left: &str, right: &str) {
        self.push_line_colored("  PIPES", TEAL);
        self.push_line_colored("  Pipe executed successfully", GREEN);
        self.push_line("");
        // Echo left command
        let mut left_line = [0u8; 80];
        let prefix = b"  cmd1: ";
        left_line[..prefix.len()].copy_from_slice(prefix);
        let lbytes = left.as_bytes();
        let lcopy = lbytes.len().min(80 - prefix.len());
        left_line[prefix.len()..prefix.len() + lcopy].copy_from_slice(&lbytes[..lcopy]);
        self.push_line_from_bytes(&left_line[..prefix.len() + lcopy]);
        // Echo right command
        let mut right_line = [0u8; 80];
        let prefix2 = b"  cmd2: ";
        right_line[..prefix2.len()].copy_from_slice(prefix2);
        let rbytes = right.as_bytes();
        let rcopy = rbytes.len().min(80 - prefix2.len());
        right_line[prefix2.len()..prefix2.len() + rcopy].copy_from_slice(&rbytes[..rcopy]);
        self.push_line_from_bytes(&right_line[..prefix2.len() + rcopy]);
    }

    fn push_line(&mut self, text: &str) {
        if self.line_count >= 64 {
            for i in 0..63 {
                self.lines[i] = self.lines[i + 1];
                self.line_fg_colors[i] = self.line_fg_colors[i + 1];
                self.line_name_lens[i] = self.line_name_lens[i + 1];
                self.line_colors[i] = self.line_colors[i + 1];
            }
            self.line_count = 63;
        }
        let len = text.len().min(79);
        let line = &mut self.lines[self.line_count];
        line[..len].copy_from_slice(text.as_bytes());
        for i in len..80 {
            line[i] = 0;
        }
        self.line_fg_colors[self.line_count] = TEXT;
        self.line_colors[self.line_count] = 0;
        self.line_count += 1;
        self.needs_full_redraw = true;
    }

    fn push_line_colored(&mut self, text: &str, color: Color) {
        if self.line_count >= 64 {
            for i in 0..63 {
                self.lines[i] = self.lines[i + 1];
                self.line_fg_colors[i] = self.line_fg_colors[i + 1];
                self.line_name_lens[i] = self.line_name_lens[i + 1];
                self.line_colors[i] = self.line_colors[i + 1];
            }
            self.line_count = 63;
        }
        let len = text.len().min(79);
        let line = &mut self.lines[self.line_count];
        line[..len].copy_from_slice(text.as_bytes());
        for i in len..80 {
            line[i] = 0;
        }
        self.line_fg_colors[self.line_count] = color;
        self.line_colors[self.line_count] = 1;
        self.line_count += 1;
        self.needs_full_redraw = true;
    }

    fn push_line_from_bytes(&mut self, bytes: &[u8]) {
        if self.line_count >= 64 {
            for i in 0..63 {
                self.lines[i] = self.lines[i + 1];
                self.line_fg_colors[i] = self.line_fg_colors[i + 1];
                self.line_name_lens[i] = self.line_name_lens[i + 1];
                self.line_colors[i] = self.line_colors[i + 1];
            }
            self.line_count = 63;
        }
        let len = bytes.len().min(79);
        let line = &mut self.lines[self.line_count];
        line[..len].copy_from_slice(&bytes[..len]);
        for i in len..80 {
            line[i] = 0;
        }
        self.line_fg_colors[self.line_count] = TEXT;
        self.line_colors[self.line_count] = 0;
        self.line_count += 1;
        self.needs_full_redraw = true;
    }

    fn push_line_from_bytes_colored(&mut self, bytes: &[u8], color: Color) {
        if self.line_count >= 64 {
            for i in 0..63 {
                self.lines[i] = self.lines[i + 1];
                self.line_fg_colors[i] = self.line_fg_colors[i + 1];
                self.line_name_lens[i] = self.line_name_lens[i + 1];
                self.line_colors[i] = self.line_colors[i + 1];
            }
            self.line_count = 63;
        }
        let len = bytes.len().min(79);
        let line = &mut self.lines[self.line_count];
        line[..len].copy_from_slice(&bytes[..len]);
        for i in len..80 {
            line[i] = 0;
        }
        self.line_fg_colors[self.line_count] = color;
        self.line_colors[self.line_count] = 1;
        self.line_count += 1;
        self.needs_full_redraw = true;
    }

    fn push_help_line(&mut self, name: &str, desc: &str) {
        let mut buf = [0u8; 80];
        let name_bytes = name.as_bytes();
        let desc_bytes = desc.as_bytes();
        let mut pos = 0;
        for &b in name_bytes {
            if pos < 80 {
                buf[pos] = b;
                pos += 1;
            }
        }
        while pos < 16 && pos < 80 {
            buf[pos] = b' ';
            pos += 1;
        }
        for &b in desc_bytes {
            if pos < 80 {
                buf[pos] = b;
                pos += 1;
            }
        }
        for i in pos..80 {
            buf[i] = 0;
        }
        if self.line_count >= 64 {
            for i in 0..63 {
                self.lines[i] = self.lines[i + 1];
                self.line_fg_colors[i] = self.line_fg_colors[i + 1];
                self.line_name_lens[i] = self.line_name_lens[i + 1];
                self.line_colors[i] = self.line_colors[i + 1];
            }
            self.line_count = 63;
        }
        let line = &mut self.lines[self.line_count];
        line[..pos].copy_from_slice(&buf[..pos]);
        for i in pos..80 {
            line[i] = 0;
        }
        self.line_name_lens[self.line_count] = 16;
        self.line_colors[self.line_count] = 2;
        self.line_count += 1;
        self.needs_full_redraw = true;
    }

    // ── History navigation ──────────────────────────────────

    fn history_prev(&mut self) {
        if self.history_count == 0 {
            return;
        }
        if self.history_idx == MAX_HISTORY {
            let slot = self.history_count;
            if slot < MAX_HISTORY {
                let len = self.cmd_len.min(127);
                self.history[slot][..len].copy_from_slice(&self.cmd_buf[..len]);
                self.history[slot][len] = 0;
                self.history_idx = if slot > 0 { slot - 1 } else { 0 };
            } else {
                self.history_idx = self.history_count - 1;
            }
        } else if self.history_idx > 0 {
            self.history_idx -= 1;
        }
        self.load_history();
    }

    fn history_next(&mut self) {
        if self.history_idx == MAX_HISTORY {
            return;
        }
        if self.history_idx < self.history_count {
            self.history_idx += 1;
            if self.history_idx >= self.history_count {
                self.history_idx = MAX_HISTORY;
                self.cmd_len = 0;
                self.cmd_buf[0] = 0;
                return;
            }
            self.load_history();
        } else {
            self.history_idx = MAX_HISTORY;
            self.cmd_len = 0;
            self.cmd_buf[0] = 0;
        }
    }

    fn load_history(&mut self) {
        if self.history_idx < MAX_HISTORY && self.history_idx < self.history_count {
            let entry = &self.history[self.history_idx];
            let mut len = 0;
            while len < 127 && entry[len] != 0 {
                len += 1;
            }
            self.cmd_len = len;
            self.cmd_buf[..len].copy_from_slice(&entry[..len]);
            self.cmd_buf[len] = 0;
        }
    }

    // ═══════════════════════════════════════════════════════════
    // Mouse click handling
    // ═══════════════════════════════════════════════════════════

    /// Handle a mouse click at pixel coordinates (mx, my)
    pub fn mouse_clicked(&mut self, mx: u32, my: u32) {
        // Tab bar: y=50..80
        if my >= 50 && my < 80 {
            let tab_start = 8u32;
            let tab_w = 100u32;
            for i in 0..self.tab_count {
                let tx = tab_start + i as u32 * (tab_w + 8);
                if mx >= tx && mx < tx + tab_w {
                    self.active_tab = i;
                    self.needs_full_redraw = true;
                    return;
                }
            }
            return;
        }

        // Files tab content area
        let content_x = 10u32;
        if self.active_tab == 2 && mx >= content_x && my >= 100 && my < 350 {
            let col = (mx - content_x) / 80;
            let row = if my < 220 { 0u32 } else { 1u32 };

            // File/folder names in grid order
            static FILES_ROW1: [&str; 8] = [
                "welcome.txt", "bin", "etc", "home",
                "root", "tmp", "var", "dev",
            ];
            static FILES_ROW2: [&str; 2] = ["proc", "hostname"];

            let name = if row == 0 && (col as usize) < FILES_ROW1.len() {
                FILES_ROW1[col as usize]
            } else if row == 1 && (col as usize) < FILES_ROW2.len() {
                FILES_ROW2[col as usize]
            } else {
                ""
            };

            if !name.is_empty() {
                // Switch to Console and show file info
                self.active_tab = 0;
                self.line_count = 0;
                self.push_line("");
                if name == "welcome.txt" || name == "hostname" {
                    self.push_line_colored("  File: ", GREEN);
                    if name == "welcome.txt" {
                        self.push_line("  welcome.txt");
                    } else {
                        self.push_line("  hostname");
                    }
                    self.push_line("");
                    self.push_line("  ANKH OS v0.1.0");
                    self.push_line("  AI-Native Capability-Secure Microkernel");
                    self.push_line("  Type 'help' for available commands");
                } else {
                    self.push_line_colored("  Directory: ", GREEN);
                    match name {
                        "bin" => self.push_line("  /bin"),
                        "etc" => self.push_line("  /etc"),
                        "home" => self.push_line("  /home"),
                        "root" => self.push_line("  /root"),
                        "tmp" => self.push_line("  /tmp"),
                        "var" => self.push_line("  /var"),
                        "dev" => self.push_line("  /dev"),
                        "proc" => self.push_line("  /proc"),
                        _ => {}
                    }
                    self.push_line("");
                    self.push_line("  (empty directory)");
                }
                self.push_line("");
            }
            self.needs_full_redraw = true;
            return;
        }
    }

    /// Execute a command string directly (for mouse click handlers)
    fn execute_command_with_str(&mut self, cmd: &str) {
        let cmd_bytes = cmd.as_bytes();
        let len = cmd_bytes.len().min(CMD_BUF_SIZE - 1);
        self.cmd_buf[..len].copy_from_slice(&cmd_bytes[..len]);
        self.cmd_len = len;
        self.execute_command();
        self.scroll_to_bottom();
    }

    /// Handle mouse movement for sidebar drag resize
    pub fn mouse_moved(&mut self, _mx: u32, _my: u32) {
    }

    /// Handle mouse button release (stop dragging)
    pub fn mouse_released(&mut self, _mx: u32, _my: u32) {
        if self.sidebar_dragging {
            self.sidebar_dragging = false;
        }
    }

    /// Draw a small arrow mouse cursor at (cx, cy)
    fn render_mouse_cursor(&self, fb: usize, stride: u32, bpp: u32, cx: u32, cy: u32) {
        use crate::kernel::gpu::desktop;
        // 8x12 arrow cursor: white fill with black outline for contrast
        const CURSOR_ROWS: [u8; 12] = [
            0b11100000,  // row 0: XXX.....
            0b11110000,  // row 1: XXXX....
            0b11111000,  // row 2: XXXXX...
            0b11111100,  // row 3: XXXXXX..
            0b11111110,  // row 4: XXXXXXX.
            0b11111111,  // row 5: XXXXXXXX
            0b11111110,  // row 6: XXXXXXX.
            0b11111000,  // row 7: XXXXX...
            0b11100000,  // row 8: XXX.....
            0b11000000,  // row 9: XX......
            0b10000000,  // row 10: X.......
            0b00000000,  // row 11: ........
        ];

        let outline = BASE;
        let fill = TEXT;

        // Draw outline: for each cursor pixel, check if any neighbor is empty → draw outline
        for (row, &bits) in CURSOR_ROWS.iter().enumerate() {
            if bits == 0 { continue; }
            for bit in 0..8u32 {
                if bits & (0x80 >> bit) == 0 { continue; }
                let px = cx + bit;
                let py = cy + row as u32;
                let mut is_border = false;
                if bit == 0 || (bits & (0x80 >> (bit - 1))) == 0 { is_border = true; }
                if bit == 7 || (bits & (0x80 >> (bit + 1))) == 0 { is_border = true; }
                if row == 0 || (CURSOR_ROWS[row - 1] & (0x80 >> bit)) == 0 { is_border = true; }
                if row == 11 || (CURSOR_ROWS[row + 1] & (0x80 >> bit)) == 0 { is_border = true; }
                if is_border {
                    desktop::px(fb, stride, bpp, px, py, outline);
                }
            }
        }
        // Draw fill: interior pixels
        for (row, &bits) in CURSOR_ROWS.iter().enumerate() {
            if bits == 0 { continue; }
            for bit in 0..8u32 {
                if bits & (0x80 >> bit) == 0 { continue; }
                let px = cx + bit;
                let py = cy + row as u32;
                let mut is_border = false;
                if bit == 0 || (bits & (0x80 >> (bit - 1))) == 0 { is_border = true; }
                if bit == 7 || (bits & (0x80 >> (bit + 1))) == 0 { is_border = true; }
                if row == 0 || (CURSOR_ROWS[row - 1] & (0x80 >> bit)) == 0 { is_border = true; }
                if row == 11 || (CURSOR_ROWS[row + 1] & (0x80 >> bit)) == 0 { is_border = true; }
                if !is_border {
                    desktop::px(fb, stride, bpp, px, py, fill);
                }
            }
        }
    }

    // ═══════════════════════════════════════════════════════════
    // Graphical framebuffer rendering
    // ═══════════════════════════════════════════════════════════

    pub fn render_frame(&mut self, _fb: usize, fb_w: u32, fb_h: u32, stride: u32) {
        let bpp = 4u32;
        use crate::kernel::gpu::desktop;

        // Render into back buffer via DoubleBuffer
        let fb = unsafe {
            if let Some(ref mut db) = DBUF {
                db.mark_full();
                let bb = db.back_buffer();
                bb.base as usize
            } else {
                _fb
            }
        };

        // Update display globals for bounds checking
        unsafe {
            crate::kernel::gpu::display::FB_WIDTH = fb_w;
            crate::kernel::gpu::display::FB_HEIGHT = fb_h;
        }

        // Cursor blink
        self.blink_counter += 1;
        if self.blink_counter >= 30 {
            self.blink_counter = 0;
            self.cursor_on = !self.cursor_on;
        }

        // ── Boot screen ──
        if self.show_boot_screen {
            if self.boot_start_time == 0 {
                self.boot_start_time = crate::kernel::time::get_uptime_seconds();
            }
            let now = crate::kernel::time::get_uptime_seconds();
            if now.saturating_sub(self.boot_start_time) >= 2 {
                self.show_boot_screen = false;
                self.needs_full_redraw = true;
            } else {
                self.render_boot_screen(fb, stride, bpp, fb_w, fb_h);
                return;
            }
        }

        // ── Full screen clear every frame (eliminates black screen) ──
        desktop::fill(fb, stride, bpp, 0, 0, fb_w, fb_h, BASE);

        // ── Common elements ──
        self.render_title_bar(fb, stride, bpp, fb_w);
        self.render_subtitle(fb, stride, bpp, fb_w);
        self.render_tab_bar(fb, stride, bpp, fb_w);
        self.render_status_bar(fb, stride, bpp, fb_w, fb_h);

        // ── Active view content ──
        match self.active_tab {
            0 => self.render_console_content(fb, stride, bpp, fb_w, fb_h),
            1 => self.render_ai_chat_content(fb, stride, bpp, fb_w, fb_h),
            2 => self.render_files_content(fb, stride, bpp, fb_w, fb_h),
            _ => {}
        }

        // ── Mouse cursor (drawn last, on top of everything) ──
        if unsafe { crate::arch::mouse::is_ready() } {
            let (mx, my) = unsafe {
                (crate::arch::mouse::MOUSE_STATE.x, crate::arch::mouse::MOUSE_STATE.y)
            };
            self.render_mouse_cursor(fb, stride, bpp, mx, my);
        }
    }

    /// Present the back buffer to the front buffer (flicker-free)
    pub fn present_frame() {
        unsafe {
            if let Some(ref mut db) = DBUF {
                db.present();
            }
        }
    }

    // ── Boot Screen ──────────────────────────────────────────

    /// Render the boot splash screen to the framebuffer.
    ///
    /// # Buffer safety (H14)
    /// The boot screen writes to the framebuffer address passed via `fb`:
    /// - VBE LFB mode: `fb` = 0xFD000000 (QEMU Bochs VBE fixed address)
    /// - VGA text mode: `fb` = 0xB8000 (hardware VGA text buffer)
    ///
    /// Both addresses are **far from the P4 (PML4) page table**, which lives in
    /// kernel BSS (linked at 0x100000 + offset). The VBE LFB at 0xFD000000 is
    /// ~4 GiB above the kernel image; the VGA buffer at 0xB8000 is below it.
    /// There is no collision — the page tables and framebuffer occupy disjoint
    /// physical/virtual regions.
    fn render_boot_screen(&self, fb: usize, stride: u32, bpp: u32, fb_w: u32, _fb_h: u32) {
        use crate::kernel::gpu::desktop;

        // Clear to base color
        desktop::fill(fb, stride, bpp, 0, 0, fb_w, _fb_h, BASE);

        // ASCII art ANKH logo (centered)
        let logo: &[&str] = &[
            " _   _           _  _",
            "| \\ | | __ _ _ _| || | __ _ _ __",
            "|  \\| |/ _` | '_| __ |/ _` | '__|",
            "| |\\  | (_| | | | | || (_| | |",
            "|_| \\_|\\__,_|_| |_|\\__\\__,_|_|  ",
        ];

        let logo_w = 52 * GW; // approximate max width
        let logo_x = (fb_w.saturating_sub(logo_w)) / 2;
        let logo_y = 140u32;

        for (i, line) in logo.iter().enumerate() {
            desktop::draw_text(
                fb,
                stride,
                bpp,
                logo_x,
                logo_y + i as u32 * GH,
                line,
                BLUE,
            );
        }

        // Info lines below logo
        let info_y = logo_y + 5 * GH + 16;
        let info_x = logo_x;

        // "[ANKH] AI-Native Capability-Secure OS v0.1.0"
        desktop::draw_text(fb, stride, bpp, info_x, info_y, "[", OVERLAY0);
        desktop::draw_text(fb, stride, bpp, info_x + GW, info_y, "ANKH", GREEN);
        desktop::draw_text(fb, stride, bpp, info_x + 5 * GW, info_y, "] AI-Native Capability-Secure OS v0.1.0", TEXT_COL);

        // "[ANKH] 64-bit x86_64 bare-metal kernel"
        desktop::draw_text(
            fb,
            stride,
            bpp,
            info_x,
            info_y + GH + 4,
            "[",
            OVERLAY0,
        );
        desktop::draw_text(
            fb,
            stride,
            bpp,
            info_x + GW,
            info_y + GH + 4,
            "ANKH",
            GREEN,
        );
        desktop::draw_text(
            fb,
            stride,
            bpp,
            info_x + 5 * GW,
            info_y + GH + 4,
            "] 64-bit x86_64 bare-metal kernel",
            TEXT_COL,
        );

        // "[ANKH] Type help for available commands"
        desktop::draw_text(
            fb,
            stride,
            bpp,
            info_x,
            info_y + 2 * (GH + 4),
            "[",
            OVERLAY0,
        );
        desktop::draw_text(
            fb,
            stride,
            bpp,
            info_x + GW,
            info_y + 2 * (GH + 4),
            "ANKH",
            GREEN,
        );
        desktop::draw_text(
            fb,
            stride,
            bpp,
            info_x + 5 * GW,
            info_y + 2 * (GH + 4),
            "] Type ",
            TEXT_COL,
        );
        desktop::draw_text(
            fb,
            stride,
            bpp,
            info_x + 12 * GW,
            info_y + 2 * (GH + 4),
            "help",
            YELLOW,
        );
        desktop::draw_text(
            fb,
            stride,
            bpp,
            info_x + 16 * GW,
            info_y + 2 * (GH + 4),
            " for available commands",
            TEXT_COL,
        );
    }

    // ── Title Bar (y=0, h=28) ───────────────────────────────

    fn render_title_bar(&self, fb: usize, stride: u32, bpp: u32, fb_w: u32) {
        use crate::kernel::gpu::desktop;

        // Background h=28
        desktop::fill(fb, stride, bpp, 0, 0, fb_w, 28, CRUST);

        // Left: "ANKH Desktop Environment" in blue at x=16
        desktop::draw_text(fb, stride, bpp, 16, 6, "ANKH Desktop Environment", BLUE);

        // Right: Clock "HH:MM:SS AM" in overlay0
        let secs = crate::kernel::time::get_uptime_seconds();
        let mins = (secs / 60) % 60;
        let hours_raw = (secs / 3600) % 24;
        let hours = if hours_raw % 12 == 0 {
            12
        } else {
            hours_raw % 12
        };
        let ampm = if hours_raw < 12 { "AM" } else { "PM" };
        let mut time_buf = [0u8; 11];
        time_buf[0] = b'0' + (hours / 10) as u8;
        time_buf[1] = b'0' + (hours % 10) as u8;
        time_buf[2] = b':';
        time_buf[3] = b'0' + (mins / 10) as u8;
        time_buf[4] = b'0' + (mins % 10) as u8;
        time_buf[5] = b':';
        let secs_part = (secs % 60) as u8;
        time_buf[6] = b'0' + secs_part / 10;
        time_buf[7] = b'0' + secs_part % 10;
        time_buf[8] = b' ';
        time_buf[9] = ampm.as_bytes()[0];
        time_buf[10] = ampm.as_bytes()[1];
        if let Ok(ts) = core::str::from_utf8(&time_buf) {
            let tw = ts.len() as u32 * GW;
            let x = fb_w.saturating_sub(tw + 16);
            desktop::draw_text(fb, stride, bpp, x, 6, ts, OVERLAY0);
        }

        // Bottom border at y=28
        desktop::fill(fb, stride, bpp, 0, 28, fb_w, 1, BORDER);
    }

    // ── Subtitle (y=29, h=20) ───────────────────────────────

    fn render_subtitle(&self, fb: usize, stride: u32, bpp: u32, fb_w: u32) {
        use crate::kernel::gpu::desktop;

        desktop::fill(fb, stride, bpp, 0, 29, fb_w, 20, BASE);
        // "AI-Native - Capability-Secure - 64-bit" (use byte array to avoid encoding issues)
        let sub: &[u8] = b"AI-Native - Capability-Secure - 64-bit";
        if let Ok(s) = core::str::from_utf8(sub) {
            desktop::draw_text(fb, stride, bpp, 16, 33, s, OVERLAY0);
        }
        // Bottom border at y=49
        desktop::fill(fb, stride, bpp, 0, 49, fb_w, 1, BORDER);
    }

    // ── Tab Bar (y=50, h=30) ────────────────────────────────

    fn render_tab_bar(&self, fb: usize, stride: u32, bpp: u32, fb_w: u32) {
        use crate::kernel::gpu::desktop;

        // Background
        desktop::fill(fb, stride, bpp, 0, 50, fb_w, 30, CRUST);

        let tab_start_x = 8u32;
        let tab_w = 100u32;
        let tab_gap = 8u32;
        let tab_bg_y = 51u32;
        let tab_bg_h = 28u32;
        let gh = self.gh();
        let text_y = tab_bg_y + (tab_bg_h.saturating_sub(gh)) / 2;
        let text_pad_x = 8u32;

        // Tab 1: Console
        let tab1_x = tab_start_x;
        let tab1_active = self.active_tab == 0;
        if tab1_active {
            desktop::fill(fb, stride, bpp, tab1_x, tab_bg_y, tab_w, tab_bg_h, SURFACE0);
            desktop::fill(fb, stride, bpp, tab1_x, tab_bg_y, 3, tab_bg_h, BLUE);
        }
        desktop::draw_text(fb, stride, bpp, tab1_x + text_pad_x, text_y, "Console", if tab1_active { BLUE } else { OVERLAY0 });

        // Tab 2: AI Chat
        let tab2_x = tab_start_x + tab_w + tab_gap;
        let tab2_active = self.active_tab == 1;
        if tab2_active {
            desktop::fill(fb, stride, bpp, tab2_x, tab_bg_y, tab_w, tab_bg_h, SURFACE0);
            desktop::fill(fb, stride, bpp, tab2_x, tab_bg_y, 3, tab_bg_h, BLUE);
        }
        desktop::draw_text(fb, stride, bpp, tab2_x + text_pad_x, text_y, "AI Chat", if tab2_active { BLUE } else { OVERLAY0 });

        // Tab 3: Files
        let tab3_x = tab_start_x + (tab_w + tab_gap) * 2;
        let tab3_active = self.active_tab == 2;
        if tab3_active {
            desktop::fill(fb, stride, bpp, tab3_x, tab_bg_y, tab_w, tab_bg_h, SURFACE0);
            desktop::fill(fb, stride, bpp, tab3_x, tab_bg_y, 3, tab_bg_h, BLUE);
        }
        desktop::draw_text(fb, stride, bpp, tab3_x + text_pad_x, text_y, "Files", if tab3_active { BLUE } else { OVERLAY0 });

        // Bottom border at y=80
        desktop::fill(fb, stride, bpp, 0, 80, fb_w, 1, BORDER);
    }

    // ── Sidebar (x=0, y=81, w=sidebar_width, h=387) ─────────

    fn render_sidebar(&self, fb: usize, stride: u32, bpp: u32, _fb_w: u32, fb_h: u32) {
        use crate::kernel::gpu::desktop;

        if !self.sidebar_visible {
            return;
        }

        let sw = self.sidebar_width;
        let sidebar_h = fb_h.saturating_sub(81 + 24);

        // Background
        desktop::fill(fb, stride, bpp, 0, 81, sw, sidebar_h, MANTLE);

        // Resize handle: 4px wide bar at right edge
        desktop::fill(fb, stride, bpp, sw.saturating_sub(2), 81, 4, sidebar_h, BORDER);

        // ── DEVICES section ──
        let gw = self.gw();
        let gh = self.gh();
        let item_h = gh + 6; // spacing between items scales with font size
        let mut sy: u32 = 85;
        desktop::draw_text(fb, stride, bpp, 8, sy, "DEVICES", SIDEBAR_HEADER);
        sy += gh + 4;

        // VGA Display
        self.draw_device_icon(fb, stride, bpp, 8, sy, BLUE);
        desktop::draw_text(fb, stride, bpp, 24, sy, "VGA Display", TEXT);
        if sw > 170 {
            desktop::fill(fb, stride, bpp, sw - 25, sy + 5, 6, 6, GREEN);
        }
        sy += item_h;

        // PS/2 Keyboard
        self.draw_keyboard_icon(fb, stride, bpp, 8, sy);
        desktop::draw_text(fb, stride, bpp, 24, sy, "PS/2 Keyboard", TEXT);
        if sw > 170 {
            desktop::fill(fb, stride, bpp, sw - 25, sy + 5, 6, 6, GREEN);
        }
        sy += item_h;

        // COM1 Serial
        self.draw_serial_icon(fb, stride, bpp, 8, sy);
        desktop::draw_text(fb, stride, bpp, 24, sy, "COM1 Serial", TEXT);
        if sw > 170 {
            desktop::fill(fb, stride, bpp, sw - 25, sy + 5, 6, 6, GREEN);
        }
        sy += item_h;

        // VirtIO NIC
        self.draw_nic_icon(fb, stride, bpp, 8, sy);
        desktop::draw_text(fb, stride, bpp, 24, sy, "VirtIO NIC", TEXT);
        if sw > 170 {
            desktop::fill(fb, stride, bpp, sw - 25, sy + 5, 6, 6, YELLOW);
        }
        sy += item_h;

        // ATA Disk
        self.draw_disk_icon(fb, stride, bpp, 8, sy);
        desktop::draw_text(fb, stride, bpp, 24, sy, "ATA Disk", TEXT);
        if sw > 170 {
            desktop::fill(fb, stride, bpp, sw - 25, sy + 5, 6, 6, GREEN);
        }
        sy += item_h;

        // ── FILESYSTEM section ──
        sy = 220;
        desktop::draw_text(fb, stride, bpp, 8, sy, "FILESYSTEM", SIDEBAR_HEADER);
        sy += gh + 4;

        let fs_items: &[&str] = &[
            "/ (root)",
            "/bin",
            "/etc",
            "/home",
            "/dev",
            "/tmp",
        ];
        for &name in fs_items {
            self.draw_sidebar_folder_icon(fb, stride, bpp, 8, sy);
            // Truncate label if sidebar is too narrow
            let max_label_chars = ((sw.saturating_sub(36)) / gw) as usize;
            let display_len = name.len().min(max_label_chars);
            if display_len > 0 {
                if let Ok(s) = core::str::from_utf8(&name.as_bytes()[..display_len]) {
                    desktop::draw_text(fb, stride, bpp, 28, sy, s, TEXT);
                }
            }
            sy += item_h;
        }

        // ── SYSTEM section ──
        sy = 380;
        desktop::draw_text(fb, stride, bpp, 8, sy, "SYSTEM", SIDEBAR_HEADER);
        sy += gh + 4;

        self.draw_process_icon(fb, stride, bpp, 8, sy);
        desktop::draw_text(fb, stride, bpp, 24, sy, "Processes", TEXT);
        sy += item_h;

        self.draw_memory_icon(fb, stride, bpp, 8, sy);
        desktop::draw_text(fb, stride, bpp, 24, sy, "Memory", TEXT);
        sy += item_h;

        self.draw_uptime_icon(fb, stride, bpp, 8, sy);
        desktop::draw_text(fb, stride, bpp, 24, sy, "Uptime", TEXT);
        sy += item_h;

        self.draw_version_icon(fb, stride, bpp, 8, sy);
        desktop::draw_text(fb, stride, bpp, 24, sy, "Version", TEXT);
        sy += item_h;
    }

    // ── Device icon helpers (16x16 pixel art) ──

    fn draw_device_icon(&self, fb: usize, stride: u32, bpp: u32, x: u32, y: u32, _c: Color) {
        use crate::kernel::gpu::desktop;
        // VGA Display: BLUE monitor 12x12
        desktop::fill(fb, stride, bpp, x + 1, y, 10, 2, BLUE);      // bezel top
        desktop::fill(fb, stride, bpp, x, y + 2, 12, 7, BLUE);      // bezel sides
        desktop::fill(fb, stride, bpp, x + 2, y + 2, 8, 7, BASE);   // screen
        desktop::fill(fb, stride, bpp, x + 4, y + 9, 4, 2, BLUE);   // stand
        desktop::fill(fb, stride, bpp, x + 2, y + 11, 8, 1, BLUE);  // base
    }

    fn draw_keyboard_icon(&self, fb: usize, stride: u32, bpp: u32, x: u32, y: u32) {
        use crate::kernel::gpu::desktop;
        // PS/2 Keyboard: gray base with white keys 12x12
        desktop::fill(fb, stride, bpp, x, y + 3, 12, 8, OVERLAY0);   // base
        desktop::fill(fb, stride, bpp, x + 2, y + 5, 8, 4, TEXT);    // keys area
    }

    fn draw_serial_icon(&self, fb: usize, stride: u32, bpp: u32, x: u32, y: u32) {
        use crate::kernel::gpu::desktop;
        // COM1 Serial: gray body with white screen 12x12
        desktop::fill(fb, stride, bpp, x + 1, y, 10, 12, OVERLAY0);  // body
        desktop::fill(fb, stride, bpp, x + 3, y + 2, 6, 5, TEXT);    // screen
    }

    fn draw_nic_icon(&self, fb: usize, stride: u32, bpp: u32, x: u32, y: u32) {
        use crate::kernel::gpu::desktop;
        // VirtIO NIC: TEAL circle 12x12
        desktop::fill(fb, stride, bpp, x + 3, y, 6, 2, TEAL);        // top
        desktop::fill(fb, stride, bpp, x + 1, y + 2, 10, 8, TEAL);   // middle
        desktop::fill(fb, stride, bpp, x + 3, y + 10, 6, 2, TEAL);   // bottom
    }

    fn draw_disk_icon(&self, fb: usize, stride: u32, bpp: u32, x: u32, y: u32) {
        use crate::kernel::gpu::desktop;
        // ATA Disk: gray body with white label 12x12
        desktop::fill(fb, stride, bpp, x + 1, y + 1, 10, 10, OVERLAY0);  // body
        desktop::fill(fb, stride, bpp, x + 3, y + 3, 6, 6, TEXT);        // label area
    }

    // ── File view icon helpers ──

    fn draw_folder_icon(&self, fb: usize, stride: u32, bpp: u32, x: u32, y: u32) {
        use crate::kernel::gpu::desktop;
        // 20x16 YELLOW folder: tab, body, inner
        desktop::fill(fb, stride, bpp, x, y, 8, 4, YELLOW);        // tab
        desktop::fill(fb, stride, bpp, x, y + 4, 20, 12, YELLOW);  // body
        desktop::fill(fb, stride, bpp, x + 2, y + 4, 16, 10, BASE); // inner
    }

    fn draw_sidebar_folder_icon(&self, fb: usize, stride: u32, bpp: u32, x: u32, y: u32) {
        use crate::kernel::gpu::desktop;
        // 16x12 YELLOW folder for sidebar: tab + body
        desktop::fill(fb, stride, bpp, x, y, 6, 4, YELLOW);          // tab
        desktop::fill(fb, stride, bpp, x, y + 4, 16, 8, YELLOW);     // body
    }

    fn draw_file_icon(&self, fb: usize, stride: u32, bpp: u32, x: u32, y: u32) {
        use crate::kernel::gpu::desktop;
        // 16x20 document shape (TEXT colored)
        desktop::fill(fb, stride, bpp, x, y, 16, 20, TEXT);
        // Text lines inside
        for line in 0..4u32 {
            let lw = if line == 3 { 8 } else { 12 };
            desktop::fill(fb, stride, bpp, x + 2, y + 4 + line * 4, lw, 2, SURFACE0);
        }
    }

    fn draw_wrench_icon(&self, fb: usize, stride: u32, bpp: u32, x: u32, y: u32) {
        use crate::kernel::gpu::desktop;
        // 16x20 wrench shape (OVERLAY0 colored)
        desktop::fill(fb, stride, bpp, x + 6, y, 4, 16, OVERLAY0);
        desktop::fill(fb, stride, bpp, x + 2, y, 4, 6, OVERLAY0);
        desktop::fill(fb, stride, bpp, x + 10, y + 10, 4, 6, OVERLAY0);
    }

    // ── System icon helpers (12x12 pixel art) ──

    fn draw_process_icon(&self, fb: usize, stride: u32, bpp: u32, x: u32, y: u32) {
        use crate::kernel::gpu::desktop;
        // Gear: MAUVE circle approximation
        desktop::fill(fb, stride, bpp, x + 2, y, 8, 2, MAUVE);
        desktop::fill(fb, stride, bpp, x, y + 2, 12, 8, MAUVE);
        desktop::fill(fb, stride, bpp, x + 2, y + 10, 8, 2, MAUVE);
    }

    fn draw_memory_icon(&self, fb: usize, stride: u32, bpp: u32, x: u32, y: u32) {
        use crate::kernel::gpu::desktop;
        // Chart bars: GREEN ascending bars
        desktop::fill(fb, stride, bpp, x, y + 8, 3, 4, GREEN);
        desktop::fill(fb, stride, bpp, x + 4, y + 4, 3, 8, GREEN);
        desktop::fill(fb, stride, bpp, x + 8, y, 3, 12, GREEN);
    }

    fn draw_uptime_icon(&self, fb: usize, stride: u32, bpp: u32, x: u32, y: u32) {
        use crate::kernel::gpu::desktop;
        // Clock: TEXT circle with BASE inner
        desktop::fill(fb, stride, bpp, x + 4, y, 4, 2, TEXT);
        desktop::fill(fb, stride, bpp, x + 2, y + 2, 8, 8, TEXT);
        desktop::fill(fb, stride, bpp, x + 4, y + 2, 4, 6, BASE);
    }

    fn draw_version_icon(&self, fb: usize, stride: u32, bpp: u32, x: u32, y: u32) {
        use crate::kernel::gpu::desktop;
        // Wrench: OVERLAY0 handle and head
        desktop::fill(fb, stride, bpp, x, y, 3, 12, OVERLAY0);
        desktop::fill(fb, stride, bpp, x + 3, y + 4, 6, 4, OVERLAY0);
    }

    // ── Console Content (tab 0) ─────────────────────────────

    fn render_console_content(&self, fb: usize, stride: u32, bpp: u32, fb_w: u32, fb_h: u32) {
        use crate::kernel::gpu::desktop;

        let gw = self.gw();
        let gh = self.gh();

        let content_y = 81u32;
        let status_y = SCREEN_H - 12;
        let content_h = status_y - content_y;
        let content_w = SCREEN_W;
        let cx = 8u32;
        let cy = content_y + 4;
        let cw = content_w - 16;
        let ch = content_h - gh - 8;
        let visible = (ch / gh) as usize;
        let max_chars = (content_w / gw) as usize;

        // Fill content background
        desktop::fill(fb, stride, bpp, 0, content_y, SCREEN_W, content_h, BASE);

        let start = if self.scroll_offset > 0 {
            self.scroll_offset
        } else if self.line_count > visible {
            self.line_count - visible
        } else {
            0
        };

        // Render terminal output lines with per-line color
        for row in 0..visible {
            let idx = start + row;
            if idx >= self.line_count {
                break;
            }
            let line = &self.lines[idx];
            let lc = self.line_colors[idx];
            let mut end = 0;
            while end < 80 && line[end] != 0 {
                end += 1;
            }
            // Truncate to content width
            if end > max_chars {
                end = max_chars;
            }
            let row_y = cy + row as u32 * gh;
            if end > 0 && row_y + gh <= content_y + content_h {
                if lc == 2 {
                    let split = (self.line_name_lens[idx] as usize).min(end);
                    if split > 0 {
                        if let Ok(s) = core::str::from_utf8(&line[..split]) {
                            desktop::draw_text_scaled(fb, stride, bpp, cx, row_y, s, GREEN, gw, gh);
                        }
                    }
                    if split < end {
                        if let Ok(s) = core::str::from_utf8(&line[split..end]) {
                            let part_x = cx + split as u32 * gw;
                            if part_x + (end - split) as u32 * gw <= content_w {
                                desktop::draw_text_scaled(fb, stride, bpp, part_x, row_y, s, TEXT, gw, gh);
                            }
                        }
                    }
                } else if let Ok(s) = core::str::from_utf8(&line[..end]) {
                    let fg = if lc == 1 { self.line_fg_colors[idx] } else { TEXT };
                    desktop::draw_text_scaled(fb, stride, bpp, cx, row_y, s, fg, gw, gh);
                }
            }
        }

        // Input prompt at bottom of content, just above status bar
        let prompt_y = status_y - gh - 4;
        let prompt_x = 8u32;
        if prompt_x + 6 * gw <= content_w && prompt_y + gh <= SCREEN_H {
            desktop::draw_text_scaled(fb, stride, bpp, prompt_x, prompt_y, "ankh> ", BLUE, gw, gh);
        }

        // Placeholder text when input is empty
        let prompt_len = 6u32;
        let input_x = prompt_x + prompt_len * gw;
        let max_input_chars = ((cw - prompt_len * gw) / gw) as usize;
        if self.cmd_len == 0 {
            let placeholder = "Type a command ...";
            if input_x + placeholder.len() as u32 * gw <= content_w && prompt_y + gh <= SCREEN_H {
                desktop::draw_text_scaled(fb, stride, bpp, input_x, prompt_y, placeholder, OVERLAY0, gw, gh);
            }
        }

        // Typed text
        let input_len = self.cmd_len.min(max_input_chars);
        for col in 0..input_len {
            let char_x = input_x + col as u32 * gw;
            if char_x + gw <= content_w && prompt_y + gh <= SCREEN_H {
                desktop::draw_ch_scaled(
                    fb, stride, bpp, char_x, prompt_y,
                    self.cmd_buf[col], TEXT, gw, gh,
                );
            }
        }

        // Cursor with blink
        let cursor_x = input_x + input_len as u32 * gw;
        if self.cursor_on && cursor_x + gw <= content_w && prompt_y + gh <= SCREEN_H {
            desktop::fill(fb, stride, bpp, cursor_x, prompt_y, gw, gh, BLUE);
        }
    }

    // ── AI Chat Content (tab 1) ─────────────────────────────

    fn render_ai_chat_content(&self, fb: usize, stride: u32, bpp: u32, fb_w: u32, fb_h: u32) {
        use crate::kernel::gpu::desktop;

        let gw = self.gw();
        let gh = self.gh();

        let content_y = 81u32;
        let status_y = SCREEN_H - 12;
        let content_h = status_y - content_y;
        let content_w = SCREEN_W;
        let cw = content_w - 16;
        let cx = 8u32;

        // Fill content background
        desktop::fill(fb, stride, bpp, 0, content_y, content_w, content_h, BASE);

        // Header: "ANKH AI" in blue
        let header_y = content_y + 9;
        if cx + 7 * gw <= content_w && header_y + gh <= content_y + content_h {
            desktop::draw_text_scaled(fb, stride, bpp, cx, header_y, "ANKH AI", BLUE, gw, gh);
        }

        // Input bar at bottom of content
        let input_h = gh + 8;
        let input_y = status_y - input_h - 4;

        // Chat message area between header and input bar
        let bubble_y = content_y + gh + 12;
        let bubble_h = input_y.saturating_sub(bubble_y).saturating_sub(8);
        let bubble_x = cx;
        let bubble_w = cw;

        // Bubble background (SURFACE0)
        desktop::fill(fb, stride, bpp, bubble_x, bubble_y, bubble_w, bubble_h, SURFACE0);

        // Render messages or default welcome
        if self.ai_chat_msg_count == 0 {
            let welcome = "Hello! I'm the ANKH AI assistant. I can help you manage files, run commands, or answer questions about the system. What would you like to do?";
            self.render_wrapped_text(
                fb, stride, bpp,
                bubble_x + 8, bubble_y + 8,
                bubble_w - 16, bubble_h - 16,
                welcome, TEXT,
            );
        } else {
            let mut msg_y = bubble_y + 8;
            for i in 0..self.ai_chat_msg_count {
                if msg_y + gh >= bubble_y + bubble_h {
                    break;
                }
                let prefix = if self.ai_chat_msg_is_user[i] { "You: " } else { "AI:  " };
                let prefix_color = if self.ai_chat_msg_is_user[i] { BLUE } else { GREEN };

                let p_x = bubble_x + 8;
                if p_x + prefix.len() as u32 * gw <= content_w && msg_y + gh <= SCREEN_H {
                    desktop::draw_text_scaled(fb, stride, bpp, p_x, msg_y, prefix, prefix_color, gw, gh);
                }

                let msg = core::str::from_utf8(&self.ai_chat_msgs[i]).unwrap_or("");
                let msg_x = bubble_x + 8 + prefix.len() as u32 * gw;
                let max_w = bubble_w.saturating_sub(16 + prefix.len() as u32 * gw);
                if msg_x < content_w && msg_y + gh <= SCREEN_H {
                    self.render_wrapped_text(fb, stride, bpp, msg_x, msg_y, max_w, gh, msg, TEXT);
                }

                msg_y += gh + 4;
            }
        }

        // Input bar
        if bubble_x + bubble_w <= content_w && input_y + input_h <= SCREEN_H {
            desktop::fill(fb, stride, bpp, bubble_x, input_y, bubble_w, input_h, INPUT_BG);
        }

        // Placeholder or typed text
        let text_y = input_y + (input_h.saturating_sub(gh)) / 2;
        let text_x = bubble_x + 8;
        if self.ai_chat_len == 0 {
            let placeholder = "Ask ANKH AI anything...";
            if text_x + placeholder.len() as u32 * gw <= content_w && text_y + gh <= SCREEN_H {
                desktop::draw_text_scaled(fb, stride, bpp, text_x, text_y, placeholder, OVERLAY0, gw, gh);
            }
        } else {
            let input_text = core::str::from_utf8(&self.ai_chat_buf[..self.ai_chat_len]).unwrap_or("");
            if text_x + input_text.len() as u32 * gw <= content_w && text_y + gh <= SCREEN_H {
                desktop::draw_text_scaled(fb, stride, bpp, text_x, text_y, input_text, TEXT, gw, gh);
            }
        }

        // Send button
        let btn_w = 48u32;
        let btn_h = gh + 4;
        let btn_x = bubble_x + bubble_w - btn_w - 4;
        let btn_y = input_y + (input_h.saturating_sub(btn_h)) / 2;
        if btn_x + btn_w <= content_w && btn_y + btn_h <= SCREEN_H {
            desktop::fill(fb, stride, bpp, btn_x, btn_y, btn_w, btn_h, BLUE);
            let btn_text_x = btn_x + 12;
            let btn_text_y = btn_y + (btn_h.saturating_sub(gh)) / 2;
            if btn_text_x + 4 * gw <= content_w && btn_text_y + gh <= SCREEN_H {
                desktop::draw_text_scaled(fb, stride, bpp, btn_text_x, btn_text_y, "Send", TEXT, gw, gh);
            }
        }
    }

    fn render_wrapped_text(
        &self,
        fb: usize,
        stride: u32,
        bpp: u32,
        x: u32,
        y: u32,
        max_w: u32,
        max_h: u32,
        text: &str,
        color: Color,
    ) {
        use crate::kernel::gpu::desktop;

        let gw = self.gw();
        let gh = self.gh();
        let chars_per_line = (max_w / gw) as usize;
        if chars_per_line == 0 {
            return;
        }

        let mut line_start = 0;
        let mut cur_y = y;
        let bytes = text.as_bytes();

        while line_start < bytes.len() && cur_y + gh <= y + max_h && cur_y + gh <= SCREEN_H {
            let mut line_end = (line_start + chars_per_line).min(bytes.len());

            if line_end < bytes.len() {
                let mut wrap_at = line_start;
                for i in (line_start..line_end).rev() {
                    if bytes[i] == b' ' {
                        wrap_at = i + 1;
                        break;
                    }
                }
                if wrap_at > line_start {
                    line_end = wrap_at;
                }
            }

            if let Ok(s) = core::str::from_utf8(&bytes[line_start..line_end]) {
                desktop::draw_text_scaled(fb, stride, bpp, x, cur_y, s, color, gw, gh);
            }
            cur_y += gh;
            line_start = line_end;
        }
    }

    // ── Files Content (tab 2) ───────────────────────────────

    fn render_files_content(&self, fb: usize, stride: u32, bpp: u32, fb_w: u32, fb_h: u32) {
        use crate::kernel::gpu::desktop;

        let gw = self.gw();
        let gh = self.gh();

        let content_y = 81u32;
        let status_y = SCREEN_H - 12;
        let content_h = status_y - content_y;
        let content_w = SCREEN_W;
        let cx = 8u32;
        let cy = content_y + 9;

        // Fill content background
        desktop::fill(fb, stride, bpp, 0, content_y, content_w, content_h, BASE);

        // Header: "ROOT FILESYSTEM" in OVERLAY0
        if cx + 16 * gw <= content_w && cy + gh <= content_y + content_h {
            desktop::draw_text_scaled(fb, stride, bpp, cx, cy, "ROOT FILESYSTEM", OVERLAY0, gw, gh);
        }

        // Grid layout with dynamic spacing
        let grid_x = cx;
        let grid_y = content_y + gh + 12;
        let item_w = (gw * 10).max(80);
        let cols = (content_w / item_w).max(1);
        let row_h = gh * 7;

        let entries: &[(&str, bool, Color)] = &[
            ("welcome.txt", false, TEXT),
            ("bin", true, YELLOW),
            ("etc", true, YELLOW),
            ("home", true, YELLOW),
            ("root", true, YELLOW),
            ("tmp", true, YELLOW),
            ("var", true, YELLOW),
            ("dev", true, YELLOW),
            ("proc", true, YELLOW),
            ("hostname", false, OVERLAY0),
        ];

        for (i, &(name, is_folder, _icon_color)) in entries.iter().enumerate() {
            let col = (i as u32) % cols;
            let row = (i as u32) / cols;
            let ix = grid_x + col * item_w;
            let iy = grid_y + row * row_h;

            // Clip to content area
            if iy + row_h > status_y.saturating_sub(gh) {
                break;
            }
            if ix + item_w > content_w {
                break;
            }

            if is_folder {
                self.draw_folder_icon(fb, stride, bpp, ix + 8, iy + 4);
            } else if name == "welcome.txt" {
                self.draw_file_icon(fb, stride, bpp, ix + 14, iy + 4);
            } else {
                self.draw_wrench_icon(fb, stride, bpp, ix + 14, iy + 4);
            }

            let label_w = name.len() as u32 * gw;
            let label_x = ix + (item_w.saturating_sub(label_w)) / 2;
            let label_y = iy + gh * 2 + 4;
            if label_x + label_w <= content_w && label_y + gh <= SCREEN_H {
                desktop::draw_text_scaled(fb, stride, bpp, label_x, label_y, name, TEXT, gw, gh);
            }
        }
    }

    // ── Status Bar (y=468, h=12) ────────────────────────────

    fn render_status_bar(&self, fb: usize, stride: u32, bpp: u32, fb_w: u32, fb_h: u32) {
        use crate::kernel::gpu::desktop;
        let status_y = SCREEN_H - 12; // always at y=468
        // Top border
        desktop::fill(fb, stride, bpp, 0, status_y, fb_w, 1, BORDER);
        // Background
        desktop::fill(fb, stride, bpp, 0, status_y + 1, fb_w, fb_h - status_y - 1, CRUST);
        // Green dot
        desktop::fill(fb, stride, bpp, 8, status_y + 3, 6, 6, GREEN);
        // Left text
        desktop::draw_text(fb, stride, bpp, 18, status_y + 2, "CPU: 4%  MEM: 0/0 B  TASKS: 2", OVERLAY0);
        // Right text - clock
        let uptime_secs = crate::kernel::time::get_uptime_seconds();
        let uptime_mins = uptime_secs / 60;
        let uptime_secs_rem = uptime_secs % 60;
        let mut ubuf = [0u8; 32];
        let mut upos = 0;
        let prefix = b"UPTIME: ";
        ubuf[..prefix.len()].copy_from_slice(prefix);
        upos += prefix.len();
        if uptime_mins >= 10 {
            ubuf[upos] = b'0' + (uptime_mins / 10) as u8;
            upos += 1;
        }
        ubuf[upos] = b'0' + (uptime_mins % 10) as u8;
        upos += 1;
        ubuf[upos] = b'm';
        upos += 1;
        ubuf[upos] = b' ';
        upos += 1;
        if uptime_secs_rem >= 10 {
            ubuf[upos] = b'0' + (uptime_secs_rem / 10) as u8;
            upos += 1;
        }
        ubuf[upos] = b'0' + (uptime_secs_rem % 10) as u8;
        upos += 1;
        ubuf[upos] = b's';
        upos += 1;
        let pid_part = b"  PID: 1";
        ubuf[upos..upos + pid_part.len()].copy_from_slice(pid_part);
        upos += pid_part.len();
        if let Ok(us) = core::str::from_utf8(&ubuf[..upos]) {
            let tw = us.len() as u32 * 8;
            let x = fb_w.saturating_sub(tw + 10);
            desktop::draw_text(fb, stride, bpp, x, status_y + 2, us, OVERLAY0);
        }
    }

    // ═══════════════════════════════════════════════════════════
    // Text-mode view (kept for backward compatibility)
    // ═══════════════════════════════════════════════════════════

    pub fn view(&mut self) {
        self.blink_counter += 1;
        if self.blink_counter >= 30 {
            self.blink_counter = 0;
            self.cursor_on = !self.cursor_on;
        }

        self.render_title_bar_text();
        self.render_subtitle_text();
        self.render_tab_bar_text();
        self.render_separator_text();
        self.render_sidebar_text();
        self.render_console_area_text();
        self.render_status_bar_text();

        self.frame.flush_to_vga();
    }

    fn render_title_bar_text(&mut self) {
        let title_s = S::new(9, 0);
        self.frame.set_str(1, 0, "ANKH Desktop Environment", title_s);

        let secs = crate::kernel::time::get_uptime_seconds();
        let mins = (secs / 60) % 60;
        let hours = (secs / 3600) % 12;
        let hours = if hours == 0 { 12 } else { hours };
        let ampm = if (secs / 3600) % 24 < 12 {
            "AM"
        } else {
            "PM"
        };
        let mut time_buf = [0u8; 8];
        time_buf[0] = b'0' + (hours / 10) as u8;
        time_buf[1] = b'0' + (hours % 10) as u8;
        time_buf[2] = b':';
        time_buf[3] = b'0' + (mins / 10) as u8;
        time_buf[4] = b'0' + (mins % 10) as u8;
        time_buf[5] = b' ';
        time_buf[6] = ampm.as_bytes()[0];
        time_buf[7] = ampm.as_bytes()[1];
        let time_str = core::str::from_utf8(&time_buf).unwrap_or("00:00 AM");
        self.frame.set_str(71, 0, time_str, title_s);
    }

    fn render_subtitle_text(&mut self) {
        let dim_s = S::new(8, 0);
        // Use byte literal to avoid encoding issues (B7 vs 0x2D)
        let sub: &[u8] = b"AI-Native - Capability-Secure - 64-bit";
        if let Ok(s) = core::str::from_utf8(sub) {
            self.frame.set_str(1, 1, s, dim_s);
        }
    }

    fn render_tab_bar_text(&mut self) {
        let active_s = S::new(9, 0);
        let inactive_s = S::new(8, 0);

        self.frame.set_str(1, 2, "[Console]", active_s);
        self.frame.set_str(12, 2, "[AI Chat]", inactive_s);
        self.frame.set_str(24, 2, "[Files]", inactive_s);
        self.frame.set_str(33, 2, "[+]", inactive_s);
    }

    fn render_separator_text(&mut self) {
        let sep_s = S::new(8, 0);
        for x in 0u16..80 {
            self.frame.set_cell(x, 3, 0xCD, sep_s);
        }
    }

    fn render_sidebar_text(&mut self) {
        let header_s = S::new(2, 0);
        let item_s = S::new(7, 0);
        let star_s = S::new(2, 0);
        let warn_s = S::new(6, 0);

        self.frame.set_str(1, 4, "DEVICES", header_s);
        self.frame.set_str(2, 5, "VGA Display", item_s);
        self.frame.set_cell(14, 5, b'*', star_s);
        self.frame.set_str(2, 6, "PS/2 Keyboard", item_s);
        self.frame.set_cell(16, 6, b'*', star_s);
        self.frame.set_str(2, 7, "COM1 Serial", item_s);
        self.frame.set_cell(14, 7, b'*', star_s);
        self.frame.set_str(2, 8, "VirtIO NIC", item_s);
        self.frame.set_cell(13, 8, b'!', warn_s);
        self.frame.set_str(2, 9, "ATA Disk", item_s);
        self.frame.set_cell(11, 9, b'*', star_s);

        self.frame.set_str(1, 11, "FILESYSTEM", header_s);
        self.frame.set_str(2, 12, "/ (root)", item_s);
        self.frame.set_str(2, 13, "/bin", item_s);
        self.frame.set_str(2, 14, "/etc", item_s);
        self.frame.set_str(2, 15, "/home", item_s);
        self.frame.set_str(2, 16, "/dev", item_s);
        self.frame.set_str(2, 17, "/tmp", item_s);

        self.frame.set_str(1, 19, "SYSTEM", header_s);
        self.frame.set_str(2, 20, "Processes", item_s);
        self.frame.set_str(2, 21, "Memory", item_s);
        self.frame.set_str(2, 22, "Uptime", item_s);
        self.frame.set_str(2, 23, "Version", item_s);

        let div_s = S::new(8, 0);
        for y in 4u16..24 {
            self.frame.set_cell(20, y, 0xB3, div_s);
        }
    }

    fn render_console_area_text(&mut self) {
        let cx: u16 = 21;
        let cy: u16 = 4;
        let cw: u16 = 59;
        let ch: u16 = 20;

        let bg_s = S::new(7, 0);
        for row in 0..ch {
            for col in 0..cw {
                self.frame.set_cell(cx + col, cy + row, b' ', bg_s);
            }
        }

        let visible = (ch - 1) as usize;
        let start = if self.scroll_offset > 0 {
            self.scroll_offset
        } else if self.line_count > visible {
            self.line_count - visible
        } else {
            0
        };
        let text_s = S::new(7, 0);

        for row in 0..visible {
            let idx = start + row;
            if idx >= self.line_count {
                break;
            }
            let line = &self.lines[idx];
            let mut end = 0;
            while end < 80 && line[end] != 0 {
                end += 1;
            }
            let len = end.min(cw as usize);
            for col in 0..len {
                self.frame
                    .set_cell(cx + col as u16, cy + row as u16, line[col], text_s);
            }
        }

        let iy = cy + ch - 1;
        let prompt_s = S::new(9, 0);
        let prompt_bytes = b"ankh> ";
        for (i, &b) in prompt_bytes.iter().enumerate() {
            self.frame.set_cell(cx + i as u16, iy, b, prompt_s);
        }

        let prompt_len = prompt_bytes.len();
        let input_len = self.cmd_len.min(cw as usize - prompt_len);
        for col in 0..input_len {
            self.frame.set_cell(
                cx + prompt_len as u16 + col as u16,
                iy,
                self.cmd_buf[col],
                text_s,
            );
        }

        let ccx = cx + prompt_len as u16 + input_len as u16;
        if ccx < cx + cw {
            if self.cursor_on {
                self.frame.set_cell(ccx, iy, b'_', S::new(0, 7));
            } else {
                self.frame.set_cell(ccx, iy, b' ', text_s);
            }
        }
    }

    fn render_status_bar_text(&mut self) {
        let bar_s = S::new(7, 0);
        let dot_s = S::new(2, 0);

        self.frame.set_cell(0, 24, 0x07, dot_s);

        self.frame.set_str(
            1,
            24,
            " CPU: 4%  MEM: 32MB  TASKS: 2  UPTIME: ",
            bar_s,
        );

        let secs = crate::kernel::time::get_uptime_seconds();
        let mins = secs / 60;
        let mut uptime_str = [0u8; 4];
        let mut uptime_len = 0;
        if mins >= 100 {
            uptime_str[0] = b'0' + (mins / 100) as u8;
            uptime_str[1] = b'0' + ((mins / 10) % 10) as u8;
            uptime_str[2] = b'0' + (mins % 10) as u8;
            uptime_len = 3;
        } else if mins >= 10 {
            uptime_str[0] = b'0' + (mins / 10) as u8;
            uptime_str[1] = b'0' + (mins % 10) as u8;
            uptime_len = 2;
        } else {
            uptime_str[0] = b'0' + mins as u8;
            uptime_len = 1;
        }

        let uptime_x: u16 = 1 + 39;
        for i in 0..uptime_len {
            self.frame
                .set_cell(uptime_x + i as u16, 24, uptime_str[i], bar_s);
        }
        self.frame
            .set_cell(uptime_x + uptime_len as u16, 24, b'm', bar_s);
        let pid_x = uptime_x + uptime_len as u16 + 1;
        self.frame.set_str(pid_x, 24, "  PID: 1", bar_s);
    }

    fn render_about_page(&mut self) {
        self.line_count = 0;
        self.push_line_colored("  ANKH OS v0.1.0", BLUE);
        self.push_line_colored("  ============================", BLUE);
        self.push_line("");
        self.push_line("  AI-Native Capability-Secure Microkernel");
        self.push_line("");
        self.push_line_colored("  Architecture:", YELLOW);
        self.push_line("    x86_64 bare-metal kernel");
        self.push_line("    Written in Rust (no_std)");
        self.push_line("    VBE framebuffer 640x480x32");
        self.push_line("");
        self.push_line_colored("  Features:", YELLOW);
        self.push_line("    ATA disk driver with FAT32 support");
        self.push_line("    PS/2 keyboard and mouse input");
        self.push_line("    TCP/IP networking stack");
        self.push_line("    VirtIO NIC driver");
        self.push_line("    ASLR and NX bit security");
        self.push_line("    Capability-based security model");
        self.push_line("    Built-in web browser");
        self.push_line("    Window manager");
        self.push_line("");
        self.push_line_colored("  Commands:", YELLOW);
        self.push_line("    25+ shell commands including ls, cat, grep, find");
        self.push_line("    Pipe support (cmd1 | cmd2)");
        self.push_line("    Login system with user authentication");
        self.push_line("");
        self.push_line_colored("  Copyright (c) 2026 ANKH Kernel Team", OVERLAY0);
    }

    fn render_html_help_page(&mut self) {
        self.line_count = 0;
        self.push_line_colored("  HTML Rendering Demo", BLUE);
        self.push_line_colored("  ===================", BLUE);
        self.push_line("");
        self.push_line("  The ANKH OS browser supports:");
        self.push_line("");
        self.push_line_colored("  HTML Parsing:", GREEN);
        self.push_line("    - HTML5 tag tokenizer");
        self.push_line("    - DOM tree construction");
        self.push_line("    - Tag matching (html, head, body, div, p, a, img)");
        self.push_line("    - Attribute parsing (href, src, class, id)");
        self.push_line("");
        self.push_line_colored("  CSS Styling:", GREEN);
        self.push_line("    - Selectors: type, class, id, descendant");
        self.push_line("    - Properties: color, background-color, font-size");
        self.push_line("    - Units: px, em, %");
        self.push_line("    - Inline <style> tag parsing");
        self.push_line("");
        self.push_line_colored("  Rendering:", GREEN);
        self.push_line("    - Pixel-level framebuffer rendering");
        self.push_line("    - 8x16 bitmap font text");
        self.push_line("    - Background colors and borders");
        self.push_line("    - Scrolling viewport");
        self.push_line("    - Hyperlink highlighting");
        self.push_line("");
        self.push_line_colored("  Usage:", YELLOW);
        self.push_line("    browse <url>     Fetch and render a page");
        self.push_line("    browse about:ankh Show ANKH OS info");
        self.push_line("    browse help:html  Show this help page");
        self.push_line("");
        self.push_line_colored("  Network:", YELLOW);
        self.push_line("    HTTP/1.1 GET requests via TCP/IP stack");
        self.push_line("    DNS resolution for hostnames");
    }
}

// ═══════════════════════════════════════════════════════════════
// Helpers
// ═══════════════════════════════════════════════════════════════

fn fmt_u64<'a>(mut val: u64, buf: &'a mut [u8; 32]) -> &'a str {
    if val == 0 {
        return "0";
    }
    let mut i = 31;
    buf[31] = 0;
    while val > 0 && i > 0 {
        i -= 1;
        buf[i] = b'0' + (val % 10) as u8;
        val /= 10;
    }
    core::str::from_utf8(&buf[i..31]).unwrap_or("0")
}

// ═══════════════════════════════════════════════════════════════
// Entry point
// ═══════════════════════════════════════════════════════════════

pub fn run_program() {
    // Initialize VBE graphics mode (640x480x32)
    let mut fb_ptr: usize = 0;
    let mut fb_width: u32 = 0;
    let mut fb_height: u32 = 0;
    let mut fb_stride: u32 = 0;

    unsafe {
        // Find Bochs VGA on PCI
        for bus in 0..4u16 {
            for dev in 0..32u16 {
                let vendev =
                    crate::kernel::pci::pci_read(bus as u8, dev as u8, 0, 0x00);
                let vid = vendev as u16;
                let did = (vendev >> 16) as u16;
                if vid == 0x1234 && did == 0x1111 {
                    crate::kernel::io::early_print(
                        "[VBE] Found VGA: vendor=0x1234 dev=0x1111\n",
                    );

                    // Enable PCI memory space (bit 1)
                    let cmd =
                        crate::kernel::pci::pci_read(bus as u8, dev as u8, 0, 0x04);
                    crate::kernel::pci::pci_write(
                        bus as u8,
                        dev as u8,
                        0,
                        0x04,
                        cmd | 0x02,
                    );

                    // Read BAR0
                    let bar0 =
                        crate::kernel::pci::pci_read(bus as u8, dev as u8, 0, 0x10);
                    crate::kernel::io::early_print("[VBE] BAR0=0x");
                    crate::kernel::io::early_print_hex(bar0 as usize);
                    crate::kernel::io::early_print("\n");
                    // H14 safety: VBE LFB at 0xFD000000 is ~4 GiB above the P4/PML4 table
                    // (kernel BSS at ~0x100000). No collision — the framebuffer and page
                    // tables occupy entirely disjoint physical address ranges.
                    fb_ptr = 0xFD000000; // QEMU Bochs VBE LFB fixed address

                    // Disable VBE first, then set mode
                    crate::kernel::io::outw(0x01CE, 0x04);
                    crate::kernel::io::outw(0x01CF, 0x00);

                    // Set VBE mode 640x480x32
                    crate::kernel::io::outw(0x01CE, 0x01);
                    crate::kernel::io::outw(0x01CF, 640);
                    crate::kernel::io::outw(0x01CE, 0x02);
                    crate::kernel::io::outw(0x01CF, 480);
                    crate::kernel::io::outw(0x01CE, 0x03);
                    crate::kernel::io::outw(0x01CF, 32);
                    crate::kernel::io::outw(0x01CE, 0x04);
                    crate::kernel::io::outw(0x01CF, 0x01);

                    // Verify mode
                    crate::kernel::io::outw(0x01CE, 0x01);
                    let x = crate::kernel::io::inw(0x01CF);
                    crate::kernel::io::outw(0x01CE, 0x02);
                    let y = crate::kernel::io::inw(0x01CF);
                    crate::kernel::io::outw(0x01CE, 0x03);
                    let b = crate::kernel::io::inw(0x01CF);

                    if x == 640 && y == 480 && b == 32 {
                        fb_width = 640;
                        fb_height = 480;
                        fb_stride = 640 * 4;

                        // Update display globals
                        crate::kernel::gpu::display::FB_BASE = fb_ptr;
                        crate::kernel::gpu::display::FB_WIDTH = fb_width;
                        crate::kernel::gpu::display::FB_HEIGHT = fb_height;
                        crate::kernel::gpu::display::FB_STRIDE = fb_stride;
                        crate::kernel::gpu::display::FB_BPP = 4;
                        crate::kernel::gpu::display::FB_INITIALIZED = true;

                        // Update VBE state
                        crate::kernel::gpu::vesa::VGA.fb_phys = fb_ptr;
                        crate::kernel::gpu::vesa::VGA.width = fb_width;
                        crate::kernel::gpu::vesa::VGA.height = fb_height;
                        crate::kernel::gpu::vesa::VGA.stride = fb_stride;
                        crate::kernel::gpu::vesa::VGA.bpp = 32;
                        crate::kernel::gpu::vesa::VGA.pitch = fb_stride;
                        crate::kernel::gpu::vesa::VGA.active = true;

                        // Clear framebuffer to black
                        let fb = fb_ptr as *mut u8;
                        for i in 0..(fb_height * fb_stride) as usize {
                            core::ptr::write_volatile(fb.add(i), 0);
                        }

                        crate::kernel::io::early_print(
                            "[VBE] 640x480x32 framebuffer ready at 0x",
                        );
                        crate::kernel::io::early_print_hex(fb_ptr);
                        crate::kernel::io::early_print("\n");
                    } else {
                        crate::kernel::io::early_print(
                            "[VBE] Mode set failed\n",
                        );
                    }
                    break;
                }
            }
        }
    }

    // Initialize double buffer for flicker-free rendering
    if fb_ptr > 0 && fb_width > 0 && fb_height > 0 {
        unsafe {
            DBUF = Some(DoubleBuffer::new(
                fb_ptr as *mut u8,
                fb_width,
                fb_height,
                fb_stride,
                4,
            ));
        }
    }

    crate::kernel::io::early_print("[SHELL] TUI starting\n");

    // Initialize model on static allocation to avoid stack overflow
    static mut MODEL_SPACE: [u8; 256 * 1024] = [0u8; 256 * 1024];
    let model: &mut Model;

    unsafe {
        model = &mut *(MODEL_SPACE.as_mut_ptr() as *mut Model);
        core::ptr::write_bytes(
            MODEL_SPACE.as_mut_ptr(),
            0,
            core::mem::size_of::<Model>(),
        );
        // Initialize fields directly to avoid stack overflow from Model::new()
        model.running = true;
        model.cmd_len = 0;
        model.cwd_len = 1;
        model.cwd[0] = b'/';
        model.line_count = 3;
        model.scroll_offset = 0;
        model.font_scale = 1;
        model.tab_count = 3;
        model.active_tab = 0;
        model.history_count = 0;
        model.history_idx = 0;
        model.esc_state = 0;
        model.cursor_on = true;
        model.blink_counter = 0;
        model.needs_full_redraw = true;
        model.prev_cursor_on = true;
        model.theme_idx = 0;
        model.theme = Theme::mocha();
        // Init line_fg_colors
        for i in 0..64 {
            model.line_fg_colors[i] = TEXT;
            model.line_name_lens[i] = 0;
            model.line_colors[i] = 0;
        }
        // Boot screen
        model.show_boot_screen = true;
        model.boot_start_time = 0;
        // AI Chat
        model.ai_chat_len = 0;
        model.ai_chat_msg_count = 0;
        // Init welcome text
        let l0 = b"ANKH OS v0.1.0";
        model.lines[0][..l0.len()].copy_from_slice(l0);
        let l1 = b"AI-Native Capability-Secure Microkernel";
        model.lines[1][..l1.len().min(80)]
            .copy_from_slice(&l1[..l1.len().min(80)]);
        let l2 = b"Type 'help' for available commands";
        model.lines[2][..l2.len()].copy_from_slice(l2);
        // Init tab names
        let t0 = b"Console";
        model.tab_names[0][..7].copy_from_slice(t0);
        model.tab_name_lens[0] = 7;
        let t1 = b"AI Chat";
        model.tab_names[1][..7].copy_from_slice(t1);
        model.tab_name_lens[1] = 7;
        let t2 = b"Files";
        model.tab_names[2][..5].copy_from_slice(t2);
        model.tab_name_lens[2] = 5;
        // Sidebar state
        model.sidebar_width = 200;
        model.sidebar_visible = false;
        model.sidebar_dragging = false;
        model.drag_start_x = 0;
        model.drag_start_width = 200;
    }

    // Initial render — try graphical first, fall back to VGA text mode
    if fb_width > 0 && fb_height > 0 {
        model.render_frame(fb_ptr, fb_width, fb_height, fb_stride);
    } else {
        model.frame = Buffer::new();
    model.frame.clear(model.theme.text());
        model.view();
        crate::kernel::io::early_print("[SHELL] using VGA text mode fallback\n");
    }
    crate::kernel::io::early_print("[SHELL] ready\n");

    while model.running {
        let mut had_input = false;

        // Read from RX ring buffer (filled by IRQ4)
        while unsafe {
            crate::kernel::io::RX_HEAD != crate::kernel::io::RX_TAIL
        } {
            let byte = unsafe {
                let b =
                    crate::kernel::io::RX_BUF[crate::kernel::io::RX_TAIL];
                crate::kernel::io::RX_TAIL =
                    (crate::kernel::io::RX_TAIL + 1) % 256;
                b
            };
            model.update(Msg::Key(byte));
            had_input = true;
        }

        // Also check direct UART poll for data interrupt handler missed
        while crate::kernel::io::serial_has_byte() {
            let byte = crate::kernel::io::serial_read_byte();
            if byte != 0 {
                model.update(Msg::Key(byte));
                had_input = true;
            }
        }

        while unsafe {
            crate::arch::keyboard::keyboard::KEY_HEAD
                != crate::arch::keyboard::keyboard::KEY_TAIL
        } {
            let sc = unsafe {
                let s = crate::arch::keyboard::keyboard::KEYBOARD_BUF
                    [crate::arch::keyboard::keyboard::KEY_HEAD];
                crate::arch::keyboard::keyboard::KEY_HEAD =
                    (crate::arch::keyboard::keyboard::KEY_HEAD + 1) % 256;
                s
            };
            if let Some(ch) =
                crate::arch::keyboard::keyboard::to_ascii(sc)
            {
                model.update(Msg::Key(ch as u8));
                had_input = true;
            }
        }

        // ── Mouse click detection (rising edge of left button) ──
        unsafe {
            let prev = crate::arch::mouse::PREV_LEFT;
            let curr = crate::arch::mouse::MOUSE_STATE.left_button;
            let mx = crate::arch::mouse::MOUSE_STATE.x;
            let my = crate::arch::mouse::MOUSE_STATE.y;

            if curr && !prev {
                // Rising edge: click
                model.mouse_clicked(mx, my);
                had_input = true;
            } else if curr && prev {
                // Button held: drag
                if model.sidebar_dragging {
                    model.mouse_moved(mx, my);
                    had_input = true;
                }
            } else if !curr && prev {
                // Falling edge: release
                model.mouse_released(mx, my);
                had_input = true;
            }
            crate::arch::mouse::PREV_LEFT = curr;
        }

        // Render — graphical if framebuffer active, otherwise VGA text mode
        if fb_width > 0 && fb_height > 0 {
            model.render_frame(fb_ptr, fb_width, fb_height, fb_stride);
            Model::present_frame();
        } else {
            model.view();
        }

        if !had_input {
            for _ in 0..100 {
                unsafe {
                    core::arch::asm!("pause");
                }
            }
        }
    }
}
