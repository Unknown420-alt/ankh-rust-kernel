/// Minimal VGA text shell — writes directly to 0xB8000, reads PS/2 keyboard.
/// Bypasses the broken Model/Buffer/view/flush pipeline entirely.

use crate::arch::keyboard::keyboard;
use crate::kernel::io;

const VGA: usize = 0xB8000;
const COLS: usize = 80;
const ROWS: usize = 25;
const PROMPT: &[u8] = b"ankh> ";

static mut CURSOR_X: usize = 0;
static mut CURSOR_Y: usize = 0;
static mut INPUT_BUF: [u8; 128] = [0u8; 128];
static mut INPUT_LEN: usize = 0;

unsafe fn vga_put(x: usize, y: usize, ch: u8, attr: u8) {
    if x < COLS && y < ROWS {
        let off = (y * COLS + x) * 2;
        core::ptr::write_volatile((VGA + off) as *mut u8, ch);
        core::ptr::write_volatile((VGA + off + 1) as *mut u8, attr);
    }
}

unsafe fn vga_clear() {
    for i in 0..(COLS * ROWS) {
        core::ptr::write_volatile((VGA + i * 2) as *mut u8, b' ');
        core::ptr::write_volatile((VGA + i * 2 + 1) as *mut u8, 0x07);
    }
    CURSOR_X = 0;
    CURSOR_Y = 0;
}

unsafe fn vga_scroll() {
    // Move rows 1..24 up to 0..23
    for y in 1..ROWS {
        for x in 0..COLS {
            let src = ((y * COLS + x) * 2) as usize;
            let dst = (((y - 1) * COLS + x) * 2) as usize;
            let ch = core::ptr::read_volatile((VGA + src) as *const u8);
            let at = core::ptr::read_volatile((VGA + src + 1) as *const u8);
            core::ptr::write_volatile((VGA + dst) as *mut u8, ch);
            core::ptr::write_volatile((VGA + dst + 1) as *mut u8, at);
        }
    }
    // Clear last row
    for x in 0..COLS {
        let off = ((ROWS - 1) * COLS + x) * 2;
        core::ptr::write_volatile((VGA + off) as *mut u8, b' ');
        core::ptr::write_volatile((VGA + off + 1) as *mut u8, 0x07);
    }
}

unsafe fn vga_print(s: &str, attr: u8) {
    for &ch in s.as_bytes() {
        if ch == b'\n' {
            CURSOR_X = 0;
            CURSOR_Y += 1;
            if CURSOR_Y >= ROWS { vga_scroll(); CURSOR_Y = ROWS - 1; }
            continue;
        }
        vga_put(CURSOR_X, CURSOR_Y, ch, attr);
        CURSOR_X += 1;
        if CURSOR_X >= COLS {
            CURSOR_X = 0;
            CURSOR_Y += 1;
            if CURSOR_Y >= ROWS { vga_scroll(); CURSOR_Y = ROWS - 1; }
        }
    }
}

unsafe fn vga_print_prompt() {
    vga_print("ankh> ", 0x0A); // green
}

