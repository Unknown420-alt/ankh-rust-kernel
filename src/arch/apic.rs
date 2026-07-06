//! APIC (Advanced Programmable Interrupt Controller) for Multi-Core Support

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

    pub fn init() {
        unsafe {
            // Disable APIC — let 8259 PIC handle all IRQs
            write(LAPIC_SVR, 0x000);

            // Mask all LVT entries
            write(LAPIC_LVT_ERROR, 0x10000 | (1 << 16));
            write(LAPIC_LVT_PERF, 0x10000 | (1 << 16));
            write(LAPIC_LVT_THERMAL, 0x10000 | (1 << 16));
            write(LAPIC_LVT_LINT0, 0x10000 | (1 << 16));
            write(LAPIC_LVT_LINT1, 0x10000 | (1 << 16));
            write(LAPIC_LVT_TIMER, 0x10000 | (1 << 16));
        }
    }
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
        // Configure IOAPIC redirect: IRQ0 → vector 0x20 (same as APIC timer)
        // and mask all other entries
        unsafe {
            // IRQ0 redirect: vector=0x20, not masked
            write(IOAPIC_REDIR_BASE, 0x20);        // low: vector=0x20
            write(IOAPIC_REDIR_BASE + 1, 0);       // high: dest=0

            // Mask all other IRQs (1-23)
            for i in 1..24u32 {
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
