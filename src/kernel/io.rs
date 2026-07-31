//! Serial Port Output

use core::fmt;
use core::sync::atomic::{AtomicU8, AtomicU64, Ordering};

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
        // Enable RX data available interrupt (IER bit 0)
        outb(COM1_PORT + INTERRUPT_ENABLE, 0x01);
        // Ensure IRQ4 (COM1) is unmasked in PIC — use I/O port access
        let mask = inb(0x21);
        outb(0x21, mask & !0x10);
        // Test: read LSR to verify UART is accessible
        let lsr = inb(COM1_PORT + LINE_STATUS);
        early_print("[UART] init LSR=0x");
        early_print_hex(lsr as usize);
        early_print("\n");
    }
}

/// Stack buffer writer for formatting without heap allocation
pub struct StackWriter {
    buf: [u8; 1024],
    pos: usize,
}

impl StackWriter {
    pub fn new() -> Self {
        StackWriter { buf: [0u8; 1024], pos: 0 }
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.pos]).unwrap_or("")
    }
}

impl fmt::Write for StackWriter {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let remaining = self.buf.len() - self.pos;
        let to_write = remaining.min(bytes.len());
        self.buf[self.pos..self.pos + to_write].copy_from_slice(&bytes[..to_write]);
        self.pos += to_write;
        Ok(())
    }
}

/// Print macro — uses StackWriter to avoid heap allocation
#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {{
        let mut writer = $crate::kernel::io::StackWriter::new();
        let _ = core::fmt::write(&mut writer, core::format_args!($($arg)*));
        $crate::kernel::io::early_print(writer.as_str());
    }};
}

/// Println macro
#[macro_export]
macro_rules! println {
    () => { $crate::kernel::io::early_print("\n") };
    ($($arg:tt)*) => {{
        let mut writer = $crate::kernel::io::StackWriter::new();
        let _ = core::fmt::write(&mut writer, core::format_args!($($arg)*));
        $crate::kernel::io::early_print(writer.as_str());
        $crate::kernel::io::early_print("\n");
    }};
}

/// Serial RX ring buffer (filled by COM1 IRQ4 handler)
pub static mut RX_BUF: [u8; 256] = [0u8; 256];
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



