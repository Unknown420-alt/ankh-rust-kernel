//! Serial Port Output

use core::fmt;

/// Serial port I/O ports
pub const COM1_PORT: u16 = 0x3F8;
const COM2_PORT: u16 = 0x2F8;

/// Serial port register offsets
const DATA_REG: u16 = 0;
const INTERRUPT_ENABLE: u16 = 1;
const FIFO_CONTROL: u16 = 2;
const LINE_CONTROL: u16 = 3;
const MODEM_CONTROL: u16 = 4;
const LINE_STATUS: u16 = 5;

/// Line status bits
const LSR_TX_READY: u8 = 0x20;

pub struct SerialPort {
    port: u16,
}

impl SerialPort {
    /// Initialize a serial port
    pub unsafe fn new(port: u16) -> Option<Self> {
        let serial = SerialPort { port };

        // Disable interrupts
        serial.write_reg(INTERRUPT_ENABLE, 0x00);

        // Set DLAB to access divisor
        serial.write_reg(LINE_CONTROL, 0x80);

        // Set divisor to 1 (115200 baud)
        serial.write_reg(DATA_REG, 0x01);
        serial.write_reg(INTERRUPT_ENABLE, 0x00);

        // 8 bits, no parity, 1 stop bit
        serial.write_reg(LINE_CONTROL, 0x03);

        // Enable FIFO, clear TX/RX
        serial.write_reg(FIFO_CONTROL, 0x07);

        // Enable IRQs (we're not using them but for loopback test)
        serial.write_reg(MODEM_CONTROL, 0x0B);

        // Disable interrupts again
        serial.write_reg(INTERRUPT_ENABLE, 0x00);

        // Check if we're working - try to read
        serial.read_reg(LINE_STATUS);
        serial.read_reg(DATA_REG);

        Some(serial)
    }

    unsafe fn write_reg(&self, offset: u16, val: u8) {
        core::ptr::write_volatile((self.port + offset) as *mut u8, val);
    }

    unsafe fn read_reg(&self, offset: u16) -> u8 {
        core::ptr::read_volatile((self.port + offset) as *const u8)
    }

    /// Write a byte to the serial port
    pub fn write_byte(&self, byte: u8) {
        unsafe {
            // Wait for TX buffer to be empty
            while self.read_reg(LINE_STATUS) & LSR_TX_READY == 0 {}
            self.write_reg(DATA_REG, byte);
        }
    }

    /// Write a string
    pub fn write_string(&self, s: &str) {
        for byte in s.bytes() {
            self.write_byte(byte);
        }
    }

    /// Write a hex number
    pub fn write_hex(&self, val: usize) {
        let digits = b"0123456789ABCDEF";
        let mut buf = [0u8; 16];
        let mut i = 16;

        if val == 0 {
            self.write_byte(b'0');
            return;
        }

        let mut v = val;
        while v > 0 {
            i -= 1;
            buf[i] = digits[(v & 0xF) as usize];
            v >>= 4;
        }

        self.write_string(core::str::from_utf8(&buf[i..]).unwrap_or("?"));
    }
}

impl fmt::Write for SerialPort {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.write_string(s);
        Ok(())
    }
}

/// Global serial port instance
static mut SERIAL: Option<SerialPort> = None;

/// Initialize serial output
pub fn init() {
    unsafe {
        SERIAL = SerialPort::new(COM1_PORT);
    }
    // Can't use println here yet
}

/// Print macro
#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {
        // Early print until serial is initialized
        $crate::kernel::io::early_print(&format!($($arg)*))
    };
}

/// Println macro
#[macro_export]
macro_rules! println {
    () => { $crate::print!("\n") };
    ($($arg:tt)*) => {
        $crate::print!($($arg)*);
        $crate::kernel::io::early_print("\n")
    };
}

/// Early print before serial is initialized
pub fn early_print(s: &str) {
    // Polling I/O - wait for TX ready then write
    unsafe {
        let port = COM1_PORT;
        for byte in s.bytes() {
            while core::ptr::read_volatile((port + LINE_STATUS) as *const u8) & LSR_TX_READY == 0 {}
            core::ptr::write_volatile((port + DATA_REG) as *mut u8, byte);
        }
    }
}

/// Print hex value for debugging
pub fn early_print_hex(mut val: usize) {
    let mut buf = [0u8; 16];
    let mut i = 0;
    if val == 0 {
        early_print("0x0");
        return;
    }
    while val > 0 {
        let digit = val & 0xF;
        buf[i] = if digit < 10 {
            b'0' + digit as u8
        } else {
            b'A' + (digit - 10) as u8
        };
        i += 1;
        val >>= 4;
    }
    early_print("0x");
    // Reverse and print
    for j in (0..i).rev() {
        unsafe {
            let port = COM1_PORT;
            while core::ptr::read_volatile((port + LINE_STATUS) as *const u8) & LSR_TX_READY == 0 {}
            core::ptr::write_volatile((port + DATA_REG) as *mut u8, buf[j]);
        }
    }
}
