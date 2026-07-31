//! x86_64 architecture-specific code

pub mod io;
pub mod paging;
pub mod gdt;
pub mod idt;
pub mod cpu;

use self::io::port::{inb, outb};

/// VGA text mode buffer address
const VGA_BUFFER: *mut u8 = 0x0B8000 as *mut u8;
const VGA_WIDTH: usize = 80;
const VGA_HEIGHT: usize = 25;

/// Current cursor position
static mut CURSOR_POS: (usize, usize) = (0, 0);

/// Write a character to VGA text buffer
#[inline]
unsafe fn vga_write_char(c: char, color: u8) {
    let (x, y) = CURSOR_POS;
    let offset = (y * VGA_WIDTH + x) * 2;
    
    if c == '\n' {
        CURSOR_POS = (0, y + 1);
        if CURSOR_POS.1 >= VGA_HEIGHT {
            vga_scroll();
        }
        return;
    }
    
    if x >= VGA_WIDTH {
        CURSOR_POS = (0, y + 1);
        if CURSOR_POS.1 >= VGA_HEIGHT {
            vga_scroll();
        }
    }
    
    // Re-read cursor position after possible newline/scroll
    let (x, y) = CURSOR_POS;
    let offset = (y * VGA_WIDTH + x) * 2;
    VGA_BUFFER.add(offset).write_volatile(c as u8);
    VGA_BUFFER.add(offset + 1).write_volatile(color);
    CURSOR_POS.0 += 1;
}

/// Scroll the VGA screen up
#[inline]
unsafe fn vga_scroll() {
    for y in 0..(VGA_HEIGHT - 1) {
        for x in 0..VGA_WIDTH {
            let src = ((y + 1) * VGA_WIDTH + x) * 2;
            let dst = (y * VGA_WIDTH + x) * 2;
            VGA_BUFFER.add(dst).write_volatile(VGA_BUFFER.add(src).read_volatile());
            VGA_BUFFER.add(dst + 1).write_volatile(VGA_BUFFER.add(src + 1).read_volatile());
        }
    }
    // Clear last line
    for x in 0..VGA_WIDTH {
        let offset = ((VGA_HEIGHT - 1) * VGA_WIDTH + x) * 2;
        VGA_BUFFER.add(offset).write_volatile(b' ');
        VGA_BUFFER.add(offset + 1).write_volatile(0x07);
    }
    CURSOR_POS.1 = VGA_HEIGHT - 1;
}

/// VGA colors
pub mod vga {
    pub const BLACK: u8 = 0;
    pub const BLUE: u8 = 1;
    pub const GREEN: u8 = 2;
    pub const CYAN: u8 = 3;
    pub const RED: u8 = 4;
    pub const MAGENTA: u8 = 5;
    pub const BROWN: u8 = 6;
    pub const LIGHT_GRAY: u8 = 7;
    pub const DARK_GRAY: u8 = 8;
    pub const LIGHT_BLUE: u8 = 9;
    pub const LIGHT_GREEN: u8 = 10;
    pub const LIGHT_CYAN: u8 = 11;
    pub const LIGHT_RED: u8 = 12;
    pub const LIGHT_MAGENTA: u8 = 13;
    pub const YELLOW: u8 = 14;
    pub const WHITE: u8 = 15;
    
    pub fn color(fg: u8, bg: u8) -> u8 {
        (bg << 4) | fg
    }
}

/// Write string to VGA
pub fn vga_print(s: &str) {
    unsafe {
        const MAX_CHARS: usize = 80 * 25;
        let mut count: usize = 0;
        for c in s.chars() {
            if count >= MAX_CHARS { break; }
            count += 1;
            vga_write_char(c, vga::color(vga::LIGHT_GREEN, vga::BLACK));
        }
    }
}

/// Write string to VGA with color
pub fn vga_print_color(s: &str, color: u8) {
    unsafe {
        const MAX_CHARS: usize = 80 * 25;
        let mut count: usize = 0;
        for c in s.chars() {
            if count >= MAX_CHARS { break; }
            count += 1;
            vga_write_char(c, color);
        }
    }
}

