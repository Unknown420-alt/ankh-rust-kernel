//! Shell App — clean minimal dark terminal
use crate::kernel::gpu::terminal::TerminalWidget;
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::{desktop, display, font, theme, vesa};

const CMD_BUF_SIZE: usize = 256;
const CWD_SIZE: usize = 64;

fn serial_print(s: &str) { crate::kernel::io::early_print(s); }

pub struct ShellApp {
    pub terminal: TerminalWidget,
    pub cmd_buf: [u8; CMD_BUF_SIZE],
    pub cmd_len: usize,
    pub running: bool,
    pub cwd: [u8; CWD_SIZE],
    desktop_drawn: bool,
}

impl ShellApp {
    pub fn new() -> Self {
        let mut terminal = TerminalWidget::new(0.0, 0.0, 80, 30);
        terminal.write_str("ANKH OS v0.1.0\n", 0x0B, 0x00);
        terminal.write_str("Type 'help' for commands\n\n", 0x07, 0x00);
        let mut cwd = [0u8; CWD_SIZE];
        cwd[0] = b'/';
        ShellApp { terminal, cmd_buf: [0u8; CMD_BUF_SIZE], cmd_len: 0, running: true, cwd, desktop_drawn: false }
    }

    fn cwd_buf(&self) -> [u8; CWD_SIZE] {
        let mut b = [0u8; CWD_SIZE];
        let mut i = 0;
        while i < CWD_SIZE && self.cwd[i] != 0 { b[i] = self.cwd[i]; i += 1; }
        b
    }

    fn prompt(&mut self) {
        let b = self.cwd_buf();
        let mut len = 0;
        while len < CWD_SIZE && b[len] != 0 { len += 1; }
        let s = unsafe { core::str::from_utf8_unchecked(&b[..len]) };
        self.terminal.write_str(s, 0x09, 0x00);
        self.terminal.write_str("> ", 0x0D, 0x00);
        serial_print(s); serial_print("> ");
    }

    pub fn render(&mut self) {
        if vesa::is_graphics() { self.render_graphics(); }
        else { self.terminal.render(); }
    }

    fn render_graphics(&mut self) {
        let fb = unsafe { display::FB_BASE };
        let w = unsafe { display::FB_WIDTH };
        let h = unsafe { display::FB_HEIGHT };
        let s = unsafe { display::FB_STRIDE };
        let b = unsafe { display::FB_BPP };
        if fb == 0 || w == 0 { return; }

        if !self.desktop_drawn {
            desktop::render_desktop(fb, w, h, s, b);
            self.desktop_drawn = true;
        }

        if self.terminal.dirty {
            // Center the terminal: full width minus padding, vertically centered
            let pad = 20u32;
            let cols_w = 80u32 * font::GLYPH_W;
            let term_x = if cols_w + pad * 2 < w { (w - cols_w) / 2 } else { pad };
            let term_y = 60u32;
            self.render_terminal_region(fb, term_x, term_y, w - pad * 2, h - term_y - pad, s, b);
            self.terminal.dirty = false;
        }
    }

