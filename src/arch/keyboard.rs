//! PS/2 Keyboard Driver

pub mod keyboard {
    pub const DATA_PORT: u16 = 0x60;
    pub const STATUS_PORT: u16 = 0x64;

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
    pub static mut KEY_HEAD: usize = 0;
    pub static mut KEY_TAIL: usize = 0;

    pub fn init() {
        unsafe {
            // Flush any pending PS/2 data
            for _ in 0..32 {
                if inb(STATUS_PORT) & OUTPUT_BUFFER != 0 {
                    let _ = inb(DATA_PORT);
                }
            }
            // Enable keyboard scanning
            while inb(STATUS_PORT) & INPUT_BUFFER != 0 {}
            outb(STATUS_PORT, 0xAE);
            while inb(STATUS_PORT) & INPUT_BUFFER != 0 {}
            outb(DATA_PORT, 0xF4);
        }
    }

    pub fn handle() {
        unsafe {
            let status = inb(STATUS_PORT);
            if status & OUTPUT_BUFFER == 0 {
                return;
            }
            let sc = inb(DATA_PORT);
            if sc == 0xF0 {
                // Break code prefix — consume the actual scancode
                if inb(STATUS_PORT) & OUTPUT_BUFFER != 0 {
                    let _ = inb(DATA_PORT);
                }
            } else if sc != 0xE0 && sc != 0x00 {
                // Skip extended prefix and null bytes; store valid scancodes
                let next = (KEY_TAIL + 1) % 256;
                if next != KEY_HEAD {
                    // Buffer not full — store the scancode
                    KEYBOARD_BUF[KEY_TAIL] = sc;
                    KEY_TAIL = next;
                }
                // If full, silently drop the scancode (overflow protection)
            }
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

    pub fn has_key() -> bool {
        unsafe { KEY_HEAD != KEY_TAIL }
    }

    pub fn to_ascii(code: u8) -> Option<char> {
        let c = match code {
            0x01 => '\x1b', // Escape
            0x1C => '\n',   // Enter
            0x0E => '\x08', // Backspace
            0x0F => '\t',   // Tab
            0x39 => ' ',    // Space
            // Letters
            0x1E => 'a', 0x30 => 'b', 0x2E => 'c', 0x20 => 'd',
            0x12 => 'e', 0x21 => 'f', 0x22 => 'g', 0x23 => 'h',
            0x17 => 'i', 0x24 => 'j', 0x25 => 'k', 0x26 => 'l',
            0x32 => 'm', 0x31 => 'n', 0x18 => 'o', 0x19 => 'p',
            0x10 => 'q', 0x13 => 'r', 0x1F => 's', 0x14 => 't',
            0x16 => 'u', 0x2F => 'v', 0x11 => 'w', 0x2D => 'x',
            0x15 => 'y', 0x2C => 'z',
            // Numbers
            0x02 => '1', 0x03 => '2', 0x04 => '3', 0x05 => '4',
            0x06 => '5', 0x07 => '6', 0x08 => '7', 0x09 => '8',
            0x0A => '9', 0x0B => '0',
            // Common symbols (unshifted)
            0x1A => '[', 0x1B => ']', 0x27 => ';', 0x28 => '\'',
            0x33 => ',', 0x34 => '.', 0x35 => '/', 0x29 => '`',
            0x0C => '-', 0x0D => '=',
            // Function keys as escape sequences
            0x3B => '\x1b', // F1 — caller can detect via extended handling
            _ => return None,
        };
        Some(c)
    }
}
