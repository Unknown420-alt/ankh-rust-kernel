//! APIC (Advanced Programmable Interrupt Controller) for Multi-Core Support

use core::sync::atomic::{AtomicU32, Ordering};

pub const LAPIC_BASE: usize = 0xFEE00000;

pub mod lapic {
    use super::*;

    pub const LAPIC_ID: usize = 0x0020;
    pub const LAPIC_VERSION: usize = 0x0030;
    pub const LAPIC_SVR: usize = 0x00F0;
    pub const LAPIC_LDR: usize = 0x00D0;
    pub const LAPIC_DFR: usize = 0x00E0;
    pub const LAPIC_EOI: usize = 0x00B0;
    pub const LAPIC_LVT_TIMER: usize = 0x0320;
    pub const LAPIC_TIMER_INIT: usize = 0x0380;
    pub const LAPIC_TIMER_DIV: usize = 0x03E0;
    pub const LAPIC_LVT_ERROR: usize = 0x0370;
    pub const LAPIC_LVT_PERF: usize = 0x0340;
    pub const LAPIC_LVT_THERMAL: usize = 0x0330;
    pub const LAPIC_LVT_LINT0: usize = 0x0350;
    pub const LAPIC_LVT_LINT1: usize = 0x0360;

    // Interrupt Command Register (IPI)
    pub const LAPIC_ICR_LOW: usize = 0x0300;
    pub const LAPIC_ICR_HIGH: usize = 0x0310;

    // ICR delivery modes
    const ICR_DELIVERY_FIXED: u32 = 0;
    const ICR_DELIVERY_INIT: u32 = 5 << 8;
    const ICR_DELIVERY_STARTUP: u32 = 6 << 8;

    // ICR destination shorthand
    const ICR_DEST_SELF: u32 = 1 << 18;
    const ICR_DEST_ALL: u32 = 2 << 18;
    const ICR_DEST_ALL_BUT_SELF: u32 = 3 << 18;

    // ICR status
    const ICR_DELIVERY_PENDING: u32 = 1 << 12;

    #[inline]
    pub unsafe fn read(reg: usize) -> u32 {
        core::ptr::read_volatile((LAPIC_BASE + reg) as *const u32)
    }

    #[inline]
    pub unsafe fn write(reg: usize, val: u32) {
        core::ptr::write_volatile((LAPIC_BASE + reg) as *mut u32, val);
    }

    pub fn get_id() -> u8 {
        unsafe { ((read(LAPIC_ID) >> 24) & 0xFF) as u8 }
    }

    pub fn get_version() -> u8 {
        unsafe { (read(LAPIC_VERSION) & 0xFF) as u8 }
    }

    pub fn enable() {
        unsafe {
            write(LAPIC_SVR, 0x100);
        }
    }

    pub fn eoi() {
        unsafe {
            write(LAPIC_EOI, 0);
        }
    }

    /// Send an INIT IPI to the given APIC ID
    pub fn send_init_ipi(apic_id: u8) {
        unsafe {
            // Write destination APIC ID to ICRH
            write(LAPIC_ICR_HIGH, (apic_id as u32) << 24);
            // Write INIT IPI to ICRL
            write(LAPIC_ICR_LOW, ICR_DELIVERY_INIT | 0); // no shorthand, use ICRH destination // use destination from ICRH
            // Wait for delivery to complete
            while (read(LAPIC_ICR_LOW) & ICR_DELIVERY_PENDING) != 0 {
                core::arch::asm!("pause");
            }
        }
    }

    /// Send a STARTUP IPI (SIPI) to the given APIC ID, vector = trampoline page >> 12
    pub fn send_startup_ipi(apic_id: u8, vector: u8) {
        unsafe {
            write(LAPIC_ICR_HIGH, (apic_id as u32) << 24);
            write(LAPIC_ICR_LOW, ICR_DELIVERY_STARTUP | vector as u32);
            while (read(LAPIC_ICR_LOW) & ICR_DELIVERY_PENDING) != 0 {
                core::arch::asm!("pause");
            }
        }
    }

    /// Send an INIT-deassert IPI to the given APIC ID
    pub fn send_init_deassert(apic_id: u8) {
        unsafe {
            write(LAPIC_ICR_HIGH, (apic_id as u32) << 24);
            write(LAPIC_ICR_LOW, ICR_DELIVERY_INIT | (1 << 14)); // level de-assert
            while (read(LAPIC_ICR_LOW) & ICR_DELIVERY_PENDING) != 0 {
                core::arch::asm!("pause");
            }
        }
    }

