//! Task State Segment (TSS) for user mode transitions and IST

use core::mem::size_of;

/// Stack size for Interrupt Stack Table (IST)
const IST_STACK_SIZE: usize = 8192;

/// Kernel stack for ring 0 transitions (used as RSP0 in TSS)
/// 16KB should be sufficient for interrupt/syscall handling
const KERNEL_STACK_SIZE: usize = 16384;
static mut KERNEL_STACK: [u8; KERNEL_STACK_SIZE] = [0; KERNEL_STACK_SIZE];

/// Dedicated stack for double fault handler (IST index 1)
static mut DOUBLE_FAULT_STACK: [u8; IST_STACK_SIZE] = [0; IST_STACK_SIZE];

#[derive(Clone, Copy)]
#[repr(C, packed)]
pub struct TssEntry {
    pub reserved: u32,
    pub rsp0: u64,
    pub rsp1: u64,
    pub rsp2: u64,
    pub reserved2: u64,
    pub ist1: u64,
    pub ist2: u64,
    pub ist3: u64,
    pub ist4: u64,
    pub ist5: u64,
    pub ist6: u64,
    pub ist7: u64,
    pub reserved3: u64,
    pub reserved4: u16,
    pub iopb_offset: u16,
}

impl TssEntry {
    pub const fn new() -> Self {
        TssEntry {
            reserved: 0,
            rsp0: 0,
            rsp1: 0,
            rsp2: 0,
            reserved2: 0,
            ist1: 0,
            ist2: 0,
            ist3: 0,
            ist4: 0,
            ist5: 0,
            ist6: 0,
            ist7: 0,
            reserved3: 0,
            reserved4: 0,
            iopb_offset: size_of::<TssEntry>() as u16,
        }
    }

    pub fn set_rsp0(&mut self, rsp: u64) {
        self.rsp0 = rsp;
    }

    /// Set IST stack for a given index (1-based: IST1 = index 1, IST2 = index 2, etc.)
    pub fn set_ist(&mut self, index: usize, stack_top: u64) {
        match index {
            1 => self.ist1 = stack_top,
            2 => self.ist2 = stack_top,
            3 => self.ist3 = stack_top,
            4 => self.ist4 = stack_top,
            5 => self.ist5 = stack_top,
            6 => self.ist6 = stack_top,
            7 => self.ist7 = stack_top,
            _ => {}
        }
    }
}

pub static mut TSS: TssEntry = TssEntry::new();

/// Update TSS RSP0 to point to the given task's kernel stack.
/// Must be called before switching to ring 3 so interrupts land on the correct stack.
pub unsafe fn update_rsp0(kernel_stack_top: u64) {
    TSS.set_rsp0(kernel_stack_top);
}

pub fn init() {
    use crate::kernel::io::early_print;

    early_print("[TSS] Loading GDT...\n");
    // First, load the full GDT (includes TSS descriptor entries)
    crate::arch::gdt::init();
    early_print("[TSS] GDT loaded\n");

    unsafe {
        // Set kernel stack pointer for ring 0 (used when transitioning from ring 3)
        let rsp0 = (&KERNEL_STACK as *const u8 as u64) + KERNEL_STACK_SIZE as u64 - 16;
        TSS.set_rsp0(rsp0);

        // Set up IST stack for double fault (IST index 1)
        let df_stack_top = (&DOUBLE_FAULT_STACK as *const u8 as u64) + IST_STACK_SIZE as u64 - 16;
        TSS.set_ist(1, df_stack_top);

        // Install TSS descriptor in GDT and load via LTR
        let tss_base = &TSS as *const _ as u64;
        let tss_limit = core::mem::size_of::<TssEntry>() as u32 - 1;
        early_print("[TSS] Installing TSS...\n");
        crate::arch::gdt::tss_install(tss_base, tss_limit);
    }

    early_print("[OK] TSS initialized with IST\n");
}
