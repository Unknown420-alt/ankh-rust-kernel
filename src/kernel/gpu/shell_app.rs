//! Shell App — desktop + terminal window + keyboard input
//!
//! In VGA graphics mode: renders desktop wallpaper, taskbar, window frame, terminal inside.
//! In text mode: renders terminal to VGA text buffer (test compatible).

use crate::kernel::gpu::terminal::TerminalWidget;
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::{desktop, display, font, theme, vesa};

const CMD_BUF_SIZE: usize = 256;
const CWD_SIZE: usize = 64;

fn serial_print(s: &str) {
    crate::kernel::io::early_print(s);
}

pub struct ShellApp {
    pub terminal: TerminalWidget,
    pub cmd_buf: [u8; CMD_BUF_SIZE],
    pub cmd_len: usize,
    pub running: bool,
    pub cwd: [u8; CWD_SIZE],
}

impl ShellApp {
    pub fn new() -> Self {
        let mut terminal = TerminalWidget::new(0.0, 0.0, 80, 25);
        terminal.write_str("ANKH OS v0.1.0\n", 0x0B, 0x00);
        terminal.write_str("Type 'help' for commands\n\n", 0x07, 0x00);

        let mut cwd = [0u8; CWD_SIZE];
        cwd[0] = b'/';

        ShellApp { terminal, cmd_buf: [0u8; CMD_BUF_SIZE], cmd_len: 0, running: true, cwd }
    }

    fn cwd_str(&self) -> &str {
        let mut len = 0;
        while len < CWD_SIZE && self.cwd[len] != 0 { len += 1; }
        unsafe { core::str::from_utf8_unchecked(&self.cwd[..len]) }
    }

    fn cmd_push(&mut self, ch: u8) {
        if self.cmd_len < CMD_BUF_SIZE { self.cmd_buf[self.cmd_len] = ch; self.cmd_len += 1; }
    }

    fn cmd_pop(&mut self) -> bool {
        if self.cmd_len > 0 { self.cmd_len -= 1; true } else { false }
    }

    fn cmd_clear(&mut self) { self.cmd_len = 0; }

    fn prompt(&mut self) {
        let mut buf = [0u8; CWD_SIZE];
        let mut len = 0;
        while len < CWD_SIZE && self.cwd[len] != 0 { buf[len] = self.cwd[len]; len += 1; }
        buf[len] = b'>'; buf[len+1] = b' '; buf[len+2] = 0;
        self.terminal.write_str(
            unsafe { core::str::from_utf8_unchecked(&buf[..len+2]) }, 0x0A, 0x00);
        // Serial echo
        serial_print(unsafe { core::str::from_utf8_unchecked(&self.cwd[..len]) });
        serial_print("> ");
    }

    /// Render one frame — graphics mode gets desktop + window, text mode gets terminal only.
    pub fn render(&mut self) {
        if vesa::is_graphics() {
            self.render_graphics();
        } else {
            self.terminal.render();
        }
    }

    fn render_graphics(&mut self) {
        let fb_base = unsafe { display::FB_BASE };
        let w = unsafe { display::FB_WIDTH };
        let h = unsafe { display::FB_HEIGHT };
        let stride = unsafe { display::FB_STRIDE };
        let bpp = unsafe { display::FB_BPP };
        if fb_base == 0 || w == 0 { return; }

        // Draw desktop wallpaper + taskbar
        desktop::render_desktop(fb_base, w, h, stride, bpp);

        // Terminal window: centered, 640x400 area (80 cols x 25 rows x 8x16 font)
        let win_w = 642u32; // +2 for borders
        let win_h = 430u32; // 28 title + 400 content + 2 borders
        let win_x = (w - win_w) / 2;
        let win_y = 10u32;

        // Draw window frame, get content area bounds
        let (cx, cy, _cw, _ch) = desktop::draw_window_frame(
            fb_base, stride, bpp, win_x, win_y, win_w, win_h, "Terminal", true);

        // Draw taskbar tab
        desktop::draw_taskbar_tab(fb_base, stride, bpp, w, h, "Terminal", true);

        // Render terminal content into window by writing font glyphs directly
        self.render_terminal_in_region(fb_base, cx, cy, stride, bpp);
    }