    /// Send a fixed-delivery IPI to a specific APIC ID.
    /// Used for TLB shootdown, AP wake, and other software-generated interrupts.
    pub fn send_fixed_ipi(apic_id: u8, vector: u8) {
        unsafe {
            write(LAPIC_ICR_HIGH, (apic_id as u32) << 24);
            write(LAPIC_ICR_LOW, ICR_DELIVERY_FIXED | vector as u32);
            while (read(LAPIC_ICR_LOW) & ICR_DELIVERY_PENDING) != 0 {
                core::arch::asm!("pause");
            }
        }
    }

    /// Send a fixed-delivery IPI to all CPUs except self.
    /// Convenience wrapper for broadcast IPIs (e.g. TLB shootdown).
    pub fn send_fixed_ipi_all_but_self(vector: u8) {
        unsafe {
            // Destination shorthand = all-but-self; ICR_HIGH ignored for shorthand modes
            write(LAPIC_ICR_HIGH, 0);
            write(LAPIC_ICR_LOW, ICR_DELIVERY_FIXED | ICR_DEST_ALL_BUT_SELF | vector as u32);
            while (read(LAPIC_ICR_LOW) & ICR_DELIVERY_PENDING) != 0 {
                core::arch::asm!("pause");
            }
        }
    }

    pub fn init() {
        unsafe {
            // APIC is hardware-enabled (MSR bit 8 = 1) and QEMU ignores wrmsr to clear it.
            // We cannot disable the APIC, so we configure LINT0 as ExtINT to pass
            // PIC interrupts through the APIC to the CPU. This is the standard Linux
            // approach for PIC pass-through mode.
            //
            // LVT configuration:
            //   SVR     = 0x1FF  (APIC enabled, spurious vector 0xFF)
            //   LINT0   = 0x700  (ExtINT delivery mode, unmasked) → PIC IRQs pass through
            //   LINT1   = 0x400  (NMI delivery mode, unmasked)
            //   Timer   = 0x10000 (masked — PIT/HPET drives timer via PIC IRQ0)
            //   Error   = 0x10000 (masked)
            //   Perf    = 0x10000 (masked)
            //   Thermal = 0x10000 (masked)

            // Enable APIC + set spurious vector
            write(LAPIC_SVR, 0x1FF);

            // LINT0 = ExtINT (delivery mode 7), unmasked → PIC pass-through
            write(LAPIC_LVT_LINT0, 0x700);
            // LINT1 = NMI (delivery mode 4), unmasked
            write(LAPIC_LVT_LINT1, 0x400);

            // Mask all other LVT entries
            write(LAPIC_LVT_ERROR, 0x10000);
            write(LAPIC_LVT_PERF, 0x10000);
            write(LAPIC_LVT_THERMAL, 0x10000);
            write(LAPIC_LVT_TIMER, 0x10000);
        }
    }
}

// ── IPI completion tracking ─────────────────────────────────────────────────
// One counter per CPU. The sender increments by cpu_count-1 (minus self),
// each receiver decrements by 1 on IPI delivery. Sender spins until zero.
pub static IPI_PENDING: [AtomicU32; smp::MAX_CPUS] = {
    // Can't use const fn array init in older Rust; manual unroll
    [
        AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
        AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
        AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
        AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
    ]
};

// TLB shootdown: address range passed via a global since IPI handlers can't take args
pub static TLB_SHOOTDOWN_ADDR: AtomicU32 = AtomicU32::new(0);

/// Send IPI 0xE0 to all other CPUs and wait for all of them to ACK.
/// Each remote CPU decrements IPI_PENDING on receipt.
pub fn tlb_shootdown_all(start_page: u32, _end_page: u32) {
    let cpu_count = smp::get_cpu_count();
    if cpu_count <= 1 {
        return;
    }
    let pending = (cpu_count - 1) as u32;
    TLB_SHOOTDOWN_ADDR.store(start_page, Ordering::SeqCst);
    IPI_PENDING[0].store(pending, Ordering::SeqCst);
    lapic::send_fixed_ipi_all_but_self(0xE0);
    while IPI_PENDING[0].load(Ordering::SeqCst) != 0 {
        unsafe { core::arch::asm!("pause"); }
    }
}

pub fn ipi_ack_tlb() {
    IPI_PENDING[0].fetch_sub(1, Ordering::SeqCst);
}

pub mod ioapic {
    pub const IOAPIC_BASE: usize = 0xFEC00000;
    pub const IOAPIC_VERSION: usize = 0x01;
    pub const IOAPIC_REDIR_BASE: usize = 0x10;