/// Clear VGA screen
pub fn vga_clear() {
    unsafe {
        for y in 0..VGA_HEIGHT {
            for x in 0..VGA_WIDTH {
                let offset = (y * VGA_WIDTH + x) * 2;
                VGA_BUFFER.add(offset).write_volatile(b' ');
                VGA_BUFFER.add(offset + 1).write_volatile(0x07);
            }
        }
        CURSOR_POS = (0, 0);
    }
}

/// Serial port I/O for debugging
pub mod serial {
    use super::io::port::{inb, outb};
    
    const COM1: u16 = 0x3F8;
    
    /// Initialize serial port
    pub fn init() {
        unsafe {
            // Disable interrupts
            outb(COM1 + 1, 0x00);
            
            // Set DLAB
            outb(COM1 + 3, 0x80);
            
            // Set divisor to 1 (115200 baud)
            outb(COM1 + 0, 0x01);
            outb(COM1 + 1, 0x00);
            
            // 8 bits, no parity, one stop bit
            outb(COM1 + 3, 0x03);
            
            // Enable FIFO
            outb(COM1 + 2, 0xC7);
            
            // Enable IRQs (not really used)
            outb(COM1 + 4, 0x0B);
        }
    }
    
    /// Write character to serial
    pub fn write_char(c: u8) {
        unsafe {
            // Wait for transmit buffer to be empty
            while (inb(COM1 + 5) & 0x20) == 0 {}
            outb(COM1, c);
        }
    }
    
    /// Write string to serial
    pub fn write(s: &str) {
        for c in s.bytes() {
            write_char(c);
        }
    }
    
    /// Write string with newline
    pub fn writeln(s: &str) {
        write(s);
        write(b"\r\n");
    }
}

/// Simple u32-to-string conversion (no alloc dependency)
fn u32_to_str(n: u32) -> &'static str {
    static mut BUF: [u8; 12] = [0u8; 12];
    if n == 0 {
        return "0";
    }
    let mut tmp = [0u8; 10];
    let mut len = 0;
    let mut v = n;
    while v > 0 && len < 10 {
        tmp[len] = b'0' + (v % 10) as u8;
        len += 1;
        v /= 10;
    }
    unsafe {
        for i in 0..len {
            BUF[i] = tmp[len - 1 - i];
        }
        BUF[len] = 0;
        core::str::from_utf8_unchecked(&BUF[..len])
    }
}

/// Panic handler - called on kernel panic
#[no_mangle]
pub extern "C" fn panic(message: &str, file: &str, line: u32, column: u32) -> ! {
    unsafe {
        // Disable interrupts
        asm!("cli");
        
        // Clear screen
        vga_clear();
        
        // Print panic message
        vga_print_color("KERNEL PANIC!\n", vga::color(vga::RED, vga::BLACK));
        vga_print_color("Message: ", vga::color(vga::YELLOW, vga::BLACK));
        vga_print(message);
        vga_print("\n");
        
        vga_print_color("Location: ", vga::color(vga::YELLOW, vga::BLACK));
        vga_print(file);
        vga_print(":");
        vga_print(u32_to_str(line));
        vga_print(":");
        vga_print(u32_to_str(column));
        vga_print("\n");
        
        // Print to serial
        serial::writeln("KERNEL PANIC!");
        serial::writeln("Message: ");
        serial::writeln(message);
        serial::writeln("Location: ");
        serial::write(file);
        serial::write(":");
        serial::write(u32_to_str(line));
        serial::write(":");
        serial::writeln(u32_to_str(column));
        
	        // Attempt system reset via keyboard controller (8042)
	        // 0xFE = pulse the CPU RESET pin. On real hardware and QEMU this
	        // triggers a hard reset. If that fails, fall through to triple-fault.
	        asm!("mov al, 0xFE", "out 0x64, al");
	        // Fallback: trip #DF by loading a bogus IDT, which causes a triple
	        // fault and chipset reset. This works on most x86 hardware.
	        asm!("lidt [0]", "sti", "hlt", options(att_syntax));
    }
}

/// Halt the system
#[no_mangle]
pub extern "C" fn halt() -> ! {
    unsafe {
        loop {
            asm!("hlt");
        }
    }
}

/// Get current cursor position (for debugging)
pub fn get_cursor() -> (usize, usize) {
    unsafe { CURSOR_POS }
}

/// Set cursor position
pub fn set_cursor(x: usize, y: usize) {
    unsafe { CURSOR_POS = (x, y) };
}
