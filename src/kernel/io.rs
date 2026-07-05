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
        let port = self.port + offset;
        core::arch::asm!("out dx, al", in("dx") port, in("al") val);
    }

    unsafe fn read_reg(&self, offset: u16) -> u8 {
        let port = self.port + offset;
        let val: u8;
        core::arch::asm!("in al, dx", out("al") val, in("dx") port);
        val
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

/// Initialize serial output and enable RX interrupt
pub fn init() {
    unsafe {
        SERIAL = SerialPort::new(COM1_PORT);
        // Enable RX data available interrupt (IER bit 0)
        outb(COM1_PORT + INTERRUPT_ENABLE, 0x01);
        // Ensure IRQ4 (COM1) is unmasked in PIC — something may have re-masked it
        let mask = core::ptr::read_volatile(0x21u16 as *const u8);
        core::ptr::write_volatile(0x21u16 as *mut u8, mask & !0x10);
    }
}

/// Print macro — uses early_print (no heap allocation needed)
#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {
        $crate::kernel::io::early_print(&format!($($arg)*))
    };
}

/// Println macro
#[macro_export]
macro_rules! println {
    () => { $crate::kernel::io::early_print("\n") };
    ($($arg:tt)*) => {
        $crate::kernel::io::early_print(&format!($($arg)*));
        $crate::kernel::io::early_print("\n")
    };
}

/// Serial RX ring buffer (filled by COM1 IRQ4 handler)
pub static mut RX_BUF: [u8; 256] = [0u8; 256];
pub static mut RX_COUNT: u64 = 0;
pub static mut RX_HEAD: usize = 0;
pub static mut RX_TAIL: usize = 0;
pub static mut RX_FIRST_BYTE: bool = true;

/// Set to 1 when ring 3 shell owns the serial line.
/// Kernel shell's process_key checks this and skips reading when set.
/// Ring 3's serial_read_buf uses it to spin-wait instead of returning -1.
pub static mut RING3_ACTIVE: u32 = 0;

pub unsafe fn inb(port: u16) -> u8 {
    let val: u8;
    core::arch::asm!("in al, dx", out("al") val, in("dx") port);
    val
}

pub unsafe fn outb(port: u16, val: u8) {
    core::arch::asm!("out dx, al", in("dx") port, in("al") val);
}

pub unsafe fn inl(port: u16) -> u32 {
    let val: u32;
    core::arch::asm!("in eax, dx", out("eax") val, in("dx") port);
    val
}

pub unsafe fn outl(port: u16, val: u32) {
    core::arch::asm!("out dx, eax", in("dx") port, in("eax") val);
}

pub unsafe fn inw(port: u16) -> u16 {
    let val: u16;
    core::arch::asm!("in ax, dx", out("ax") val, in("dx") port);
    val
}

pub unsafe fn outw(port: u16, val: u16) {
    core::arch::asm!("out dx, ax", in("dx") port, in("ax") val);
}

pub unsafe fn out16(port: u16, val: u16) {
    core::arch::asm!("out dx, ax", in("dx") port, in("ax") val);
}

pub unsafe fn in16(port: u16) -> u16 {
    let val: u16;
    core::arch::asm!("in ax, dx", out("ax") val, in("dx") port);
    val
}

/// Called from COM1 IRQ handler (vector 0x24)
pub fn com1_receive() {
    unsafe {
        RX_COUNT += 1;
        let mut got_byte = false;
        loop {
            let status = inb(COM1_PORT + LINE_STATUS);
            if status & 0x01 == 0 { break; }
            let byte = inb(COM1_PORT + DATA_REG);
            got_byte = true;
            let next = (RX_HEAD + 1) % 256;
            if next != RX_TAIL {
                RX_BUF[RX_HEAD] = byte;
                RX_HEAD = next;
            }
        }
        if got_byte && RX_FIRST_BYTE {
            RX_FIRST_BYTE = false;
        }
        crate::arch::boot::pic::end_of_interrupt(4);
    }
}