    /// Render terminal screen buffer as font glyphs into a framebuffer region.
    fn render_terminal_in_region(&self, fb_base: usize, region_x: u32, region_y: u32, stride: u32, bpp: u32) {
        // Fill terminal area with dark background
        for dy in 0..400u32 {
                for dx in 0..640u32 {
                    let px = region_x + dx;
                    let py = region_y + dy;
                    let off = (py as usize * stride as usize + px as usize * bpp as usize) as usize;
                    unsafe {
                        core::ptr::write_volatile((fb_base + off) as *mut u8, theme::TERM_BG.b);
                        core::ptr::write_volatile((fb_base + off + 1) as *mut u8, theme::TERM_BG.g);
                        core::ptr::write_volatile((fb_base + off + 2) as *mut u8, theme::TERM_BG.r);
                        if bpp >= 4 {
                            core::ptr::write_volatile((fb_base + off + 3) as *mut u8, 0xFF);
                        }
                    }
                }
            }

        for vis_row in 0..self.terminal.rows {
            let buf_row = vis_row + self.terminal.scroll_offset;
            for col in 0..self.terminal.cols {
                let (ch, fg_attr, _bg_attr) = if buf_row < self.terminal.rows {
                    self.terminal.screen[buf_row][col]
                } else {
                    (b' ', 0x07, 0x00)
                };
                if ch == b' ' && fg_attr == 0x07 { continue; }

                let fg = match fg_attr & 0x0F {
                    0x00 => Color::rgb(0, 0, 0),
                    0x01 => Color::rgb(0, 0, 170),
                    0x02 => Color::rgb(0, 170, 0),
                    0x03 => Color::rgb(0, 170, 170),
                    0x04 => Color::rgb(170, 0, 0),
                    0x05 => Color::rgb(170, 0, 170),
                    0x06 => Color::rgb(170, 85, 0),
                    0x07 => theme::TERM_FG,
                    0x08 => Color::rgb(85, 85, 85),
                    0x09 => Color::rgb(85, 85, 255),
                    0x0A => theme::TERM_PROMPT,
                    0x0B => theme::TERM_HEADER,
                    0x0C => theme::TERM_ERROR,
                    0x0D => Color::rgb(255, 85, 255),
                    0x0E => Color::rgb(255, 255, 85),
                    0x0F => Color::rgb(255, 255, 255),
                    _ => theme::TERM_FG,
                };

                let px = region_x + col as u32 * font::GLYPH_W;
                let py = region_y + vis_row as u32 * font::GLYPH_H;
                if py + font::GLYPH_H > region_y + 400 { continue; }

                let glyph = &font::FONT_8X16[(ch as usize) & 127];
                for row in 0..font::GLYPH_H {
                    let bits = glyph[row as usize];
                    for bit in 0..8u32 {
                        if bits & (0x80 >> bit) != 0 {
                            let ppx = px + bit;
                            let ppy = py + row;
                            let off = (ppy as usize * stride as usize + ppx as usize * bpp as usize) as usize;
                            unsafe {
                                core::ptr::write_volatile((fb_base + off) as *mut u8, fg.b);
                                core::ptr::write_volatile((fb_base + off + 1) as *mut u8, fg.g);
                                core::ptr::write_volatile((fb_base + off + 2) as *mut u8, fg.r);
                            }
                        }
                    }
                }
            }
        }

        // Cursor block
        let cy = self.terminal.cursor_row as u32;
        let cx = self.terminal.cursor_col as u32;
        let cur_px = region_x + cx * font::GLYPH_W;
        let cur_py = region_y + cy * font::GLYPH_H;
        for dy in 0..font::GLYPH_H {
            let ppy = cur_py + dy;
            for dx in 0..font::GLYPH_W {
                let ppx = cur_px + dx;
                let off = (ppy as usize * stride as usize + ppx as usize * bpp as usize) as usize;
                unsafe {
                    core::ptr::write_volatile((fb_base + off) as *mut u8, theme::TERM_CURSOR.b);
                    core::ptr::write_volatile((fb_base + off + 1) as *mut u8, theme::TERM_CURSOR.g);
                    core::ptr::write_volatile((fb_base + off + 2) as *mut u8, theme::TERM_CURSOR.r);
                }
            }
        }
    }