/// Called from COM1 IRQ handler (vector 0x24)
pub fn com1_receive() {
    unsafe {
        // Drain ALL bytes from UART FIFO into ring buffer
        loop {
            let status = inb(COM1_PORT + LINE_STATUS);
            if status & 0x01 == 0 { break; }
            let byte = inb(COM1_PORT + DATA_REG);
            let next = (RX_HEAD + 1) % 256;
            if next != RX_TAIL {
                RX_BUF[RX_HEAD] = byte;
                core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
                RX_HEAD = next;
            }
        }
        // Send End-Of-Interrupt to re-arm IRQ4 in the PIC
        crate::arch::boot::pic::end_of_interrupt(4);

        // Post-EOI drain: edge-triggered PIC (8259A) misses the rising edge
        // when a byte arrives between the last LSR=0 check above and EOI.
        // The UART's INTR pin stays HIGH, the PIC sees no RISING EDGE, and
        // the next byte is LOST (no IRQ4 fires).  This manifests as
        // "shell stops responding" — the ring buffer never sees the byte.
        //
        // One LSR poke after EOI catches that orphan: we read the byte
        // into the ring buffer and leave the PIC re-armed for the next
        // rising edge.
        let status = inb(COM1_PORT + LINE_STATUS);
        if status & 0x01 != 0 {
            let byte = inb(COM1_PORT + DATA_REG);
            let next = (RX_HEAD + 1) % 256;
            if next != RX_TAIL {
                RX_BUF[RX_HEAD] = byte;
                core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
                RX_HEAD = next;
            }
            // NOTE: no second EOI here — the byte was already in the
            // FIFO before EOI, so its INTR edge was consumed; reading it
            // clears LSR and drops INTR so the PIC sees a fresh low→high
            // edge on the *next* byte.
        }
        if RX_FIRST_BYTE {
            RX_FIRST_BYTE = false;
        }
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

/// Atomic check-and-read: returns Some(byte) if data is available, else None.
/// Combines has_byte + read_byte into a single operation to minimize the race
/// window where IRQ4 drains the UART between the two calls.
pub fn serial_try_read() -> Option<u8> {
    unsafe {
        let lsr: u8;
        core::arch::asm!("in al, dx", out("al") lsr, in("dx") COM1_PORT + LINE_STATUS);
        if lsr & 0x01 != 0 {
            let byte: u8;
            core::arch::asm!("in al, dx", out("al") byte, in("dx") COM1_PORT);
            Some(byte)
        } else {
            None
        }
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
        for _ in 0..1000 {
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

    if total > 0 { total as isize } else { -1 }
}

static mut VGA_ROW: usize = 0;
static mut VGA_COL: usize = 0;
static mut VBE_ACTIVE: bool = false;
/// Actual framebuffer base address, set by VBE init. 0 = not mapped.
static mut VBE_FB_BASE: usize = 0;

// ---------- VGA text mode (0xB8000, 80x25, 2 bytes/cell) ----------
static mut VGA_TX: usize = 0; // VGA text mode cursor column
static mut VGA_TY: usize = 0; // VGA text mode cursor row

/// Scroll the VGA text mode buffer (0xB8000) up by one line, clear bottom row.
unsafe fn vga_text_scroll() {
    let vga = 0xB8000 as *mut u16;
    for y in 1..25 {
        for x in 0..80 {
            let val = core::ptr::read_volatile(vga.add(y * 80 + x));
            core::ptr::write_volatile(vga.add((y - 1) * 80 + x), val);
        }
    }
    for x in 0..80 {
        core::ptr::write_volatile(vga.add(24 * 80 + x), (0x07u16) << 8 | b' ' as u16);
    }
}

/// Called after VGA text mode screen clear to resync the early_print cursor.
pub unsafe fn vga_text_reset_cursor() {
    VGA_TX = 0;
    VGA_TY = 0;
}

unsafe fn vga_update_hardware_cursor() {
    let pos = VGA_TY * 80 + VGA_TX;
    core::arch::asm!("out dx, al", in("dx") 0x3D4u16, in("al") 0x0Eu8);
    core::arch::asm!("out dx, al", in("dx") 0x3D5u16, in("al") (pos >> 8) as u8);
    core::arch::asm!("out dx, al", in("dx") 0x3D4u16, in("al") 0x0Fu8);
    core::arch::asm!("out dx, al", in("dx") 0x3D5u16, in("al") (pos & 0xFF) as u8);
}

/// Enable VBE framebuffer writes. Safe to call once VBE is initialized and
/// the framebuffer address (0xFD000000) is mapped in page tables.
pub unsafe fn vbe_set_active(active: bool) {
    VBE_ACTIVE = active;
}

/// Minimal 8x8 bitmap font for VGA framebuffer rendering
const FONT_8X8: [u8; 720] = [
    // Space (32)
    0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
    // ! (33)
    0x18,0x18,0x18,0x18,0x18,0x00,0x18,0x00,
    // " (34)
    0x6C,0x6C,0x6C,0x00,0x00,0x00,0x00,0x00,
    // # (35)
    0x6C,0xFE,0x6C,0xFE,0x6C,0x00,0x00,0x00,
    // $ (36)
    0x18,0x3E,0x60,0x3C,0x06,0x7C,0x18,0x00,
    // % (37)
    0xC6,0xCC,0x18,0x30,0x66,0xC6,0x00,0x00,
    // & (38)
    0x38,0x6C,0x38,0x76,0xDC,0xCC,0x76,0x00,
    // ' (39)
    0x18,0x18,0x30,0x00,0x00,0x00,0x00,0x00,
    // ( (40)
    0x0C,0x18,0x30,0x30,0x30,0x18,0x0C,0x00,
    // ) (41)
    0x30,0x18,0x0C,0x0C,0x0C,0x18,0x30,0x00,
    // * (42)
    0x00,0x66,0x3C,0xFF,0x3C,0x66,0x00,0x00,
    // + (43)
    0x00,0x18,0x18,0x7E,0x18,0x18,0x00,0x00,
    // , (44)
    0x00,0x00,0x00,0x00,0x00,0x18,0x18,0x30,
    // - (45)
    0x00,0x00,0x00,0x7E,0x00,0x00,0x00,0x00,
    // . (46)
    0x00,0x00,0x00,0x00,0x00,0x18,0x18,0x00,
    // / (47)
    0x06,0x0C,0x18,0x30,0x60,0x00,0x00,0x00,
    // 0-9 (48-57)
    0x3C,0x66,0x6E,0x76,0x66,0x66,0x3C,0x00,
    0x18,0x38,0x18,0x18,0x18,0x18,0x7E,0x00,
    0x3C,0x66,0x06,0x0C,0x30,0x60,0x7E,0x00,
    0x3C,0x66,0x06,0x1C,0x06,0x66,0x3C,0x00,
    0x0C,0x1C,0x3C,0x6C,0x7E,0x0C,0x0C,0x00,
    0x7E,0x60,0x7C,0x06,0x06,0x66,0x3C,0x00,
    0x3C,0x66,0x60,0x7C,0x66,0x66,0x3C,0x00,
    0x7E,0x06,0x0C,0x18,0x30,0x30,0x30,0x00,
    0x3C,0x66,0x66,0x3C,0x66,0x66,0x3C,0x00,
    0x3C,0x66,0x66,0x3E,0x06,0x66,0x3C,0x00,
    // : (58)
    0x00,0x18,0x18,0x00,0x18,0x18,0x00,0x00,
    // ; (59)
    0x00,0x18,0x18,0x00,0x18,0x18,0x30,0x00,
    // < (60)
    0x0C,0x18,0x30,0x60,0x30,0x18,0x0C,0x00,
    // = (61)
    0x00,0x00,0x7E,0x00,0x7E,0x00,0x00,0x00,
    // > (62)
    0x30,0x18,0x0C,0x06,0x0C,0x18,0x30,0x00,
    // ? (63)
    0x3C,0x66,0x06,0x0C,0x18,0x00,0x18,0x00,
    // @ (64)
    0x3C,0x66,0x6E,0x6E,0x60,0x62,0x3C,0x00,
    // A-Z (65-90)
    0x18,0x3C,0x66,0x66,0x7E,0x66,0x66,0x00,
    0x7C,0x66,0x66,0x7C,0x66,0x66,0x7C,0x00,
    0x3C,0x66,0x60,0x60,0x60,0x66,0x3C,0x00,
    0x78,0x6C,0x66,0x66,0x66,0x6C,0x78,0x00,
    0x7E,0x60,0x60,0x7C,0x60,0x60,0x7E,0x00,
    0x7E,0x60,0x60,0x7C,0x60,0x60,0x60,0x00,
    0x3C,0x66,0x60,0x6E,0x66,0x66,0x3C,0x00,
    0x66,0x66,0x66,0x7E,0x66,0x66,0x66,0x00,
    0x3C,0x18,0x18,0x18,0x18,0x18,0x3C,0x00,
    0x1E,0x0C,0x0C,0x0C,0x0C,0x6C,0x38,0x00,
    0x66,0x6C,0x78,0x70,0x78,0x6C,0x66,0x00,
    0x60,0x60,0x60,0x60,0x60,0x60,0x7E,0x00,
    0xC6,0xEE,0xFE,0xD6,0xC6,0xC6,0xC6,0x00,
    0x66,0x76,0x7E,0x7E,0x6E,0x66,0x66,0x00,
    0x3C,0x66,0x66,0x66,0x66,0x66,0x3C,0x00,
    0x7C,0x66,0x66,0x7C,0x60,0x60,0x60,0x00,
    0x3C,0x66,0x66,0x66,0x66,0x6C,0x76,0x00,
    0x7C,0x66,0x66,0x7C,0x78,0x6C,0x66,0x00,
    0x3C,0x66,0x60,0x3C,0x06,0x66,0x3C,0x00,
    0x7E,0x18,0x18,0x18,0x18,0x18,0x18,0x00,
    0x66,0x66,0x66,0x66,0x66,0x66,0x3C,0x00,
    0x66,0x66,0x66,0x66,0x66,0x3C,0x18,0x00,
    0xC6,0xC6,0xC6,0xD6,0xFE,0xEE,0xC6,0x00,
    0x66,0x66,0x3C,0x18,0x3C,0x66,0x66,0x00,
    0x66,0x66,0x66,0x3C,0x18,0x18,0x18,0x00,
    0x7E,0x06,0x0C,0x18,0x30,0x60,0x7E,0x00,
    // a-z (97-122)
    0x00,0x00,0x3C,0x06,0x3E,0x66,0x3E,0x00,
    0x60,0x60,0x7C,0x66,0x66,0x66,0x7C,0x00,
    0x00,0x00,0x3C,0x66,0x60,0x66,0x3C,0x00,
    0x06,0x06,0x3E,0x66,0x66,0x66,0x3E,0x00,
    0x00,0x00,0x3C,0x66,0x7E,0x60,0x3C,0x00,
    0x1C,0x36,0x30,0x7C,0x30,0x30,0x30,0x00,
    0x00,0x00,0x3E,0x66,0x66,0x3E,0x06,0x7C,
    0x60,0x60,0x7C,0x66,0x66,0x66,0x66,0x00,
    0x18,0x00,0x38,0x18,0x18,0x18,0x3C,0x00,
    0x0C,0x00,0x1C,0x0C,0x0C,0x0C,0x6C,0x38,
    0x60,0x60,0x66,0x6C,0x78,0x6C,0x66,0x00,
    0x38,0x18,0x18,0x18,0x18,0x18,0x3C,0x00,
    0x00,0x00,0xEC,0xFE,0xD6,0xD6,0xC6,0x00,
    0x00,0x00,0x7C,0x66,0x66,0x66,0x66,0x00,
    0x00,0x00,0x3C,0x66,0x66,0x66,0x3C,0x00,
    0x00,0x00,0x7C,0x66,0x66,0x7C,0x60,0x60,
    0x00,0x00,0x3E,0x66,0x66,0x3E,0x06,0x06,
    0x00,0x00,0x7C,0x66,0x60,0x60,0x60,0x00,
    0x00,0x00,0x3E,0x60,0x3C,0x06,0x7C,0x00,
    0x30,0x30,0x7C,0x30,0x30,0x36,0x1C,0x00,
    0x00,0x00,0x66,0x66,0x66,0x66,0x3E,0x00,
    0x00,0x00,0x66,0x66,0x66,0x3C,0x18,0x00,
    0x00,0x00,0xC6,0xD6,0xD6,0xFE,0x6C,0x00,
    0x00,0x00,0x66,0x3C,0x18,0x3C,0x66,0x00,
    0x00,0x00,0x66,0x66,0x66,0x3E,0x06,0x7C,
    0x00,0x00,0x7E,0x0C,0x18,0x30,0x7E,0x00,
    // { (123)
    0x0E,0x18,0x18,0x70,0x18,0x18,0x0E,0x00,
    // | (124)
    0x18,0x18,0x18,0x18,0x18,0x18,0x18,0x00,
    // } (125)
    0x70,0x18,0x18,0x0E,0x18,0x18,0x70,0x00,
    // ~ (126)
    0x76,0xDC,0x00,0x00,0x00,0x00,0x00,0x00,
    // DEL (127)
    0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,
];

/// Render a character to the VBE framebuffer at (x, y) in 8x8 pixels
unsafe fn fb_putchar(x: i32, y: i32, ch: u8, fg: u32) {
    if !VBE_ACTIVE { return; }
    let fb = 0xFD000000 as *mut u32;
    let pitch = 640; // pixels per row
    let idx = (ch as usize) * 8;
    if idx + 8 > FONT_8X8.len() { return; }
    for row in 0..8 {
        let bits = FONT_8X8[idx + row];
        for col in 0..8 {
            if bits & (0x80 >> col) != 0 {
                let px = ((y + row as i32) * pitch as i32 + x + col as i32) as usize;
                if px < 640 * 480 {
                    core::ptr::write_volatile(fb.add(px), fg);
                }
            }
        }
    }
}

/// Early print - writes to serial AND VBE framebuffer (0xFD000000)
pub fn early_print(s: &str) {
    unsafe {
        // Disable interrupts to prevent reentrancy and avoid silent-return BUSY guard.
        // Interrupts are restored at function exit. All ISRs (timer, serial) do NOT call
        // early_print, so this is purely a safety measure.
        let rflags: u64;
        core::arch::asm!("pushfq; pop {}; cli", out(reg) rflags);

        // Write to serial with timeout (65535 iterations then skip).
        // Send \r before \n to prevent stair-step on raw serial terminals.
        // Safety bound: prevent OOB read if null terminator is missing on raw pointers.
        const MAX_CHARS: usize = 4096;
        let mut char_count: usize = 0;
        let port = COM1_PORT;
        for byte in s.bytes() {
            if char_count >= MAX_CHARS { break; }
            char_count += 1;
            let mut status: u8;
            let mut timeout: u32 = 65535;
            if byte == b'\n' {
                // Send \r first
                loop {
                    core::arch::asm!("in al, dx", out("al") status, in("dx") port + LINE_STATUS);
                    if status & LSR_TX_READY != 0 { break; }
                    timeout -= 1;
                    if timeout == 0 { break; }
                    core::arch::asm!("pause");
                }
                core::arch::asm!("out dx, al", in("dx") port + DATA_REG, in("al") 0x0Du8);
                timeout = 65535;
            }
            loop {
                core::arch::asm!("in al, dx", out("al") status, in("dx") port + LINE_STATUS);
                if status & LSR_TX_READY != 0 { break; }
                timeout -= 1;
                if timeout == 0 { break; }
                core::arch::asm!("pause");
            }
            core::arch::asm!("out dx, al", in("dx") port + DATA_REG, in("al") byte);
        }
        // Write to VGA text mode buffer at 0xB8000 (80x25, 2 bytes/cell)
        {
            // Sync from arch::vga SCREEN first — arch::vga::print may have
            // advanced SCREEN since our last early_print call. Without this,
            // the two cursor systems diverge and one overwrites the other.
            VGA_TX = crate::arch::vga::SCREEN.x;
            VGA_TY = crate::arch::vga::SCREEN.y;
            let vga = 0xB8000 as *mut u16;
            let mut vga_char_count: usize = 0;
            for byte in s.bytes() {
                if vga_char_count >= MAX_CHARS { break; }
                vga_char_count += 1;
                if byte == b'\n' {
                    VGA_TX = 0;
                    VGA_TY += 1;
                    if VGA_TY >= 25 { vga_text_scroll(); VGA_TY = 24; }
                } else if byte == b'\x08' {
                    if VGA_TX > 0 { VGA_TX -= 1; }
                } else {
                    let v = (0x07u16) << 8 | byte as u16;
                    core::ptr::write_volatile(vga.add(VGA_TY * 80 + VGA_TX), v);
                    VGA_TX += 1;
                    if VGA_TX >= 80 {
                        VGA_TX = 0;
                        VGA_TY += 1;
                        if VGA_TY >= 25 { vga_text_scroll(); VGA_TY = 24; }
                    }
                }
            }
            // Sync hardware cursor and arch::vga SCREEN cursor to VGA_TX/VGA_TY
            vga_update_hardware_cursor();
            crate::arch::vga::SCREEN.x = VGA_TX;
            crate::arch::vga::SCREEN.y = VGA_TY;
        }
        // Write to VBE framebuffer at 0xFD000000 (640x480, 32bpp)
        // VBE_ACTIVE check: framebuffer may not be mapped under PVH boot
        if VBE_ACTIVE {
        let fb = 0xFD000000 as *mut u32;
        let pitch = 640;
        for byte in s.bytes() {
            if VGA_ROW >= 48 { vbe_scroll_fb(); VGA_ROW = 47; VGA_COL = 0; }
            if byte == b'\n' {
                VGA_ROW += 1;
                VGA_COL = 0;
                if VGA_ROW >= 48 { vbe_scroll_fb(); VGA_ROW = 47; }
            } else {
                let idx = (byte as usize) * 8;
                if idx + 8 <= FONT_8X8.len() {
                    for row in 0..8 {
                        let bits = FONT_8X8[idx + row];
                        for col in 0..8 {
                            let fg = if bits & (0x80 >> col) != 0 { 0x00CCCCCC } else { 0x00101020 };
                            let px = ((VGA_ROW * 10 + row as usize) * pitch + VGA_COL * 8 + col) as usize;
                            if px < 640 * 480 {
                                core::ptr::write_volatile(fb.add(px), fg);
                            }
                        }
                    }
                }
                VGA_COL += 1;
                if VGA_COL >= 80 {
                    VGA_COL = 0;
                    VGA_ROW += 1;
                    if VGA_ROW >= 48 { vbe_scroll_fb(); VGA_ROW = 47; }
                }
            }
        }
        } // end if VBE_ACTIVE

        // Restore interrupts to their state before early_print
        if rflags & 0x200 != 0 {
            core::arch::asm!("sti");
        }
    }
}

/// Scroll the VBE framebuffer up by one character row (10 scanlines = 25600 bytes).
/// Clears the newly exposed bottom line with the background color.
unsafe fn vbe_scroll_fb() {
    let fb = 0xFD000000 as *mut u32;
    let row_pixels = 640 * 10;      // pixels per character row
    let total_pixels = 640 * 480;   // total framebuffer
    // Shift all content up by one character row (old row 1 becomes row 0, etc.)
    core::ptr::copy(fb.add(row_pixels), fb, total_pixels - row_pixels);
    // Clear the newly exposed bottom character row with background color
    let bg = 0x00101020u32;
    for i in (total_pixels - row_pixels)..total_pixels {
        core::ptr::write_volatile(fb.add(i), bg);
    }
}

// ============================================================================
// Structured Logging System — ring buffer + log levels + macros
// ============================================================================

/// Log severity levels ordered from most severe (Error) to least (Debug).
/// Error(0) < Warn(1) < Info(2) < Debug(3).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Error = 0,
    Warn = 1,
    Info = 2,
    Debug = 3,
}

impl PartialOrd for LogLevel {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some((*self as u8).cmp(&(*other as u8)))
    }
}

impl LogLevel {
    /// Convert u8 to LogLevel (unknown values → Info).
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => LogLevel::Error,
            1 => LogLevel::Warn,
            2 => LogLevel::Info,
            3 => LogLevel::Debug,
            _ => LogLevel::Info,
        }
    }

    /// String label for this level.
    pub const fn as_str(&self) -> &'static str {
        match self {
            LogLevel::Error => "ERROR",
            LogLevel::Warn  => "WARN",
            LogLevel::Info  => "INFO",
            LogLevel::Debug => "DEBUG",
        }
    }
}

