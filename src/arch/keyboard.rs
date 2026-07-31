//! PS/2 Keyboard Driver

pub mod keyboard {
    pub const DATA_PORT: u16 = 0x60;
    pub const STATUS_PORT: u16 = 0x64;
    const CONFIG_PORT: u16 = 0x64;

    const OUTPUT_BUFFER: u8 = 0x01;
    const INPUT_BUFFER: u8 = 0x02;

    #[inline]
    unsafe fn inb(port: u16) -> u8 {
        let val: u8;
        core::arch::asm!("in al, dx", out("al") val, in("dx") port);
        val
    }

    #[inline]
    unsafe fn outb(port: u16, val: u8) {
        core::arch::asm!("out dx, al", in("dx") port, in("al") val);
    }

    pub static mut KEYBOARD_BUF: [u8; 256] = [0; 256];
    pub static mut KEY_EXT_BUF: [bool; 256] = [false; 256]; // true if extended key
    pub static mut KEY_HEAD: usize = 0;
    pub static mut KEY_TAIL: usize = 0;

    pub static mut KBD_ISR_COUNT: u64 = 0;
    pub static mut KBD_SC_STORED: u64 = 0;
    pub static mut CTRL_HELD: bool = false;
    pub static mut SHIFT_HELD: bool = false;
    pub static mut ALT_HELD: bool = false;

    // Extended prefix tracking
    static mut EXTENDED_PENDING: bool = false;

    pub fn init() {
        unsafe {
            // Flush any pending PS/2 data
            for _ in 0..32 {
                if inb(STATUS_PORT) & OUTPUT_BUFFER != 0 {
                    let _ = inb(DATA_PORT);
                }
            }

            // Enable first PS/2 port
            for _ in 0..10000 {
                if inb(STATUS_PORT) & INPUT_BUFFER == 0 { break; }
            }
            outb(STATUS_PORT, 0xAE);

            // Wait for controller ready
            for _ in 0..10000 {
                if inb(STATUS_PORT) & INPUT_BUFFER == 0 { break; }
            }

            // Read configuration byte to verify/ensure keyboard translation (bit 6) is ON
            for _ in 0..10000 {
                if inb(STATUS_PORT) & INPUT_BUFFER == 0 { break; }
            }
            outb(STATUS_PORT, 0x20); // Read Configuration Byte
            for _ in 0..10000 {
                if inb(STATUS_PORT) & OUTPUT_BUFFER != 0 { break; }
            }
            let cfg = inb(DATA_PORT);
            // Bit 6 = Keyboard Translation (1 = Set 2 ? Set 1 translation ON)
            if cfg & 0x40 == 0 {
                // Translation off   enable it
                let new_cfg = cfg | 0x40;
                for _ in 0..10000 {
                    if inb(STATUS_PORT) & INPUT_BUFFER == 0 { break; }
                }
                outb(STATUS_PORT, 0x60); // Write Configuration Byte
                for _ in 0..10000 {
                    if inb(STATUS_PORT) & INPUT_BUFFER == 0 { break; }
                }
                outb(DATA_PORT, new_cfg);
                for _ in 0..10000 {
                    if inb(STATUS_PORT) & INPUT_BUFFER == 0 { break; }
                }
            }

            // Enable scanning on keyboard device
            outb(DATA_PORT, 0xF4);
            // Wait for ACK (0xFA)
            for _ in 0..10000 {
                if inb(STATUS_PORT) & OUTPUT_BUFFER != 0 {
                    let ack = inb(DATA_PORT);
                    if ack == 0xFA { break; }
                }
            }

            EXTENDED_PENDING = false;
        }
    }

    pub fn handle() {
        unsafe {
            KBD_ISR_COUNT += 1;
            let status = inb(STATUS_PORT);
            if status & OUTPUT_BUFFER == 0 {
                return;
            }
            let sc = inb(DATA_PORT);

            // Track modifier keys (Set 1 scancodes)
            match sc {
                0x1D => { CTRL_HELD = true; return; }  // Ctrl make
                0x9D => { CTRL_HELD = false; return; } // Ctrl break
                0x2A => { SHIFT_HELD = true; return; }  // Left Shift make
                0xAA => { SHIFT_HELD = false; return; } // Left Shift break
                0x36 => { SHIFT_HELD = true; return; }  // Right Shift make
                0xB6 => { SHIFT_HELD = false; return; } // Right Shift break
                0x38 => { ALT_HELD = true; return; }    // Alt make
                0xB8 => { ALT_HELD = false; return; }   // Alt break
                _ => {}
            }

            // Handle 0xE0 extended prefix
            if sc == 0xE0 {
                EXTENDED_PENDING = true;
                return;
            }

            // Extended prefix second byte   mark as extended
            let is_extended = EXTENDED_PENDING;
            EXTENDED_PENDING = false;

            // Store make codes (bit 7 clear = key press)
            if sc & 0x80 == 0 {
                let next = (KEY_TAIL + 1) % 256;
                if next != KEY_HEAD {
                    KEYBOARD_BUF[KEY_TAIL] = sc;
                    KEY_EXT_BUF[KEY_TAIL] = is_extended;
                    KEY_TAIL = next;
                    KBD_SC_STORED += 1;
                }
            }
            // Break codes (bit 7 set) are dropped   the modifier break codes above
            // were already handled, other break codes are ignored.
        }
    }

