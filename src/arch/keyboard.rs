//! PS/2 Keyboard Driver

pub mod keyboard {
    pub const DATA_PORT: u16 = 0x60;
    pub const STATUS_PORT: u16 = 0x64;

    const OUTPUT_BUFFER: u8 = 0x01;
    const INPUT_BUFFER: u8 = 0x02;

    pub static mut KEYBOARD_BUF: [u8; 256] = [0; 256];
    pub static mut KEY_HEAD: usize = 0;
    pub static mut KEY_TAIL: usize = 0;

    pub fn init() {
        unsafe {
            while core::ptr::read_volatile(STATUS_PORT as *const u8) & INPUT_BUFFER != 0 {}
            core::ptr::write_volatile(STATUS_PORT as *mut u8, 0xAE);
            while core::ptr::read_volatile(STATUS_PORT as *const u8) & INPUT_BUFFER != 0 {}
            core::ptr::write_volatile(DATA_PORT as *mut u8, 0xF4);
        }
    }

    pub fn handle() {
        unsafe {
            let status = core::ptr::read_volatile(STATUS_PORT as *const u8);
            if status & OUTPUT_BUFFER == 0 {
                return;
            }
            let sc = core::ptr::read_volatile(DATA_PORT as *const u8);
            // 0xF0 is the break-code prefix (key release).
            // Read and discard the next byte (the actual scancode) too.
            if sc == 0xF0 {
                // Wait for next byte from the keyboard controller
                loop {
                    let s = core::ptr::read_volatile(STATUS_PORT as *const u8);
                    if s & OUTPUT_BUFFER != 0 {
                        let _ = core::ptr::read_volatile(DATA_PORT as *const u8);
                        break;
                    }
                }
            } else {
                KEYBOARD_BUF[KEY_TAIL] = sc;
                KEY_TAIL = (KEY_TAIL + 1) % 256;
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
            0x01 => '\x1b',
            0x1C => '\n',
            0x0E => '\x08',
            0x0F => '\t',
            0x39 => ' ',
            0x1E => 'a',
            0x30 => 'b',
            0x2E => 'c',
            0x20 => 'd',
            0x12 => 'e',
            0x21 => 'f',
            0x22 => 'g',
            0x23 => 'h',
            0x17 => 'i',
            0x24 => 'j',
            0x25 => 'k',
            0x26 => 'l',
            0x32 => 'm',
            0x31 => 'n',
            0x18 => 'o',
            0x19 => 'p',
            0x10 => 'q',
            0x13 => 'r',
            0x1F => 's',
            0x14 => 't',
            0x16 => 'u',
            0x2F => 'v',
            0x11 => 'w',
            0x2D => 'x',
            0x15 => 'y',
            0x2C => 'z',
            0x02 => '1',
            0x03 => '2',
            0x04 => '3',
            0x05 => '4',
            0x06 => '5',
            0x07 => '6',
            0x08 => '7',
            0x09 => '8',
            0x0A => '9',
            0x0B => '0',
            _ => return None,
        };
        Some(c)
    }
}