    fn execute(&mut self) {
        let cmd = unsafe { core::str::from_utf8_unchecked(&self.cmd_buf[..self.cmd_len]) };
        let cmd = cmd.trim();
        if cmd.is_empty() { return; }

        match cmd {
            "help" => {
                self.terminal.write_str("Commands:\n", 0x0B, 0x00);
                self.terminal.write_str("  help      Show this help\n", 0x07, 0x00);
                self.terminal.write_str("  cd        Change directory\n", 0x07, 0x00);
                self.terminal.write_str("  pwd       Print working dir\n", 0x07, 0x00);
                self.terminal.write_str("  ls        List files\n", 0x07, 0x00);
                self.terminal.write_str("  cat       Show file contents\n", 0x07, 0x00);
                self.terminal.write_str("  touch     Create empty file\n", 0x07, 0x00);
                self.terminal.write_str("  mkdir     Create directory\n", 0x07, 0x00);
                self.terminal.write_str("  rm        Remove file\n", 0x07, 0x00);
                self.terminal.write_str("  echo      Print text\n", 0x07, 0x00);
                self.terminal.write_str("  clear     Clear screen\n", 0x07, 0x00);
                self.terminal.write_str("  version   Kernel version\n", 0x07, 0x00);
                self.terminal.write_str("  uname     System info\n", 0x07, 0x00);
                self.terminal.write_str("  uptime    System uptime\n", 0x07, 0x00);
                self.terminal.write_str("  hostname  System hostname\n", 0x07, 0x00);
                self.terminal.write_str("  whoami    Current user\n", 0x07, 0x00);
                self.terminal.write_str("  cpu       CPU info\n", 0x07, 0x00);
                self.terminal.write_str("  mem       Memory info\n", 0x07, 0x00);
                self.terminal.write_str("  df        Disk usage\n", 0x07, 0x00);
                self.terminal.write_str("  ps        Process list\n", 0x07, 0x00);
                self.terminal.write_str("  color     Color test\n", 0x07, 0x00);
                self.terminal.write_str("  neural    Neural memory\n", 0x07, 0x00);
                self.terminal.write_str("  edit      Text editor\n", 0x07, 0x00);
                serial_print("Commands: help cd pwd ls cat touch mkdir rm echo clear version uname uptime hostname whoami cpu mem df ps color neural edit\n");
            }
            "clear" => self.terminal.clear(),
            "pwd" => {
                let mut buf = [0u8; CWD_SIZE];
                let mut len = 0;
                while len < CWD_SIZE && self.cwd[len] != 0 { buf[len] = self.cwd[len]; len += 1; }
                let s = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
                self.terminal.write_str(s, 0x07, 0x00);
                self.terminal.write_char(b'\n', 0x07, 0x00);
                serial_print(s); serial_print("\n");
            }
            "cd" => {
                self.cwd[0] = b'/';
                self.cwd[1] = 0;
            }
            _ if cmd.starts_with("cd ") => {
                let path = cmd[3..].trim();
                if path == "/" || path.is_empty() {
                    self.cwd[0] = b'/'; self.cwd[1] = 0;
                } else if path == ".." {
                    let mut last_slash = 0;
                    for i in 0..CWD_SIZE {
                        if self.cwd[i] == 0 { break; }
                        if self.cwd[i] == b'/' && i > 0 { last_slash = i; }
                    }
                    if last_slash == 0 { self.cwd[1] = 0; }
                    else { self.cwd[last_slash] = 0; }
                } else if path.starts_with('/') {
                    let len = path.len().min(CWD_SIZE - 1);
                    self.cwd[..len].copy_from_slice(path.as_bytes());
                    self.cwd[len] = 0;
                } else {
                    let mut cur_len = 0;
                    while cur_len < CWD_SIZE && self.cwd[cur_len] != 0 { cur_len += 1; }
                    if cur_len > 1 { self.cwd[cur_len] = b'/'; cur_len += 1; }
                    let add = path.as_bytes();
                    let room = CWD_SIZE - cur_len;
                    let cl = add.len().min(room - 1);
                    self.cwd[cur_len..cur_len + cl].copy_from_slice(&add[..cl]);
                    self.cwd[cur_len + cl] = 0;
                }
                serial_print("cd "); serial_print(self.cwd_str()); serial_print("\n");
            }
            "ls" => {
                let mut cwd_buf = [0u8; CWD_SIZE];
                let mut cwd_len = 0;
                while cwd_len < CWD_SIZE && self.cwd[cwd_len] != 0 {
                    cwd_buf[cwd_len] = self.cwd[cwd_len]; cwd_len += 1;
                }
                let cwd_str = unsafe { core::str::from_utf8_unchecked(&cwd_buf[..cwd_len]) };
                let mut count = 0usize;
                crate::kernel::ramfs::for_each_file_in_dir(cwd_str, |name, is_dir| {
                    count += 1;
                    if is_dir {
                        self.terminal.write_str(name, 0x0B, 0x00);
                        self.terminal.write_char(b'/', 0x0B, 0x00);
                    } else {
                        self.terminal.write_str(name, 0x07, 0x00);
                    }
                    self.terminal.write_char(b' ', 0x07, 0x00);
                });
                if count == 0 { self.terminal.write_str("(empty)\n", 0x08, 0x00); }
                else { self.terminal.write_char(b'\n', 0x07, 0x00); }
            }
            _ if cmd.starts_with("cat ") => {
                let filename = cmd[4..].trim();
                let mut path_buf = [0u8; 128];
                let mut pi = 0;
                for &b in self.cwd.iter() { if b == 0 { break; } if pi < 127 { path_buf[pi] = b; pi += 1; } }
                if pi > 1 && path_buf[pi - 1] != b'/' { if pi < 127 { path_buf[pi] = b'/'; pi += 1; } }
                for &b in filename.as_bytes() { if pi < 127 { path_buf[pi] = b; pi += 1; } }
                path_buf[pi] = 0;
                let path = unsafe { core::str::from_utf8_unchecked(&path_buf[..pi]) };
                if let Some((start, end)) = crate::kernel::ramfs::read_file_by_name(path) {
                    if let Some(data) = crate::kernel::ramfs::get_file_data(start, end) {
                        for &byte in data {
                            if byte == b'\n' || byte == b'\r' { self.terminal.write_char(b'\n', 0x07, 0x00); }
                            else if byte >= 0x20 && byte < 0x7F { self.terminal.write_char(byte, 0x07, 0x00); }
                            else { self.terminal.write_char(b'.', 0x08, 0x00); }
                        }
                        self.terminal.write_char(b'\n', 0x07, 0x00);
                    }
                } else {
                    self.terminal.write_str("cat: ", 0x0C, 0x00);
                    self.terminal.write_str(filename, 0x0C, 0x00);
                    self.terminal.write_str(": not found\n", 0x0C, 0x00);
                }
                serial_print(path); serial_print("\n");
            }
            _ if cmd.starts_with("touch ") => {
                let name = cmd[6..].trim();
                let mut path_buf = [0u8; 128];
                let mut pi = 0;
                for &b in self.cwd.iter() { if b == 0 { break; } if pi < 127 { path_buf[pi] = b; pi += 1; } }
                if pi > 1 && path_buf[pi - 1] != b'/' { if pi < 127 { path_buf[pi] = b'/'; pi += 1; } }
                for &b in name.as_bytes() { if pi < 127 { path_buf[pi] = b; pi += 1; } }
                path_buf[pi] = 0;
                let path = unsafe { core::str::from_utf8_unchecked(&path_buf[..pi]) };
                if crate::kernel::ramfs::create_file(path, b"").is_some() {
                    self.terminal.write_str("Created: ", 0x0A, 0x00);
                    self.terminal.write_str(name, 0x0A, 0x00);
                    self.terminal.write_char(b'\n', 0x07, 0x00);
                } else {
                    self.terminal.write_str("touch: failed\n", 0x0C, 0x00);
                }
            }
            _ if cmd.starts_with("mkdir ") => {
                let name = cmd[6..].trim();
                let mut path_buf = [0u8; 128];
                let mut pi = 0;
                for &b in self.cwd.iter() { if b == 0 { break; } if pi < 127 { path_buf[pi] = b; pi += 1; } }
                if pi > 1 && path_buf[pi - 1] != b'/' { if pi < 127 { path_buf[pi] = b'/'; pi += 1; } }
                for &b in name.as_bytes() { if pi < 127 { path_buf[pi] = b; pi += 1; } }
                path_buf[pi] = 0;
                let path = unsafe { core::str::from_utf8_unchecked(&path_buf[..pi]) };
                if crate::kernel::ramfs::create_dir(path).is_some() {
                    self.terminal.write_str("Created dir: ", 0x0A, 0x00);
                    self.terminal.write_str(name, 0x0A, 0x00);
                    self.terminal.write_char(b'\n', 0x07, 0x00);
                } else {
                    self.terminal.write_str("mkdir: failed\n", 0x0C, 0x00);
                }
            }
            _ if cmd.starts_with("rm ") => {
                let name = cmd[3..].trim();
                let mut path_buf = [0u8; 128];
                let mut pi = 0;
                for &b in self.cwd.iter() { if b == 0 { break; } if pi < 127 { path_buf[pi] = b; pi += 1; } }
                if pi > 1 && path_buf[pi - 1] != b'/' { if pi < 127 { path_buf[pi] = b'/'; pi += 1; } }
                for &b in name.as_bytes() { if pi < 127 { path_buf[pi] = b; pi += 1; } }
                path_buf[pi] = 0;
                let path = unsafe { core::str::from_utf8_unchecked(&path_buf[..pi]) };
                if crate::kernel::ramfs::delete_file(path) {
                    self.terminal.write_str("Removed: ", 0x0A, 0x00);
                    self.terminal.write_str(name, 0x0A, 0x00);
                    self.terminal.write_char(b'\n', 0x07, 0x00);
                } else {
                    self.terminal.write_str("rm: not found\n", 0x0C, 0x00);
                }
            }
            "hostname" => {
                self.terminal.write_str("ankh\n", 0x07, 0x00);
                serial_print("ankh\n");
            }
            "whoami" => {
                self.terminal.write_str("root\n", 0x07, 0x00);
                serial_print("root\n");
            }
            "uname" => {
                self.terminal.write_str("ANKH OS 0.1.0 x86_64 bare-metal\n", 0x07, 0x00);
                serial_print("ANKH OS 0.1.0 x86_64 bare-metal\n");
            }
            "uptime" => {
                let secs = crate::kernel::time::get_uptime_seconds();
                let mins = secs / 60;
                let hrs = mins / 60;
                let m = mins % 60;
                let s = secs % 60;
                // Format uptime as HH:MM:SS
                let mut buf = [0u8; 16];
                let h1 = (hrs / 10) as u8 + b'0';
                let h0 = (hrs % 10) as u8 + b'0';
                let m1 = (m / 10) as u8 + b'0';
                let m0 = (m % 10) as u8 + b'0';
                let s1 = (s / 10) as u8 + b'0';
                let s0 = (s % 10) as u8 + b'0';
                buf[0] = h1; buf[1] = h0; buf[2] = b':';
                buf[3] = m1; buf[4] = m0; buf[5] = b':';
                buf[6] = s1; buf[7] = s0;
                let uptime_str = unsafe { core::str::from_utf8_unchecked(&buf[..8]) };
                self.terminal.write_str("up ", 0x07, 0x00);
                self.terminal.write_str(uptime_str, 0x0A, 0x00);
                self.terminal.write_char(b'\n', 0x07, 0x00);
                serial_print("up "); serial_print(uptime_str); serial_print("\n");
            }
            "df" => {
                let used = unsafe { crate::kernel::ramfs::RAMFS_INSTANCE.data_used() };
                let total = crate::kernel::ramfs::RAMFS_MAX_DATA;
                let pct = used * 100 / total;
                self.terminal.write_str("Filesystem  Size  Used  Use%\n", 0x0B, 0x00);
                self.terminal.write_str("ramfs       512K  ", 0x07, 0x00);
                // Print used KB
                let uk = used / 1024;
                if uk >= 100 { self.terminal.write_char(b'0' + (uk / 100) as u8, 0x07, 0x00); }
                if uk >= 10 { self.terminal.write_char(b'0' + ((uk / 10) % 10) as u8, 0x07, 0x00); }
                self.terminal.write_char(b'0' + (uk % 10) as u8, 0x07, 0x00);
                self.terminal.write_str("K   ", 0x07, 0x00);
                // Print percentage
                let p1 = (pct / 10) as u8;
                let p0 = (pct % 10) as u8;
                self.terminal.write_char(b'0' + p1, 0x07, 0x00);
                self.terminal.write_char(b'0' + p0, 0x07, 0x00);
                self.terminal.write_str("%\n", 0x07, 0x00);
                serial_print("ramfs 512K\n");
            }
            "version" => {
                self.terminal.write_str("ANKH OS v0.1.0 (Rust, no_std)\n", 0x07, 0x00);
                serial_print("ANKH OS v0.1.0 (Rust kernel)\n");
            }
            "cpu" => { self.terminal.write_str("x86_64 QEMU TCG\n", 0x07, 0x00); serial_print("x86_64 (QEMU)\n"); }
            "mem" => { self.terminal.write_str("Heap: ~64KB / 4MB\n", 0x07, 0x00); serial_print("Heap: ~64KB / 4MB\n"); }
            "ps" => {
                self.terminal.write_str("PID  STATE   NAME\n", 0x0B, 0x00);
                self.terminal.write_str("  0  RUNNING kernel\n", 0x07, 0x00);
                self.terminal.write_str("  1  RUNNING netpoll\n", 0x07, 0x00);
                serial_print("PID  STATE   NAME\n  0  RUNNING kernel\n  1  RUNNING netpoll\n");
            }
            "color" => {
                self.terminal.write_str("RED GRN BLU CYA\n", 0x0E, 0x00);
                serial_print("RED GREEN BLUE CYAN MAGENTA YELLOW WHITE\n");
            }
            "neural" => {
                self.terminal.write_str("Neural Memory Scheduler:\n", 0x0B, 0x00);
                self.terminal.write_str("  Layers: 3\n", 0x07, 0x00);
                serial_print("Neural Memory Scheduler:\n  Layers: 3 (input 64, hidden 32, output 16)\n");
            }
            _ if cmd.starts_with("echo ") => {
                self.terminal.write_str(&cmd[5..], 0x07, 0x00);
                self.terminal.write_char(b'\n', 0x07, 0x00);
                serial_print(&cmd[5..]); serial_print("\n");
            }
            _ => {
                self.terminal.write_str("Unknown: ", 0x0C, 0x00);
                self.terminal.write_str(cmd, 0x0C, 0x00);
                self.terminal.write_char(b'\n', 0x0C, 0x00);
            }
        }
    }