    #[inline]
    pub unsafe fn read(reg: usize) -> u32 {
        core::ptr::write_volatile(IOAPIC_BASE as *mut u32, reg as u32);
        core::ptr::read_volatile((IOAPIC_BASE + 0x10) as *const u32)
    }

    #[inline]
    pub unsafe fn write(reg: usize, val: u32) {
        core::ptr::write_volatile(IOAPIC_BASE as *mut u32, reg as u32);
        core::ptr::write_volatile((IOAPIC_BASE + 0x10) as *mut u32, val);
    }

    pub fn get_version() -> u8 {
        unsafe { (read(IOAPIC_VERSION) >> 16) as u8 }
    }

    pub fn init() {
        // Configure IOAPIC redirects for ExtINT pass-through mode.
        // In ExtINT mode, all PIC-sourced interrupts enter the LAPIC via LINT0.
        // The IOAPIC redirects must be unmasked for QEMU's PIIX4 to route the
        // interrupt signal to the PIC — masking them in the IOAPIC blocks the
        // source at the chipset level.
        unsafe {
            // IRQ0 redirect: vector=0x20, unmasked → timer via PIC
            write(IOAPIC_REDIR_BASE, 0x20);
            write(IOAPIC_REDIR_BASE + 1, 0);

            // IRQ1 redirect: vector=0x21, unmasked → keyboard via PIC
            let reg1 = IOAPIC_REDIR_BASE as u32 + 2;
            write(reg1 as usize, 0x21);
            write((reg1 + 1) as usize, 0);

            // IRQ4 redirect: vector=0x24, unmasked → COM1 via PIC
            let reg4 = IOAPIC_REDIR_BASE as u32 + 8;
            write(reg4 as usize, 0x24);
            write((reg4 + 1) as usize, 0);

            // Mask all other IRQs (3, 5-23)
            for i in [3u32, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23] {
                let reg = IOAPIC_REDIR_BASE as u32 + 2 * i;
                let low = read(reg as usize);
                write(reg as usize, low | (1 << 16));
            }
        }
    }
}

pub mod smp {
    use super::*;

    pub const MAX_CPUS: usize = 16;

    #[derive(Debug, Clone, Copy)]
    pub struct Cpu {
        pub apic_id: u8,
        pub online: bool,
        pub stack: usize,
    }

    impl Cpu {
        pub const fn new(apic_id: u8) -> Self {
            Cpu {
                apic_id,
                online: false,
                stack: 0,
            }
        }
    }

    pub struct SmpInfo {
        pub cpu_count: usize,
        pub bsp_apic_id: u8,
        pub cpus: [Cpu; MAX_CPUS],
    }

    impl SmpInfo {
        pub const fn new() -> Self {
            SmpInfo {
                cpu_count: 1,
                bsp_apic_id: 0,
                cpus: [Cpu::new(0); MAX_CPUS],
            }
        }
    }

    pub static mut SMP_INFO: SmpInfo = SmpInfo::new();

    pub fn init() {
        let bsp_id = lapic::get_id();

        unsafe {
            SMP_INFO.bsp_apic_id = bsp_id;
            SMP_INFO.cpus[0] = Cpu::new(bsp_id);
            SMP_INFO.cpus[0].online = true;
            SMP_INFO.cpu_count = 1;
        }

        crate::kernel::io::early_print("[SMP] BSP LAPIC ID: ");
        crate::kernel::io::early_print(u8_to_str(bsp_id));
        crate::kernel::io::early_print("\n");
    }

    pub fn get_cpu_count() -> usize {
        unsafe { SMP_INFO.cpu_count }
    }

    pub fn is_bsp() -> bool {
        true
    }
}

fn u8_to_str(n: u8) -> &'static str {
    static mut BUF: [u8; 4] = [0u8; 4];
    if n == 0 {
        return "0";
    }
    unsafe {
        let mut len = 0;
        let mut v = n as usize;
        let mut digits = [0u8; 3];
        while v > 0 {
            digits[len] = b'0' + (v % 10) as u8;
            v /= 10;
            len += 1;
        }
        // Write digits in reverse order to BUF
        for i in 0..len {
            BUF[i] = digits[len - 1 - i];
        }
        BUF[len] = 0;
        core::str::from_utf8_unchecked(&BUF[..len])
    }
}

pub fn init() {
    use crate::kernel::io::early_print;

    early_print("[APIC] Initializing...\n");

    lapic::init();
    ioapic::init();
    smp::init();

    early_print("[OK] APIC/SMP initialized\n");
}
