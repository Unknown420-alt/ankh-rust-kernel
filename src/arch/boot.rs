//! Boot module - Full boot initialization

use crate::kernel::io::early_print;

// ── x86 I/O port helpers (PIC, PIT) ───────────────────────────────────────
// PIC/PIT ports are I/O ports, NOT memory-mapped. Must use in/out instructions.

#[inline(always)]
unsafe fn outb(port: u16, val: u8) {
    core::arch::asm!("out dx, al", in("dx") port, in("al") val);
}

#[inline(always)]
unsafe fn inb(port: u16) -> u8 {
    let val: u8;
    core::arch::asm!("in al, dx", out("al") val, in("dx") port);
    val
}

pub mod pit {
    pub const PIT_CHANNEL0: u16 = 0x40;
    pub const PIT_CMD: u16 = 0x43;
    pub const MODE_RATE_GENERATOR: u8 = 0x36;

    pub unsafe fn init(frequency_hz: u32) {
        let freq = if frequency_hz == 0 { 1 } else { frequency_hz };
        let mut divisor = 1193182u32 / freq;
        if divisor > 65535 { divisor = 65535; }
        if divisor < 1 { divisor = 1; }
        super::outb(PIT_CMD, MODE_RATE_GENERATOR);
        super::outb(PIT_CHANNEL0, (divisor & 0xFF) as u8);
        super::outb(PIT_CHANNEL0, ((divisor >> 8) & 0xFF) as u8);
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

    pub unsafe fn remap(offset1: u8, offset2: u8) {
        super::outb(PIC1_CMD, ICW1_INIT | ICW1_ICW4);
        super::outb(PIC2_CMD, ICW1_INIT | ICW1_ICW4);
        super::outb(PIC1_DATA, offset1);
        super::outb(PIC2_DATA, offset2);
        super::outb(PIC1_DATA, 4);
        super::outb(PIC2_DATA, 2);
        super::outb(PIC1_DATA, ICW4_8086);
        super::outb(PIC2_DATA, ICW4_8086);
        // Mask everything — unmask selectively later
        super::outb(PIC1_DATA, 0xFF);
        super::outb(PIC2_DATA, 0xFF);
    }

    pub unsafe fn mask_all() {
        super::outb(PIC1_DATA, 0xFF);
        super::outb(PIC2_DATA, 0xFF);
    }

    pub unsafe fn enable_irq(irq: u8) {
        if irq < 8 {
            let mask = super::inb(PIC1_DATA) & !(1 << irq);
            super::outb(PIC1_DATA, mask);
        } else {
            // Unmask the cascade line (IRQ2) on PIC1 so slave PIC interrupts reach CPU
            let master = super::inb(PIC1_DATA) & !(1 << 2);
            super::outb(PIC1_DATA, master);
            // Unmask the IRQ on PIC2
            let mask = super::inb(PIC2_DATA) & !(1 << (irq - 8));
            super::outb(PIC2_DATA, mask);
        }
    }

    pub unsafe fn end_of_interrupt(irq: u8) {
        if irq >= 8 {
            super::outb(PIC2_CMD, 0x20);
        }
        super::outb(PIC1_CMD, 0x20);
    }
}

/// Initialize boot subsystems (IDT, PIC, PIT) — does NOT enable interrupts.
/// Call enable_interrupts() later after APIC is disabled.
pub fn init(boot_info: *const u8) {
    if !boot_info.is_null() {
        early_print("Boot: multiboot info present\n");
    } else {
        early_print("Boot: no multiboot info (PVH boot or null)\n");
    }
    early_print("Boot: IDT...\n");
    crate::arch::idt::init();

    early_print("Boot: PIC remap...\n");
    unsafe {
        pic::remap(0x20, 0x28);
    }

    early_print("Boot: PIT...\n");
    unsafe {
        pit::init(100);
    }

    early_print("[OK] Boot subsystems ready (IRQs still masked)\n");
}

#[inline]
pub fn enable_interrupts() {
    unsafe {
        core::arch::asm!("sti");
    }
}

/// Get the start address of the kernel code (0x100000 = 1MB, kernel load address).
pub fn text_start_addr() -> usize {
    0x100000 // Standard kernel load address
}

/// Estimate kernel code size (~2.5MB based on current binary)
pub fn text_size_estimate() -> usize {
    0x280000 // 2.5MB estimated kernel size
}