pub fn serial_has_byte() -> bool {
    // Direct UART poll: read LSR register from COM1
    unsafe {
        let lsr: u8;
        core::arch::asm!("in al, dx", out("al") lsr, in("dx") COM1_PORT + LINE_STATUS);
        lsr & 0x01 != 0
    }
}

pub fn serial_read_byte() -> u8 {
    // Read data register directly from COM1
    unsafe {
        let byte: u8;
        core::arch::asm!("in al, dx", out("al") byte, in("dx") COM1_PORT);
        byte
    }
}

/// Read up to `count` bytes from the serial ring buffer into `buf`.
/// Returns number of bytes read, or -1 if no data available after timeout.
/// When ring3 is foreground, spin-waits for data (timer preempts us).
pub fn serial_read_buf(buf: *mut u8, count: usize) -> isize {
    if count == 0 {
        return 0;
    }

    // Drain ring buffer (filled by IRQ4)
    let mut total = 0usize;
    unsafe {
        while RX_HEAD != RX_TAIL && total < count {
            let b = RX_BUF[RX_TAIL];
            RX_TAIL = (RX_TAIL + 1) % 256;
            *buf.add(total) = b;
            total += 1;
        }
    }

    if total > 0 {
        return total as isize;
    }

    // If ring buffer empty, try UART poll with SHORT timeout (5 iterations)
    for _ in 0..5 {
        unsafe {
            if serial_has_byte() {
                let b = serial_read_byte();
                *buf.add(total) = b;
                total += 1;
                early_print(core::str::from_utf8(&[b]).unwrap_or(""));
                break;
            } else {
                core::arch::asm!("pause");
            }
        }
    }

    // When ring 3 owns serial, spin-wait for IRQ to deliver data
    if unsafe { core::ptr::read_volatile(&crate::kernel::io::RING3_ACTIVE) != 0 } {
        for _ in 0..200_000 {
            unsafe {
                while RX_HEAD != RX_TAIL && total < count {
                    let b = RX_BUF[RX_TAIL];
                    RX_TAIL = (RX_TAIL + 1) % 256;
                    *buf.add(total) = b;
                    total += 1;
                }
            }
            if total > 0 {
                return total as isize;
            }
            unsafe {
                if serial_has_byte() {
                    let b = serial_read_byte();
                    *buf.add(total) = b;
                    total += 1;
                    break;
                }
            }
            unsafe { core::arch::asm!("pause"); }
        }
        return if total > 0 { total as isize } else { -1 };
    }

    // Non-ring3 path: short poll
    for _ in 0..5 {
        unsafe {
            if serial_has_byte() {
                let b = serial_read_byte();
                *buf.add(total) = b;
                total += 1;
                early_print(core::str::from_utf8(&[b]).unwrap_or(""));
                break;
            }
        }
        unsafe { core::arch::asm!("pause"); }
    }

    if total > 0 { total as isize } else { -1 }
}

/// Early print before serial is initialized
pub fn early_print(s: &str) {
    unsafe {
        let port = COM1_PORT;
        for byte in s.bytes() {
            let mut status: u8;
            loop {
                core::arch::asm!("in al, dx", out("al") status, in("dx") port + LINE_STATUS);
                if status & LSR_TX_READY != 0 { break; }
            }
            core::arch::asm!("out dx, al", in("dx") port + DATA_REG, in("al") byte);
        }
        // Also write to VGA text buffer so output appears in QEMU window
        crate::arch::vga::print(s);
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
            let mut status: u8;
            loop {
                core::arch::asm!("in al, dx", out("al") status, in("dx") port + LINE_STATUS);
                if status & LSR_TX_READY != 0 { break; }
            }
            core::arch::asm!("out dx, al", in("dx") port + DATA_REG, in("al") buf[j]);
        }
    }
}
