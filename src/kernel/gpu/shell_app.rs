//! Shell App — integrates Terminal Widget with the kernel shell loop
//!
//! Replaces the text-only shell with a GUI-aware terminal widget.
//! Reads serial input, processes commands, renders to VGA text buffer.
//! Desktop/window manager/compositor are ready for VGA graphics mode.

use crate::kernel::gpu::terminal::TerminalWidget;

const CMD_BUF_SIZE: usize = 256;

/// Write a string to both serial (COM1) and VGA text buffer.
fn serial_print(s: &str) {
    crate::kernel::io::early_print(s);
}

pub struct ShellApp {
    pub terminal: TerminalWidget,
    pub cmd_buf: [u8; CMD_BUF_SIZE],
    pub cmd_len: usize,
    pub cursor_col: usize,
    pub running: bool,
    pub history: [u8; 1024],
    pub history_len: usize,
}

impl ShellApp {
    pub fn new() -> Self {
        let mut terminal = TerminalWidget::new(0.0, 0.0, 80, 25);
        terminal.write_str("  ANKH OS v0.1.0\n", 0x0B, 0x00);
        terminal.write_str("  Type 'help' for commands\n\n", 0x07, 0x00);
        terminal.write_str("/> ", 0x0A, 0x00);

        ShellApp {
            terminal,
            cmd_buf: [0u8; CMD_BUF_SIZE],
            cmd_len: 0,
            cursor_col: 3,
            running: true,
            history: [0u8; 1024],
            history_len: 0,
        }
    }

    /// Render the terminal to VGA text buffer.
    pub fn render(&mut self) {
        self.terminal.render();
    }

    /// Append a character to the command buffer.
    fn cmd_push(&mut self, ch: u8) {
        if self.cmd_len < CMD_BUF_SIZE {
            self.cmd_buf[self.cmd_len] = ch;
            self.cmd_len += 1;
        }
    }

    /// Pop the last character from the command buffer.
    fn cmd_pop(&mut self) -> bool {
        if self.cmd_len > 0 {
            self.cmd_len -= 1;
            true
        } else {
            false
        }
    }

    /// Clear the command buffer.
    fn cmd_clear(&mut self) {
        self.cmd_len = 0;
    }

    /// Execute the current command buffer and return the result as a string.
    fn execute(&mut self) {
        let cmd = unsafe {
            core::str::from_utf8_unchecked(&self.cmd_buf[..self.cmd_len])
        };
        let cmd = cmd.trim();

        if cmd.is_empty() { return; }

        // Save to history
        let end = self.history_len + cmd.len().min(1024 - self.history_len);
        if end <= 1024 {
            self.history[self.history_len..end].copy_from_slice(cmd.as_bytes());
            self.history_len = end;
        }

        // Parse command — output to both terminal (VGA) and serial (COM1)
        match cmd {
            "help" => {
                serial_print("Commands:\n");
                serial_print("  help     - Show this help\n");
                serial_print("  edit     - Text editor\n");
                serial_print("  clear    - Clear screen\n");
                serial_print("  version  - Kernel version\n");
                serial_print("  cpu      - CPU info\n");
                serial_print("  mem      - Memory info\n");
                serial_print("  ps       - Process list\n");
                serial_print("  echo     - Print text\n");
                serial_print("  ls       - List files\n");
                serial_print("  neural   - Neural memory info\n");
                serial_print("  color    - Test colors\n");
            }
            "clear" => {
                self.terminal.clear();
            }
            "version" => {
                serial_print("ANKH OS v0.1.0 (Rust kernel)\n");
            }
            "cpu" => {
                serial_print("x86_64 (QEMU)\n");
            }
            "mem" => {
                serial_print("Heap: ~64KB / 4MB\n");
            }
            "ps" => {
                serial_print("PID  STATE   NAME\n");
                serial_print("  0  RUNNING kernel\n");
                serial_print("  1  RUNNING netpoll\n");
            }
            "neural" => {
                serial_print("Neural Memory Scheduler:\n");
                serial_print("  Layers: 3 (input 64, hidden 32, output 16)\n");
                serial_print("  Training: 0 trajectories\n");
            }
            "color" => {
                serial_print("RED GREEN BLUE CYAN MAGENTA YELLOW WHITE\n");
            }
            "ls" => {
                serial_print("welcome.txt  note.txt  bin/\n");
            }
            _ if cmd.starts_with("echo ") => {
                serial_print(&cmd[5..]);
                serial_print("\n");
            }
            _ => {
                serial_print("Unknown command: ");
                serial_print(cmd);
                serial_print("\n");
            }
        }
    }

    /// Handle a byte of serial input. Returns true if the app should exit.
    pub fn handle_key(&mut self, ch: u8) -> bool {
        match ch {
            b'\r' | b'\n' => {
                self.terminal.write_str("\n", 0x07, 0x00);
                self.execute();
                self.cmd_clear();
                self.terminal.write_str("/> ", 0x0A, 0x00);
                false
            }
            0x08 => { // Backspace
                if self.cmd_pop() {
                    self.terminal.write_char(0x08, 0x07, 0x00);
                }
                false
            }
            0x03 => { // Ctrl+C
                self.terminal.write_str("^C\n", 0x0C, 0x00);
                self.cmd_clear();
                self.terminal.write_str("/> ", 0x0A, 0x00);
                false
            }
            0x1B => true, // ESC — exit
            c if c >= 0x20 && c < 0x7F => {
                self.cmd_push(c);
                self.terminal.write_char(c, 0x0A, 0x00);
                false
            }
            _ => false,
        }
    }

    /// Main run loop — reads serial + keyboard input, renders terminal.
    pub fn run(&mut self) {
        self.render();
        while self.running {
            // Drain serial ring buffer (COM1 IRQ4 handler)
            while unsafe { crate::kernel::io::RX_HEAD != crate::kernel::io::RX_TAIL } {
                let byte = unsafe {
                    let b = crate::kernel::io::RX_BUF[crate::kernel::io::RX_TAIL];
                    crate::kernel::io::RX_TAIL = (crate::kernel::io::RX_TAIL + 1) % 256;
                    b
                };
                if self.handle_key(byte) {
                    self.running = false;
                }
            }
            while crate::kernel::io::serial_has_byte() {
                let byte = crate::kernel::io::serial_read_byte();
                if self.handle_key(byte) {
                    self.running = false;
                }
            }
            // Drain PS/2 keyboard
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
                    if self.handle_key(ch as u8) {
                        self.running = false;
                    }
                }
            }
            self.render();
            // Yield to other tasks
            if crate::userspace::syscall_shim::shim_check_preempt() {
                crate::userspace::syscall_shim::shim_yield();
            }
        }
    }
}