// ---- log level filter ----

/// Default log level: INFO
const DEFAULT_LOG_LEVEL: u8 = 2;

/// Runtime filter — messages above this level (numerically) are discarded.
static LOG_LEVEL: AtomicU8 = AtomicU8::new(DEFAULT_LOG_LEVEL);

/// Set the runtime log level.
pub fn set_log_level(level: LogLevel) {
    LOG_LEVEL.store(level as u8, Ordering::Relaxed);
}

// ---- ring buffer ----

const LOG_RING_SIZE: usize = 256;

#[repr(C)]
struct LogEntry {
    timestamp: u64,       //  8 bytes — offset  0
    level: u8,            //  1 byte  — offset  8
    _pad1: u8,            //  1 byte  — padding
    len: u16,             //  2 bytes — offset 10
    msg: [u8; 116],       // 116 bytes — offset 12
} // total = 128 bytes

static mut RING_TS:   [u64; LOG_RING_SIZE]       = [0; LOG_RING_SIZE];
static mut RING_LVL:  [u8; LOG_RING_SIZE]        = [0; LOG_RING_SIZE];
static mut RING_LEN:  [u16; LOG_RING_SIZE]       = [0; LOG_RING_SIZE];
static mut RING_MSG:  [[u8; 116]; LOG_RING_SIZE] = [[0; 116]; LOG_RING_SIZE];

