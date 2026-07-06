//! Shell App — interactive command shell with terminal widget rendering
//!
//! Reads input from PS/2 keyboard and serial (COM1).
//! Renders output to terminal widget (text buffer or framebuffer).

use crate::kernel::gpu::terminal::TerminalWidget;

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

        ShellApp {
            terminal,
            cmd_buf: [0u8; CMD_BUF_SIZE],
            cmd_len: 0,
            running: true,
            cwd,
        }
    }

    fn cwd_str(&self) -> &str {
        let mut len = 0;
        while len < CWD_SIZE && self.cwd[len] != 0 { len += 1; }
        unsafe { core::str::from_utf8_unchecked(&self.cwd[..len]) }
    }

    fn prompt(&mut self) {
        let cwd = self.cwd_str();
        self.terminal.write_str(cwd, 0x0A, 0x00);
        self.terminal.write_str("> ", 0x0A, 0x00);
        serial_print(cwd);
        serial_print("> ");
    }

    pub fn render(&mut self) {
        self.terminal.render();
    }

    fn cmd_push(&mut self, ch: u8) {
        if self.cmd_len < CMD_BUF_SIZE {
            self.cmd_buf[self.cmd_len] = ch;
            self.cmd_len += 1;
        }
    }

    fn cmd_pop(&mut self) -> bool {
        if self.cmd_len > 0 {
            self.cmd_len -= 1;
            true
        } else {
            false
        }
    }

    fn cmd_clear(&mut self) {
        self.cmd_len = 0;
    }

    fn execute(&mut self) {
        let cmd = unsafe {
            core::str::from_utf8_unchecked(&self.cmd_buf[..self.cmd_len])
        };
        let cmd = cmd.trim();
        if cmd.is_empty() { return; }

        match cmd {
            "help" => {
                self.terminal.write_str("Commands:\n", 0x0B, 0x00);
                self.terminal.write_str("  help     Show this help\n", 0x07, 0x00);
                self.terminal.write_str("  edit     Text editor\n", 0x07, 0x00);
                self.terminal.write_str("  cd       Change directory\n", 0x07, 0x00);
                self.terminal.write_str("  pwd      Print working dir\n", 0x07, 0x00);
                self.terminal.write_str("  clear    Clear screen\n", 0x07, 0x00);
                self.terminal.write_str("  version  Kernel version\n", 0x07, 0x00);
                self.terminal.write_str("  cpu      CPU info\n", 0x07, 0x00);
                self.terminal.write_str("  mem      Memory info\n", 0x07, 0x00);
                self.terminal.write_str("  ps       Process list\n", 0x07, 0x00);
                self.terminal.write_str("  ls       List files\n", 0x07, 0x00);
                self.terminal.write_str("  color    Color test\n", 0x07, 0x00);
                serial_print("Commands: help cd pwd clear version cpu mem ps ls color echo neural\n");
            }
            "clear" => self.terminal.clear(),
            "pwd" => {
                self.terminal.write_str(self.cwd_str(), 0x07, 0x00);
                self.terminal.write_char(b'\n', 0x07, 0x00);
                serial_print(self.cwd_str());
                serial_print("\n");
            }
            "cd" => {
                // cd with no args goes to /
                self.cwd[0] = b'/';
                self.cwd[1] = 0;
            }
            _ if cmd.starts_with("cd ") => {
                let path = cmd[3..].trim();
                if path == "/" || path.is_empty() {
                    self.cwd[0] = b'/';
                    self.cwd[1] = 0;
                } else if path == ".." {
                    // Go up one level
                    let mut last_slash = 0;
                    let cwd = self.cwd;
                    for i in 0..CWD_SIZE {
                        if cwd[i] == 0 { break; }
                        if cwd[i] == b'/' && i > 0 { last_slash = i; }
                    }
                    if last_slash == 0 {
                        self.cwd[1] = 0; // Stay at /
                    } else {
                        self.cwd[last_slash] = 0;
                    }
                } else if path.starts_with('/') {
                    // Absolute path
                    let len = path.len().min(CWD_SIZE - 1);
                    self.cwd[..len].copy_from_slice(path.as_bytes());
                    self.cwd[len] = 0;
                } else {
                    // Relative path: append to cwd
                    let mut cur_len = 0;
                    while cur_len < CWD_SIZE && self.cwd[cur_len] != 0 { cur_len += 1; }
                    let add = path.as_bytes();
                    if cur_len > 1 {
                        self.cwd[cur_len] = b'/';
                        cur_len += 1;
                    }
                    let room = CWD_SIZE - cur_len;
                    let copy_len = add.len().min(room - 1);
                    self.cwd[cur_len..cur_len + copy_len].copy_from_slice(&add[..copy_len]);
                    self.cwd[cur_len + copy_len] = 0;
                }
                serial_print("cd ");
                serial_print(self.cwd_str());
                serial_print("\n");
            }
            "version" => {
                self.terminal.write_str("ANKH OS v0.1.0 (Rust kernel, no_std)\n", 0x07, 0x00);
                serial_print("ANKH OS v0.1.0 (Rust kernel)\n");
            }
            "cpu" => {
                self.terminal.write_str("x86_64 QEMU TCG\n", 0x07, 0x00);
                serial_print("x86_64 (QEMU)\n");
            }
            "mem" => {
                self.terminal.write_str("Heap: ~64KB / 4MB\n", 0x07, 0x00);
                serial_print("Heap: ~64KB / 4MB\n");
            }
            "ps" => {
                self.terminal.write_str("PID  STATE   NAME\n", 0x0B, 0x00);
                self.terminal.write_str("  0  RUNNING kernel\n", 0x07, 0x00);
                self.terminal.write_str("  1  RUNNING netpoll\n", 0x07, 0x00);
                serial_print("PID  STATE   NAME\n");
                serial_print("  0  RUNNING kernel\n");
                serial_print("  1  RUNNING netpoll\n");
            }
            "ls" => {
                let mut cwd_buf = [0u8; CWD_SIZE];
                let mut cwd_len = 0;
                while cwd_len < CWD_SIZE && self.cwd[cwd_len] != 0 {
                    cwd_buf[cwd_len] = self.cwd[cwd_len];
                    cwd_len += 1;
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
                if count == 0 {
                    self.terminal.write_str("(empty)\n", 0x08, 0x00);
                } else {
                    self.terminal.write_char(b'\n', 0x07, 0x00);
                }
                serial_print(cwd_str);
                serial_print("\n");
            }
            "color" => {
                self.terminal.write_str("RED GRN BLU CYA\n", 0x0E, 0x00);
                serial_print("RED GREEN BLUE CYAN MAGENTA YELLOW WHITE\n");
            }
            _ if cmd.starts_with("cat ") => {
                let filename = cmd[4..].trim();
                // Build full path from cwd + filename
                let mut path_buf = [0u8; 128];
                let mut pi = 0;
                for &b in self.cwd.iter() {
                    if b == 0 { break; }
                    if pi < 127 { path_buf[pi] = b; pi += 1; }
                }
                if pi > 1 {
                    let last = path_buf[pi - 1];
                    if last != b'/' {
                        if pi < 127 { path_buf[pi] = b'/'; pi += 1; }
                    }
                }
                for &b in filename.as_bytes() {
                    if pi < 127 { path_buf[pi] = b; pi += 1; }
                }
                path_buf[pi] = 0;
                let path = unsafe { core::str::from_utf8_unchecked(&path_buf[..pi]) };

                if let Some((start, end)) = crate::kernel::ramfs::read_file_by_name(path) {
                    if let Some(data) = crate::kernel::ramfs::get_file_data(start, end) {
                        for &byte in data {
                            if byte == b'\n' || byte == b'\r' {
                                self.terminal.write_char(b'\n', 0x07, 0x00);
                            } else if byte >= 0x20 && byte < 0x7F {
                                self.terminal.write_char(byte, 0x07, 0x00);
                            } else {
                                self.terminal.write_char(b'.', 0x08, 0x00);
                            }
                        }
                        self.terminal.write_char(b'\n', 0x07, 0x00);
                    }
                } else {
                    self.terminal.write_str("cat: ", 0x0C, 0x00);
                    self.terminal.write_str(filename, 0x0C, 0x00);
                    self.terminal.write_str(": not found\n", 0x0C, 0x00);
                }
                serial_print(path);
                serial_print("\n");
            }
            _ if cmd.starts_with("echo ") => {
                self.terminal.write_str(&cmd[5..], 0x07, 0x00);
                self.terminal.write_char(b'\n', 0x07, 0x00);
                serial_print(&cmd[5..]);
                serial_print("\n");
            }
            "neural" => {
                self.terminal.write_str("Neural Memory Scheduler:\n", 0x0B, 0x00);
                self.terminal.write_str("  Layers: 3\n", 0x07, 0x00);
                serial_print("Neural Memory Scheduler:\n");
                serial_print("  Layers: 3 (input 64, hidden 32, output 16)\n");
                serial_print("  Training: 0 trajectories\n");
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
            0x08 => {
                if self.cmd_pop() {
                    self.terminal.write_char(0x08, 0x07, 0x00);
                }
                false
            }
            0x03 => {
                self.terminal.write_str("^C\n", 0x0C, 0x00);
                self.cmd_clear();
                self.prompt();
                false
            }
            0x1B => true,
            c if c >= 0x20 && c < 0x7F => {
                self.cmd_push(c);
                self.terminal.write_char(c, 0x0A, 0x00);
                false
            }
            _ => false,
        }
    }
            0x08 => {
                if self.cmd_pop() {
                    self.terminal.write_char(0x08, 0x07, 0x00);
                }
                false
            }
            0x03 => {
                self.terminal.write_str("^C\n", 0x0C, 0x00);
                self.cmd_clear();
                self.terminal.write_str("/> ", 0x0A, 0x00);
                false
            }
            0x1B => true,
            c if c >= 0x20 && c < 0x7F => {
                self.cmd_push(c);
                self.terminal.write_char(c, 0x0A, 0x00);
                false
            }
            _ => false,
        }
    }

    pub fn run(&mut self) {
        self.prompt();
        self.render();
        while self.running {
            // Serial ring buffer
            while unsafe { crate::kernel::io::RX_HEAD != crate::kernel::io::RX_TAIL } {
                let byte = unsafe {
                    let b = crate::kernel::io::RX_BUF[crate::kernel::io::RX_TAIL];
                    crate::kernel::io::RX_TAIL = (crate::kernel::io::RX_TAIL + 1) % 256;
                    b
                };
                if self.handle_key(byte) { self.running = false; }
            }
            // Serial poll
            while crate::kernel::io::serial_has_byte() {
                let byte = crate::kernel::io::serial_read_byte();
                if self.handle_key(byte) { self.running = false; }
            }
            // PS/2 keyboard
            while unsafe {
                crate::arch::keyboard::keyboard::KEY_HEAD != crate::arch::keyboard::keyboard::KEY_TAIL
            } {
                let scancode = unsafe {
                    let s = crate::arch::keyboard::keyboard::KEYBOARD_BUF[
                        crate::arch::keyboard::keyboard::KEY_HEAD
                    ];
                    crate::arch::keyboard::keyboard::KEY_HEAD =
                        (crate::arch::keyboard::keyboard::KEY_HEAD + 1) % 256;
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