unsafe fn process_cmd(cmd: &[u8]) {
    match cmd {
        b"help" => {
            vga_print("Commands: help, clear, uptime, version, mem, ps, ls, echo, exit\n", 0x07);
            vga_print("  help     - show this help\n", 0x08);
            vga_print("  clear    - clear screen\n", 0x08);
            vga_print("  uptime   - system uptime\n", 0x08);
            vga_print("  version  - kernel version\n", 0x08);
            vga_print("  mem      - memory info\n", 0x08);
            vga_print("  ps       - process list\n", 0x08);
            vga_print("  ls       - list files\n", 0x08);
            vga_print("  echo X   - print text\n", 0x08);
            vga_print("  exit     - halt CPU\n", 0x08);
        }
        b"clear" => { vga_clear(); }
        b"uptime" => {
            let ticks = unsafe { crate::kernel::time::get_ticks() };
            let secs = ticks / 100;
            let mins = secs / 60;
            let hrs = mins / 60;
            let mut buf = [0u8; 32];
            let mut pos = 0;
            let h = hrs; let m = mins % 60; let s = secs % 60;
            buf[0] = b'0' + (h / 10) as u8; buf[1] = b'0' + (h % 10) as u8;
            buf[2] = b':'; buf[3] = b'0' + (m / 10) as u8; buf[4] = b'0' + (m % 10) as u8;
            buf[5] = b':'; buf[6] = b'0' + (s / 10) as u8; buf[7] = b'0' + (s % 10) as u8;
            let up = core::str::from_utf8(&buf[..8]).unwrap_or("00:00:00");
            let mut msg = [0u8; 48];
            let prefix = b"Uptime: ";
            msg[..prefix.len()].copy_from_slice(prefix);
            msg[prefix.len()..prefix.len()+8].copy_from_slice(&buf[..8]);
            msg[prefix.len()+8] = b'\n';
            vga_print(core::str::from_utf8(&msg[..prefix.len()+9]).unwrap_or("uptime\n"), 0x07);
        }
        b"version" => { vga_print("ANKH Kernel v0.1.0 — AI-Native Capability-Secure Microkernel\n", 0x0B); }
        b"mem" => {
            vga_print("Memory: heap 4MB at 0x400000 | BSS zeroed | Stack 64KB\n", 0x07);
            vga_print("VGA: text mode 80x25 at 0xB8000\n", 0x07);
        }
        b"ps" => { vga_print("PID 0: shell (running)\n", 0x07); }
        b"ls" => { vga_print("/  /bin  /dev  /tmp  README.md  shell.elf\n", 0x07); }
        b"exit" => {
            vga_print("Halting CPU...\n", 0x0C);
            loop { unsafe { core::arch::asm!("hlt"); } }
        }
        _ => {
            if cmd.starts_with(b"echo ") {
                vga_print(core::str::from_utf8(&cmd[5..]).unwrap_or("?"), 0x07);
                vga_print("\n", 0x07);
            } else if !cmd.is_empty() {
                vga_print("Unknown command. Type 'help' for list.\n", 0x0C);
            }
        }
    }
}

fn handle_char(ch: char) {
    unsafe {
        match ch {
            '\r' | '\n' => {
                vga_print("\n", 0x07);
                let len = INPUT_LEN.min(128);
                let mut cmd_buf = [0u8; 128];
                cmd_buf[..len].copy_from_slice(&INPUT_BUF[..len]);
                INPUT_LEN = 0;
                process_cmd(&cmd_buf[..len]);
                vga_print_prompt();
            }
            '\x08' | '\x7F' => {
                if INPUT_LEN > 0 && CURSOR_X > 0 {
                    INPUT_LEN -= 1;
                    CURSOR_X -= 1;
                    vga_put(CURSOR_X, CURSOR_Y, b' ', 0x07);
                }
            }
            '\x03' => {
                vga_print("^C\n", 0x0C);
                INPUT_LEN = 0;
                vga_print_prompt();
            }
            c if c.is_ascii_graphic() || c == ' ' => {
                let byte = c as u8;
                if INPUT_LEN < INPUT_BUF.len() {
                    INPUT_BUF[INPUT_LEN] = byte;
                    INPUT_LEN += 1;
                    vga_put(CURSOR_X, CURSOR_Y, byte, 0x0F);
                    CURSOR_X += 1;
                    if CURSOR_X >= COLS {
                        CURSOR_X = 0;
                        CURSOR_Y += 1;
                        if CURSOR_Y >= ROWS { vga_scroll(); CURSOR_Y = ROWS - 1; }
                    }
                }
            }
            _ => {}
        }
    }
}

pub fn shell_main() {
    unsafe {
        vga_clear();
        vga_print("╔══════════════════════════════════════════╗\n", 0x0B);
        vga_print("║   ANKH OS v0.1.0 — Kernel Shell         ║\n", 0x0B);
        vga_print("║   AI-Native Capability-Secure Microkernel║\n", 0x0B);
        vga_print("╚══════════════════════════════════════════╝\n", 0x0B);
        vga_print("Type 'help' for commands.\n\n", 0x08);
        vga_print_prompt();
    }

    loop {
        unsafe {
            // Try keyboard first
            if let Some(sc) = keyboard::read() {
                if let Some(ch) = keyboard::to_ascii(sc) {
                    handle_char(ch);
                }
            }
            // Also try serial input (COM1 polling)
            while crate::kernel::io::serial_has_byte() {
                let byte = crate::kernel::io::serial_read_byte();
                if byte != 0 {
                    handle_char(byte as char);
                }
            }
            for _ in 0..200 { core::arch::asm!("pause"); }
        }
    }
}