/// Monotonic counter — slot = counter % LOG_RING_SIZE.
static WRITE_CNT: AtomicU64 = AtomicU64::new(0);

// ---- timestamp source ----

/// x86 RDTSC (cycle counter).
fn rdtsc() -> u64 {
    unsafe {
        let lo: u32;
        let hi: u32;
        core::arch::asm!("rdtsc", out("eax") lo, out("edx") hi, options(nomem, nostack));
        ((hi as u64) << 32) | (lo as u64)
    }
}

// ---- inner log function ----

/// Format and store a log entry. ERROR/WARN also go to serial immediately.
/// Lock-free via atomic counter — safe from interrupt context.
pub fn log_inner(level: LogLevel, args: core::fmt::Arguments<'_>) {
    let current_level = LOG_LEVEL.load(Ordering::Relaxed);
    if (level as u8) > current_level {
        return;
    }

    let mut buf = [0u8; 96];
    let mut pos: usize = 0;
    {
        struct FmtBuf<'a> {
            buf: &'a mut [u8],
            pos: &'a mut usize,
        }
        impl core::fmt::Write for FmtBuf<'_> {
            fn write_str(&mut self, s: &str) -> core::fmt::Result {
                let bytes = s.as_bytes();
                let rem = self.buf.len().saturating_sub(*self.pos);
                let n = rem.min(bytes.len());
                self.buf[*self.pos..*self.pos + n].copy_from_slice(&bytes[..n]);
                *self.pos += n;
                Ok(())
            }
        }
        let _ = core::fmt::write(
            &mut FmtBuf { buf: &mut buf, pos: &mut pos },
            args,
        );
    }

    let len = pos.min(116);
    let ts = rdtsc();
    let seq = WRITE_CNT.fetch_add(1, Ordering::Relaxed);
    let idx = (seq as usize) % LOG_RING_SIZE;

    unsafe {
        RING_TS[idx] = ts;
        RING_LVL[idx] = level as u8;
        RING_LEN[idx] = len as u16;
        RING_MSG[idx][..len].copy_from_slice(&buf[..len]);
        for b in RING_MSG[idx][len..].iter_mut() { *b = 0; }
    }

    if (level as u8) <= 1 {
        early_print("[");
        early_print(level.as_str());
        early_print("] ");
        if let Ok(s) = core::str::from_utf8(&buf[..len]) {
            early_print(s);
        }
        early_print("\n");
    }
}