    fn render_terminal_region(&self, fb: usize, rx: u32, ry: u32, rw: u32, rh: u32, stride: u32, bpp: u32) {
        fill(fb, stride, bpp, rx, ry, rw, rh, theme::BG);
        let gw = font::GLYPH_W;
        let gh = font::GLYPH_H;
        let cols = (rw / gw) as usize;
        let rows = (rh / gh) as usize;

        for row in 0..rows.min(self.terminal.rows) {
            let buf_row = row + self.terminal.scroll_offset;
            for col in 0..cols.min(self.terminal.cols) {
                let (ch, fg_attr, _) = if buf_row < self.terminal.rows {
                    self.terminal.screen[buf_row][col]
                } else { (b' ', 0x07, 0x00) };
                if ch == b' ' && fg_attr == 0x07 { continue; }
                let fg = color(fg_attr);
                let gx = rx + col as u32 * gw;
                let gy = ry + row as u32 * gh;
                if gy + gh > ry + rh { continue; }
                let glyph = &font::FONT_8X16[(ch as usize) & 127];
                for r in 0..gh {
                    let bits = glyph[r as usize];
                    if bits == 0 { continue; }
                    for bit in 0..8u32 {
                        if bits & (0x80 >> bit) != 0 {
                            let off = ((gy + r) as usize * stride as usize + (gx + bit) as usize * bpp as usize) as usize;
                            unsafe {
                                core::ptr::write_volatile((fb + off) as *mut u8, fg.b);
                                core::ptr::write_volatile((fb + off + 1) as *mut u8, fg.g);
                                core::ptr::write_volatile((fb + off + 2) as *mut u8, fg.r);
                            }
                        }
                    }
                }
            }
        }
        // Cursor
        let cy = self.terminal.cursor_row as u32;
        let cx = self.terminal.cursor_col as u32;
        if cy < rows as u32 && cx < cols as u32 {
            let cpx = rx + cx * gw;
            let cpy = ry + cy * gh;
            for dy in 0..2u32 {
                for dx in 0..gw {
                    let off = ((cpy + dy) as usize * stride as usize + (cpx + dx) as usize * bpp as usize) as usize;
                    unsafe {
                        core::ptr::write_volatile((fb + off) as *mut u8, theme::CURSOR.b);
                        core::ptr::write_volatile((fb + off + 1) as *mut u8, theme::CURSOR.g);
                        core::ptr::write_volatile((fb + off + 2) as *mut u8, theme::CURSOR.r);
                    }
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
                self.terminal.write_str("  help      Show this help\n", 0x07, 0x00);
                self.terminal.write_str("  cd        Change directory\n", 0x07, 0x00);
                self.terminal.write_str("  pwd       Print working dir\n", 0x07, 0x00);
                self.terminal.write_str("  ls        List files\n", 0x07, 0x00);
                self.terminal.write_str("  cat       Read file\n", 0x07, 0x00);
                self.terminal.write_str("  touch     Create file\n", 0x07, 0x00);
                self.terminal.write_str("  mkdir     Create directory\n", 0x07, 0x00);
                self.terminal.write_str("  rm        Remove file\n", 0x07, 0x00);
                self.terminal.write_str("  echo      Print text\n", 0x07, 0x00);
                self.terminal.write_str("  clear     Clear screen\n", 0x07, 0x00);
                self.terminal.write_str("  version   Kernel version\n", 0x07, 0x00);
                self.terminal.write_str("  uptime    System uptime\n", 0x07, 0x00);
                self.terminal.write_str("  hostname  System hostname\n", 0x07, 0x00);
                self.terminal.write_str("  whoami    Current user\n", 0x07, 0x00);
                self.terminal.write_str("  uname     System info\n", 0x07, 0x00);
                self.terminal.write_str("  cpu       CPU info\n", 0x07, 0x00);
                self.terminal.write_str("  mem       Memory info\n", 0x07, 0x00);
                self.terminal.write_str("  df        Disk usage\n", 0x07, 0x00);
                self.terminal.write_str("  ps        Process list\n", 0x07, 0x00);
                serial_print("help edit cd pwd ls cat touch mkdir rm echo clear version uptime hostname whoami uname cpu mem df ps\n");
            }
            "clear" => self.terminal.clear(),
            "pwd" => {
                let b = self.cwd_buf();
                let mut len = 0; while len < CWD_SIZE && b[len] != 0 { len += 1; }
                let s = unsafe { core::str::from_utf8_unchecked(&b[..len]) };
                self.terminal.write_str(s, 0x07, 0x00);
                self.terminal.write_char(b'\n', 0x07, 0x00);
                serial_print(s); serial_print("\n");
            }
            "cd" => { self.cwd[0] = b'/'; self.cwd[1] = 0; }
            _ if cmd.starts_with("cd ") => {
                let path = cmd[3..].trim();
                if path == "/" || path.is_empty() {
                    self.cwd[0] = b'/'; self.cwd[1] = 0;
                } else if path == ".." {
                    let mut last = 0;
                    for i in 0..CWD_SIZE { if self.cwd[i] == 0 { break; } if self.cwd[i] == b'/' && i > 0 { last = i; } }
                    if last == 0 { self.cwd[1] = 0; } else { self.cwd[last] = 0; }
                } else if path.starts_with('/') {
                    let len = path.len().min(CWD_SIZE - 1);
                    self.cwd[..len].copy_from_slice(path.as_bytes()); self.cwd[len] = 0;
                } else {
                    let mut cl = 0;
                    while cl < CWD_SIZE && self.cwd[cl] != 0 { cl += 1; }
                    if cl > 1 { self.cwd[cl] = b'/'; cl += 1; }
                    let add = path.as_bytes();
                    let c = add.len().min(CWD_SIZE - cl - 1);
                    self.cwd[cl..cl + c].copy_from_slice(&add[..c]);
                    self.cwd[cl + c] = 0;
                }
                serial_print("cd "); serial_print(unsafe { core::str::from_utf8_unchecked(&self.cwd) }); serial_print("\n");
            }
            "ls" => {
                let b = self.cwd_buf();
                let mut len = 0; while len < CWD_SIZE && b[len] != 0 { len += 1; }
                let cs = unsafe { core::str::from_utf8_unchecked(&b[..len]) };
                let mut n = 0usize;
                crate::kernel::ramfs::for_each_file_in_dir(cs, |name, is_dir| {
                    n += 1;
                    if is_dir { self.terminal.write_str(name, 0x09, 0x00); self.terminal.write_char(b'/', 0x09, 0x00); }
                    else { self.terminal.write_str(name, 0x07, 0x00); }
                    self.terminal.write_char(b' ', 0x07, 0x00);
                });
                if n == 0 { self.terminal.write_str("(empty)\n", 0x08, 0x00); }
                else { self.terminal.write_char(b'\n', 0x07, 0x00); }
            }
            _ if cmd.starts_with("cat ") => {
                let name = cmd[4..].trim();
                let mut pb = [0u8; 128]; let mut pi = 0;
                for &bx in self.cwd.iter() { if bx == 0 { break; } if pi < 127 { pb[pi] = bx; pi += 1; } }
                if pi > 1 && pb[pi - 1] != b'/' { if pi < 127 { pb[pi] = b'/'; pi += 1; } }
                for &bx in name.as_bytes() { if pi < 127 { pb[pi] = bx; pi += 1; } }
                let path = unsafe { core::str::from_utf8_unchecked(&pb[..pi]) };
                if let Some((start, end)) = crate::kernel::ramfs::read_file_by_name(path) {
                    if let Some(data) = crate::kernel::ramfs::get_file_data(start, end) {
                        for &byte in data {
                            if byte == b'\n' || byte == b'\r' { self.terminal.write_char(b'\n', 0x07, 0x00); }
                            else if byte >= 0x20 && byte < 0x7F { self.terminal.write_char(byte, 0x07, 0x00); }
                            else { self.terminal.write_char(b'.', 0x08, 0x00); }
                        }
                        self.terminal.write_char(b'\n', 0x07, 0x00);
                    }
                } else { self.terminal.write_str("cat: not found\n", 0x0C, 0x00); }
            }
            _ if cmd.starts_with("touch ") => {
                let name = cmd[6..].trim();
                let mut pb = [0u8; 128]; let mut pi = 0;
                for &bx in self.cwd.iter() { if bx == 0 { break; } if pi < 127 { pb[pi] = bx; pi += 1; } }
                if pi > 1 && pb[pi - 1] != b'/' { if pi < 127 { pb[pi] = b'/'; pi += 1; } }
                for &bx in name.as_bytes() { if pi < 127 { pb[pi] = bx; pi += 1; } }
                let path = unsafe { core::str::from_utf8_unchecked(&pb[..pi]) };
                if crate::kernel::ramfs::create_file(path, b"").is_some() {
                    self.terminal.write_str("ok\n", 0x0A, 0x00);
                } else { self.terminal.write_str("error\n", 0x0C, 0x00); }
            }
            _ if cmd.starts_with("mkdir ") => {
                let name = cmd[6..].trim();
                let mut pb = [0u8; 128]; let mut pi = 0;
                for &bx in self.cwd.iter() { if bx == 0 { break; } if pi < 127 { pb[pi] = bx; pi += 1; } }
                if pi > 1 && pb[pi - 1] != b'/' { if pi < 127 { pb[pi] = b'/'; pi += 1; } }
                for &bx in name.as_bytes() { if pi < 127 { pb[pi] = bx; pi += 1; } }
                let path = unsafe { core::str::from_utf8_unchecked(&pb[..pi]) };
                if crate::kernel::ramfs::create_dir(path).is_some() {
                    self.terminal.write_str("ok\n", 0x0A, 0x00);
                } else { self.terminal.write_str("error\n", 0x0C, 0x00); }
            }
            _ if cmd.starts_with("rm ") => {
                let name = cmd[3..].trim();
                let mut pb = [0u8; 128]; let mut pi = 0;
                for &bx in self.cwd.iter() { if bx == 0 { break; } if pi < 127 { pb[pi] = bx; pi += 1; } }
                if pi > 1 && pb[pi - 1] != b'/' { if pi < 127 { pb[pi] = b'/'; pi += 1; } }
                for &bx in name.as_bytes() { if pi < 127 { pb[pi] = bx; pi += 1; } }
                let path = unsafe { core::str::from_utf8_unchecked(&pb[..pi]) };
                if crate::kernel::ramfs::delete_file(path) {
                    self.terminal.write_str("ok\n", 0x0A, 0x00);
                } else { self.terminal.write_str("not found\n", 0x0C, 0x00); }
            }
            "version" => { self.terminal.write_str("ANKH OS v0.1.0\n", 0x07, 0x00); serial_print("ANKH OS v0.1.0\n"); }
            "uname" => { self.terminal.write_str("ANKH 0.1.0 x86_64 bare-metal\n", 0x07, 0x00); serial_print("ANKH 0.1.0 x86_64\n"); }
            "hostname" => { self.terminal.write_str("ankh\n", 0x07, 0x00); serial_print("ankh\n"); }
            "whoami" => { self.terminal.write_str("root\n", 0x07, 0x00); serial_print("root\n"); }
            "uptime" => {
                let s = crate::kernel::time::get_uptime_seconds();
                let (h, m, sec) = (s / 3600, (s % 3600) / 60, s % 60);
                let mut buf = [0u8; 8];
                buf[0] = b'0' + (h / 10) as u8; buf[1] = b'0' + (h % 10) as u8; buf[2] = b':';
                buf[3] = b'0' + (m / 10) as u8; buf[4] = b'0' + (m % 10) as u8; buf[5] = b':';
                buf[6] = b'0' + (sec / 10) as u8; buf[7] = b'0' + (sec % 10) as u8;
                let t = unsafe { core::str::from_utf8_unchecked(&buf) };
                self.terminal.write_str(t, 0x0A, 0x00); self.terminal.write_char(b'\n', 0x07, 0x00);
                serial_print(t); serial_print("\n");
            }
            "cpu" => { self.terminal.write_str("x86_64 QEMU\n", 0x07, 0x00); serial_print("x86_64\n"); }
            "mem" => { self.terminal.write_str("heap 4MB\n", 0x07, 0x00); serial_print("heap 4MB\n"); }
            "df" => {
                let used = unsafe { crate::kernel::ramfs::RAMFS_INSTANCE.data_used() };
                let pct = used * 100 / crate::kernel::ramfs::RAMFS_MAX_DATA;
                let uk = used / 1024;
                self.terminal.write_str("ramfs 512K ", 0x08, 0x00);
                self.terminal.write_str("used=", 0x07, 0x00);
                if uk >= 10 { self.terminal.write_char(b'0' + (uk / 10) as u8, 0x07, 0x00); }
                self.terminal.write_char(b'0' + (uk % 10) as u8, 0x07, 0x00);
                self.terminal.write_char(b'k', 0x07, 0x00);
                self.terminal.write_char(b'\n', 0x07, 0x00);
                serial_print("ramfs 512K\n");
            }
            "ps" => {
                self.terminal.write_str("  0  RUNNING kernel\n", 0x07, 0x00);
                self.terminal.write_str("  1  RUNNING netpoll\n", 0x07, 0x00);
                serial_print("PID STATE NAME\n 0 RUNNING kernel\n 1 RUNNING netpoll\n");
            }
            "neural" => {
                self.terminal.write_str("Neural Memory Scheduler\n", 0x0B, 0x00);
                serial_print("Neural Memory Scheduler\n");
            }
            _ if cmd.starts_with("echo ") => {
                self.terminal.write_str(&cmd[5..], 0x07, 0x00);
                self.terminal.write_char(b'\n', 0x07, 0x00);
                serial_print(&cmd[5..]); serial_print("\n");
            }
            _ => {
                self.terminal.write_str("unknown command\n", 0x0C, 0x00);
            }
        }
    }

    pub fn handle_key(&mut self, ch: u8) -> bool {
        match ch {
            b'\r' | b'\n' => { self.terminal.write_char(b'\n', 0x07, 0x00); self.execute(); self.cmd_clear(); self.prompt(); false }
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
            let mut had = false;
            while unsafe { crate::kernel::io::RX_HEAD != crate::kernel::io::RX_TAIL } {
                let byte = unsafe { let b = crate::kernel::io::RX_BUF[crate::kernel::io::RX_TAIL]; crate::kernel::io::RX_TAIL = (crate::kernel::io::RX_TAIL + 1) % 256; b };
                if self.handle_key(byte) { self.running = false; } had = true;
            }
            while crate::kernel::io::serial_has_byte() {
                let byte = crate::kernel::io::serial_read_byte();
                if self.handle_key(byte) { self.running = false; } had = true;
            }
            while unsafe { crate::arch::keyboard::keyboard::KEY_HEAD != crate::arch::keyboard::keyboard::KEY_TAIL } {
                let sc = unsafe { let s = crate::arch::keyboard::keyboard::KEYBOARD_BUF[crate::arch::keyboard::keyboard::KEY_HEAD]; crate::arch::keyboard::keyboard::KEY_HEAD = (crate::arch::keyboard::keyboard::KEY_HEAD + 1) % 256; s };
                if let Some(ch) = crate::arch::keyboard::keyboard::to_ascii(sc) {
                    if self.handle_key(ch as u8) { self.running = false; } had = true;
                }
            }
            if had || self.terminal.dirty { self.render(); }
            if crate::userspace::syscall_shim::shim_check_preempt() { crate::userspace::syscall_shim::shim_yield(); }
        }
    }

    fn cmd_push(&mut self, ch: u8) { if self.cmd_len < CMD_BUF_SIZE { self.cmd_buf[self.cmd_len] = ch; self.cmd_len += 1; } }
    fn cmd_pop(&mut self) -> bool { if self.cmd_len > 0 { self.cmd_len -= 1; true } else { false } }
    fn cmd_clear(&mut self) { self.cmd_len = 0; }
}

fn color(idx: u8) -> Color {
    match idx & 0x0F {
        0x00 => theme::ANSI_BLACK, 0x01 => theme::ANSI_BLUE, 0x02 => theme::ANSI_GREEN,
        0x03 => theme::ANSI_CYAN, 0x04 => theme::ANSI_RED, 0x05 => theme::ANSI_MAGENTA,
        0x06 => theme::ANSI_YELLOW, 0x07 => theme::ANSI_WHITE,
        0x08 => theme::ANSI_BRIGHT_BLACK, 0x09 => theme::ANSI_BRIGHT_BLUE,
        0x0A => theme::ANSI_BRIGHT_GREEN, 0x0B => theme::ANSI_BRIGHT_CYAN,
        0x0C => theme::ANSI_BRIGHT_RED, 0x0D => theme::ANSI_BRIGHT_MAGENTA,
        0x0E => theme::ANSI_BRIGHT_YELLOW, 0x0F => theme::ANSI_BRIGHT_WHITE,
        _ => theme::ANSI_WHITE,
    }
}

fn fill(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, w: u32, h: u32, c: Color) {
    for dy in 0..h {
        for dx in 0..w {
            let off = ((y + dy) as usize * stride as usize + (x + dx) as usize * bpp as usize) as usize;
            unsafe {
                core::ptr::write_volatile((fb + off) as *mut u8, c.b);
                core::ptr::write_volatile((fb + off + 1) as *mut u8, c.g);
                core::ptr::write_volatile((fb + off + 2) as *mut u8, c.r);
                if bpp >= 4 { core::ptr::write_volatile((fb + off + 3) as *mut u8, 0xFF); }
            }
        }
    }
}
