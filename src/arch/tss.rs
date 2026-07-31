//! Task State Segment (TSS) for user mode transitions and IST

use core::mem::size_of;

/// Stack size for Interrupt Stack Table (IST)
const IST_STACK_SIZE: usize = 8192;

/// Smaller stack for exceptions that need less headroom
const SMALL_IST_STACK_SIZE: usize = 4096;

/// Kernel stack for ring 0 transitions (used as RSP0 in TSS)
/// 16KB should be sufficient for interrupt/syscall handling
const KERNEL_STACK_SIZE: usize = 16384;
// SAFETY: All TSS stack buffers are static mut because they are per-CPU data.
// All access must be serialized: the caller must hold SCHEDULER_LOCK or have
// interrupts disabled. On SMP each core has its own TSS, so these are
// initialized once during boot before secondary CPUs start.
static mut KERNEL_STACK: [u8; KERNEL_STACK_SIZE] = [0; KERNEL_STACK_SIZE];

/// Dedicated stack for double fault handler (IST index 1)
// SAFETY: See KERNEL_STACK safety — same serialization requirements apply.
static mut DOUBLE_FAULT_STACK: [u8; IST_STACK_SIZE] = [0; IST_STACK_SIZE];

/// Dedicated stacks for dangerous exceptions (IST indices 2-6)
// SAFETY: See KERNEL_STACK safety — same serialization requirements apply.
static mut NMI_STACK: [u8; IST_STACK_SIZE] = [0; IST_STACK_SIZE];
// SAFETY: See KERNEL_STACK safety — same serialization requirements apply.
static mut PF_STACK: [u8; IST_STACK_SIZE] = [0; IST_STACK_SIZE];
// SAFETY: See KERNEL_STACK safety — same serialization requirements apply.
static mut GP_STACK: [u8; IST_STACK_SIZE] = [0; IST_STACK_SIZE];
// SAFETY: See KERNEL_STACK safety — same serialization requirements apply.
static mut SS_STACK: [u8; SMALL_IST_STACK_SIZE] = [0; SMALL_IST_STACK_SIZE];
// SAFETY: See KERNEL_STACK safety — same serialization requirements apply.
static mut MC_STACK: [u8; SMALL_IST_STACK_SIZE] = [0; SMALL_IST_STACK_SIZE];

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

// SAFETY: The TSS is per-CPU data accessed from interrupt context (e.g. update_rsp0
// during context switches). All access to this static mut must be serialized:
// the caller MUST hold SCHEDULER_LOCK or have interrupts disabled. On SMP each
// core has its own TSS; this single TSS is only used by the BSP before SMP bringup.
#[no_mangle]
pub static mut TSS: TssEntry = TssEntry::new();

/// Update TSS RSP0 to point to the given task's kernel stack.
/// Must be called before switching to ring 3 so interrupts land on the correct stack.
///
/// # Safety
/// Caller MUST hold SCHEDULER_LOCK or have interrupts disabled.
/// On SMP, this must target the calling CPU's TSS.
pub unsafe fn update_rsp0(kernel_stack_top: u64) {
    // SAFETY: Caller guarantees serialized access per the contract above.
    unsafe { TSS.set_rsp0(kernel_stack_top); }
}

pub fn init() {
    use crate::kernel::io::early_print;

    early_print("[TSS] Loading GDT...\n");
    // First, load the full GDT (includes TSS descriptor entries)
    crate::arch::gdt::init();
    early_print("[TSS] GDT loaded\n");

    // SAFETY: This init runs on the BSP, single-threaded during boot, before any
    // secondary APs are started. No concurrent access to TSS or stack buffers exists.
    unsafe {
        // Set kernel stack pointer for ring 0 (used when transitioning from ring 3)
        let rsp0 = (&KERNEL_STACK as *const u8 as u64) + KERNEL_STACK_SIZE as u64 - 16;
        TSS.set_rsp0(rsp0);

        // Set up IST stack for double fault (IST index 1)
        let df_stack_top = (&DOUBLE_FAULT_STACK as *const u8 as u64) + IST_STACK_SIZE as u64 - 16;
        TSS.set_ist(1, df_stack_top);

        // Dedicated IST stacks for dangerous exceptions
        let nmi_stack_top = (&NMI_STACK as *const u8 as u64) + IST_STACK_SIZE as u64 - 16;
        TSS.set_ist(2, nmi_stack_top);

        let pf_stack_top = (&PF_STACK as *const u8 as u64) + IST_STACK_SIZE as u64 - 16;
        TSS.set_ist(3, pf_stack_top);

        let gp_stack_top = (&GP_STACK as *const u8 as u64) + IST_STACK_SIZE as u64 - 16;
        TSS.set_ist(4, gp_stack_top);

        let ss_stack_top = (&SS_STACK as *const u8 as u64) + SMALL_IST_STACK_SIZE as u64 - 16;
        TSS.set_ist(5, ss_stack_top);

        let mc_stack_top = (&MC_STACK as *const u8 as u64) + SMALL_IST_STACK_SIZE as u64 - 16;
        TSS.set_ist(6, mc_stack_top);

        // Install TSS descriptor in GDT and load via LTR
        let tss_base = &TSS as *const _ as u64;
        let tss_limit = core::mem::size_of::<TssEntry>() as u32 - 1;
        early_print("[TSS] Installing TSS...\n");
        crate::arch::gdt::tss_install(tss_base, tss_limit);
    }

    early_print("[OK] TSS initialized with IST\n");
}