// ====================================================================
// Log macros
// ====================================================================

/// Log at ERROR level — always to serial + ring buffer.
#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => {
        $crate::kernel::io::log_inner(
            $crate::kernel::io::LogLevel::Error,
            core::format_args!($($arg)*),
        );
    };
}

/// Log at WARN level — always to serial + ring buffer.
#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => {
        $crate::kernel::io::log_inner(
            $crate::kernel::io::LogLevel::Warn,
            core::format_args!($($arg)*),
        );
    };
}

/// Log at INFO level — ring buffer only (serial only if filter lowered).
#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => {
        $crate::kernel::io::log_inner(
            $crate::kernel::io::LogLevel::Info,
            core::format_args!($($arg)*),
        );
    };
}

/// Log at DEBUG level — ring buffer only.
#[macro_export]
macro_rules! log_debug {
    ($($arg:tt)*) => {
        $crate::kernel::io::log_inner(
            $crate::kernel::io::LogLevel::Debug,
            core::format_args!($($arg)*),
        );
    };
}

// ---- crash-dump ----

/// Dump all ring entries (oldest first) to serial for post-mortem analysis.
pub fn dump_logs() {
    let count = WRITE_CNT.load(Ordering::Relaxed);
    let n = if count > LOG_RING_SIZE as u64 {
        LOG_RING_SIZE
    } else {
        count as usize
    };
    let start = if count > LOG_RING_SIZE as u64 {
        (count - LOG_RING_SIZE as u64) as usize
    } else {
        0
    };

    early_print("\n====== LOG DUMP ======\n");
    for i in 0..n {
        let idx = (start + i) % LOG_RING_SIZE;
        unsafe {
            let lvl = LogLevel::from_u8(RING_LVL[idx]);
            let msg_len = RING_LEN[idx] as usize;
            let ts = RING_TS[idx];
            let msg = if msg_len > 0 {
                core::str::from_utf8(&RING_MSG[idx][..msg_len]).unwrap_or("<?>")
            } else {
                ""
            };
            early_print("[");
            early_print(lvl.as_str());
            early_print("] 0x");
            early_print_hex(ts as usize);
            early_print(" ");
            early_print(msg);
            early_print("\n");
        }
    }
    early_print("====== END LOG DUMP ======\n");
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
