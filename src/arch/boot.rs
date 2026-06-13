//! Boot module - Full boot initialization

use crate::kernel::io::early_print;

pub mod pit {
    pub const PIT_CHANNEL0: u16 = 0x40;
    pub const PIT_CMD: u16 = 0x43;
    pub const MODE_RATE_GENERATOR: u8 = 0x36;

    #[inline]
    pub unsafe fn init(frequency_hz: u32) {
        // Clamp frequency_hz to prevent division by zero and divisor overflow
        // Valid range: 1-1193182 (divisor must fit in 16-bit PIT counter 1-65535)
        let freq = if frequency_hz == 0 { 1 } else { frequency_hz };
        let mut divisor = 1193182u32 / freq;
        if divisor > 65535 {
            divisor = 65535;
        }
        if divisor < 1 {
            divisor = 1;
        }
        core::ptr::write_volatile(PIT_CMD as *mut u8, MODE_RATE_GENERATOR);
        core::ptr::write_volatile(PIT_CHANNEL0 as *mut u8, (divisor & 0xFF) as u8);
        core::ptr::write_volatile(PIT_CHANNEL0 as *mut u8, ((divisor >> 8) & 0xFF) as u8);
    }
}

pub mod pic {
    pub const PIC1_CMD: u16 = 0x20;
    pub const PIC1_DATA: u16 = 0x21;
    pub const PIC2_CMD: u16 = 0xA0;
    pub const PIC2_DATA: u16 = 0xA1;
    pub const ICW1_INIT: u8 = 0x10;
    pub const ICW1_ICW4: u8 = 0x01;
    pub const ICW4_8086: u8 = 0x01;

    #[inline]
    pub unsafe fn remap(offset1: u8, offset2: u8) {
        core::ptr::write_volatile(PIC1_CMD as *mut u8, ICW1_INIT | ICW1_ICW4);
        core::ptr::write_volatile(PIC2_CMD as *mut u8, ICW1_INIT | ICW1_ICW4);
        core::ptr::write_volatile(PIC1_DATA as *mut u8, offset1);
        core::ptr::write_volatile(PIC2_DATA as *mut u8, offset2);
        core::ptr::write_volatile(PIC1_DATA as *mut u8, 4);
        core::ptr::write_volatile(PIC2_DATA as *mut u8, 2);
        core::ptr::write_volatile(PIC1_DATA as *mut u8, ICW4_8086);
        core::ptr::write_volatile(PIC2_DATA as *mut u8, ICW4_8086);
        core::ptr::write_volatile(PIC1_DATA as *mut u8, 0x00);
        core::ptr::write_volatile(PIC2_DATA as *mut u8, 0x00);
    }

    #[inline]
    pub unsafe fn enable_irq(irq: u8) {
        if irq < 8 {
            let mask = core::ptr::read_volatile(PIC1_DATA as *const u8) & !(1 << irq);
            core::ptr::write_volatile(PIC1_DATA as *mut u8, mask);
        } else {
            let mask = core::ptr::read_volatile(PIC2_DATA as *const u8) & !(1 << (irq - 8));
            core::ptr::write_volatile(PIC2_DATA as *mut u8, mask);
        }
    }

    #[inline]
    pub unsafe fn end_of_interrupt(irq: u8) {
        if irq >= 8 {
            core::ptr::write_volatile(PIC2_CMD as *mut u8, 0x20);
        }
        core::ptr::write_volatile(PIC1_CMD as *mut u8, 0x20);
    }
}

/// Initialize boot subsystems
pub fn init(boot_info: *const u8) {
    if !boot_info.is_null() {
        early_print("Boot: multiboot info present\n");
    } else {
        early_print("Boot: no multiboot info (PVH boot or null)\n");
    }
    early_print("Boot: IDT...\n");
    crate::arch::idt::init();

    early_print("Boot: PIC...\n");
    unsafe {
        pic::remap(0x20, 0x28);
    }

    early_print("Boot: PIT...\n");
    unsafe {
        pit::init(100);
    }

    early_print("Boot: Enable IRQ0 (timer)...\n");
    unsafe {
        pic::enable_irq(0);
    }

    early_print("Boot: Enable IRQ1 (keyboard)...\n");
    unsafe {
        pic::enable_irq(1);
    }

    early_print("Boot: Enable interrupts...\n");
    enable_interrupts();

    early_print("[OK] Boot complete\n");
}

#[inline]
fn enable_interrupts() {
    unsafe {
        core::arch::asm!("sti");
    }
}