    pub fn handle_key(&mut self, ch: u8) -> bool {
        match ch {
            b'\r' | b'\n' => {
                self.terminal.write_char(b'\n', 0x07, 0x00);
                self.execute();
                self.cmd_clear();
                self.prompt();
                false
            }
            0x08 => { if self.cmd_pop() { self.terminal.write_char(0x08, 0x07, 0x00); } false }
            0x03 => { self.terminal.write_str("^C\n", 0x0C, 0x00); self.cmd_clear(); self.prompt(); false }
            0x1B => true,
            c if c >= 0x20 && c < 0x7F => { self.cmd_push(c); self.terminal.write_char(c, 0x0A, 0x00); false }
            _ => false,
        }
    }

    pub fn run(&mut self) {
        self.prompt();
        self.render();
        while self.running {
            while unsafe { crate::kernel::io::RX_HEAD != crate::kernel::io::RX_TAIL } {
                let byte = unsafe {
                    let b = crate::kernel::io::RX_BUF[crate::kernel::io::RX_TAIL];
                    crate::kernel::io::RX_TAIL = (crate::kernel::io::RX_TAIL + 1) % 256;
                    b
                };
                if self.handle_key(byte) { self.running = false; }
            }
            while crate::kernel::io::serial_has_byte() {
                let byte = crate::kernel::io::serial_read_byte();
                if self.handle_key(byte) { self.running = false; }
            }
            while unsafe { crate::arch::keyboard::keyboard::KEY_HEAD != crate::arch::keyboard::keyboard::KEY_TAIL } {
                let scancode = unsafe {
                    let s = crate::arch::keyboard::keyboard::KEYBOARD_BUF[crate::arch::keyboard::keyboard::KEY_HEAD];
                    crate::arch::keyboard::keyboard::KEY_HEAD = (crate::arch::keyboard::keyboard::KEY_HEAD + 1) % 256;
                    s
                };
                if let Some(ch) = crate::arch::keyboard::keyboard::to_ascii(scancode) {
                    if self.handle_key(ch as u8) { self.running = false; }
                }
            }
            self.render();
            if crate::userspace::syscall_shim::shim_check_preempt() {
                crate::userspace::syscall_shim::shim_yield();
            }
        }
    }
}