    pub fn read() -> Option<u8> {
        unsafe {
            if KEY_HEAD != KEY_TAIL {
                let k = KEYBOARD_BUF[KEY_HEAD];
                KEY_HEAD = (KEY_HEAD + 1) % 256;
                Some(k)
            } else {
                None
            }
        }
    }

    pub fn read_extended() -> Option<(u8, bool)> {
        unsafe {
            if KEY_HEAD != KEY_TAIL {
                let k = KEYBOARD_BUF[KEY_HEAD];
                let ext = KEY_EXT_BUF[KEY_HEAD];
                KEY_HEAD = (KEY_HEAD + 1) % 256;
                Some((k, ext))
            } else {
                None
            }
        }
    }

    pub fn has_key() -> bool {
        unsafe { KEY_HEAD != KEY_TAIL }
    }

    pub fn to_ascii(code: u8) -> Option<char> {
        let shifted = unsafe { SHIFT_HELD };
        let c = match code {
            // Escape, Enter, Backspace, Tab, Space (not affected by shift)
            0x01 => '\x1b', // Escape
            0x1C => '\n',   // Enter
            0x0E => '\x08', // Backspace
            0x0F => '\t',   // Tab
            0x39 => ' ',    // Space
            // Letters   uppercase if shift held
            0x1E => if shifted { 'A' } else { 'a' },
            0x30 => if shifted { 'B' } else { 'b' },
            0x2E => if shifted { 'C' } else { 'c' },
            0x20 => if shifted { 'D' } else { 'd' },
            0x12 => if shifted { 'E' } else { 'e' },
            0x21 => if shifted { 'F' } else { 'f' },
            0x22 => if shifted { 'G' } else { 'g' },
            0x23 => if shifted { 'H' } else { 'h' },
            0x17 => if shifted { 'I' } else { 'i' },
            0x24 => if shifted { 'J' } else { 'j' },
            0x25 => if shifted { 'K' } else { 'k' },
            0x26 => if shifted { 'L' } else { 'l' },
            0x32 => if shifted { 'M' } else { 'm' },
            0x31 => if shifted { 'N' } else { 'n' },
            0x18 => if shifted { 'O' } else { 'o' },
            0x19 => if shifted { 'P' } else { 'p' },
            0x10 => if shifted { 'Q' } else { 'q' },
            0x13 => if shifted { 'R' } else { 'r' },
            0x1F => if shifted { 'S' } else { 's' },
            0x14 => if shifted { 'T' } else { 't' },
            0x16 => if shifted { 'U' } else { 'u' },
            0x2F => if shifted { 'V' } else { 'v' },
            0x11 => if shifted { 'W' } else { 'w' },
            0x2D => if shifted { 'X' } else { 'x' },
            0x15 => if shifted { 'Y' } else { 'y' },
            0x2C => if shifted { 'Z' } else { 'z' },
            // Number row   shifted gives symbols
            0x02 => if shifted { '!' } else { '1' },
            0x03 => if shifted { '@' } else { '2' },
            0x04 => if shifted { '#' } else { '3' },
            0x05 => if shifted { '$' } else { '4' },
            0x06 => if shifted { '%' } else { '5' },
            0x07 => if shifted { '^' } else { '6' },
            0x08 => if shifted { '&' } else { '7' },
            0x09 => if shifted { '*' } else { '8' },
            0x0A => if shifted { '(' } else { '9' },
            0x0B => if shifted { ')' } else { '0' },
            // Symbol keys
            0x1A => if shifted { '{' } else { '[' },
            0x1B => if shifted { '}' } else { ']' },
            0x27 => if shifted { ':' } else { ';' },
            0x28 => if shifted { '"' } else { '\'' },
            0x33 => if shifted { '<' } else { ',' },
            0x34 => if shifted { '>' } else { '.' },
            0x35 => if shifted { '?' } else { '/' },
            0x29 => if shifted { '~' } else { '`' },
            0x0C => if shifted { '_' } else { '-' },
            0x0D => if shifted { '+' } else { '=' },
            0x2B => '\t',   // Tab (backtab, scancode 0x0F is forward tab)
            // Function keys as escape sequences
            0x3B => '\x1b', // F1   caller can detect via extended handling
            _ => return None,
        };
        Some(c)
    }
}