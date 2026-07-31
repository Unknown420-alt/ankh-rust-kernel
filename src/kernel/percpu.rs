//! Per-CPU data for SMP.
//!
//! Each CPU has a `PerCpu` struct reachable via the GS segment base.
//! `my_cpu()` reads the pointer from GS:0 to obtain the current CPU's
//! data without needing to know the CPU index.
//!
//! Layout (must match assembly in smp_entry.S and kernel/smp.rs):
//!
//! ```text
//! struct PerCpu {
//!     id: u32,              // 0x00  logical CPU index (0 = BSP)
//!     lapic_id: u32,        // 0x04  local APIC ID
//!     self_ptr: *mut PerCpu, // 0x08  pointer back to this struct (GS:0)
//!     is_idle: bool,        // 0x10  true when running idle loop
//!     pad: [u8; 7],         // 0x11  alignment padding
//!     current_task: usize,  // 0x18  task index (-1 = none)
//!     idle_task: usize,     // 0x20  idle task index
//!     // Circular run queue (fixed-size, lock-free under cli)
//!     rq_head: u32,          // 0x28  dequeue position
//!     rq_tail: u32,          // 0x2C  enqueue position
//!     rq: [usize; 64],      // 0x30  run queue of task indices
//! }
//! Total size: 8 + 64 * 8 = 520 bytes (0x208)
//! ```

use core::sync::atomic::{AtomicBool, Ordering};

/// Maximum number of CPU cores supported
pub const MAX_CPUS: usize = 8;

/// Number of entries per-CPU run queue
pub const RQ_SIZE: usize = 64;

/// Per-CPU data block — one per logical processor.
/// Accessed by GS segment: `my_cpu()` returns `&mut PerCpu` for the
/// currently executing CPU.
#[repr(C)]
pub struct PerCpu {
    /// Logical CPU index (0 = BSP)
    pub id: u32,
    /// Local APIC ID
    pub lapic_id: u32,
    /// Pointer back to this struct (GS:0 reads this to find the rest)
    pub self_ptr: *mut PerCpu,
    /// True when CPU is running the idle loop
    pub is_idle: bool,
    /// Padding to align fields
    _pad: [u8; 7],
    /// Index of the currently running task (usize::MAX = none/idle)
    pub current_task: usize,
    /// Index of the idle task for this CPU
    pub idle_task: usize,
    /// Run queue: circular buffer of task indices
    pub rq_head: u32,
    pub rq_tail: u32,
    pub rq: [usize; RQ_SIZE],
}

/// Global array of per-CPU data areas. Indexed by logical CPU ID.
pub static mut PER_CPU: [PerCpu; MAX_CPUS] = {
    const INIT: PerCpu = PerCpu::new();
    [INIT; MAX_CPUS]
};

/// Boot CPU index (always 0)
pub const BSP_CPU_ID: usize = 0;

/// Number of CPUs discovered (1 after boot, up to MAX_CPUS after SMP init)
pub static mut CPU_COUNT: usize = 1;

/// Flag set by APs when they reach smp_ap_main() to signal readiness
pub static AP_READY_FLAGS: [AtomicBool; MAX_CPUS] = {
    const F: AtomicBool = AtomicBool::new(false);
    [F; MAX_CPUS]
};

impl PerCpu {
    /// Create a zeroed PerCpu (safe const initializer).
    pub const fn new() -> Self {
        PerCpu {
            id: 0,
            lapic_id: 0,
            self_ptr: core::ptr::null_mut(),
            is_idle: false,
            _pad: [0u8; 7],
            current_task: usize::MAX,
            idle_task: usize::MAX,
            rq_head: 0,
            rq_tail: 0,
            rq: [0; RQ_SIZE],
        }
    }

    /// Initialize this per-CPU slot for the given CPU index and LAPIC ID.
    /// Sets self_ptr so the GS-based accessor works.
    pub fn init(&mut self, cpu_id: u32, lapic_id: u32) {
        self.id = cpu_id;
        self.lapic_id = lapic_id;
        self.self_ptr = self as *mut PerCpu;
        self.current_task = usize::MAX;
        self.is_idle = true;
        self.rq_head = 0;
        self.rq_tail = 0;
    }

    /// Enqueue a task index into this CPU's run queue.
    /// Returns false if the queue is full.
    pub fn enqueue(&mut self, task_idx: usize) -> bool {
        let tail = self.rq_tail as usize;
        let next = (tail + 1) % RQ_SIZE;
        if next == self.rq_head as usize {
            return false; // full
        }
        self.rq[tail] = task_idx;
        core::sync::atomic::compiler_fence(Ordering::Release);
        self.rq_tail = next as u32;
        true
    }

    /// Dequeue a task index from this CPU's run queue.
    /// Returns None if the queue is empty.
    pub fn dequeue(&mut self) -> Option<usize> {
        let head = self.rq_head as usize;
        if head == self.rq_tail as usize {
            return None; // empty
        }
        let task_idx = self.rq[head];
        self.rq_head = ((head + 1) % RQ_SIZE) as u32;
        Some(task_idx)
    }

    /// Check if the run queue is empty.
    pub fn rq_empty(&self) -> bool {
        self.rq_head == self.rq_tail
    }

    /// Check if the run queue is full.
    pub fn rq_full(&self) -> bool {
        ((self.rq_tail.wrapping_add(1)) % RQ_SIZE as u32) == self.rq_head
    }

    /// Steal up to `max` tasks from this CPU's queue.
    /// Returns the number of tasks stolen (written into `out`).
    pub fn steal_some(&mut self, out: &mut [usize]) -> usize {
        let mut stolen = 0;
        while let Some(t) = self.dequeue() {
            if stolen < out.len() {
                out[stolen] = t;
                stolen += 1;
            } else {
                // Put it back (unlikely)
                let _ = self.enqueue(t);
                break;
            }
        }
        stolen
    }
}

/// Get a mutable reference to the current CPU's PerCpu block.
/// Reads the pointer stored at GS:0 (set during AP bring-up or BSP init).
///
/// # Safety
/// GS base must have been initialized to point to a valid PerCpu struct.
#[inline(always)]
pub unsafe fn my_cpu() -> &'static mut PerCpu {
    let ptr: *mut PerCpu;
    core::arch::asm!("mov {}, gs:0", out(reg) ptr, options(nostack));
    &mut *ptr
}

/// Get the logical CPU ID of the current core.
#[inline(always)]
pub unsafe fn my_cpu_id() -> u32 {
    (*my_cpu()).id
}

/// Initialize the BSP's per-CPU data (called early in boot).
pub fn init_bsp() {
    unsafe {
        let bsp_lapic = crate::arch::apic::lapic::get_id();
        let percpu = &mut PER_CPU[0];
        percpu.init(0, bsp_lapic as u32);
        CPU_COUNT = 1;

        // Set GS base to per-CPU area for BSP
        set_gs_base(percpu as *mut PerCpu as u64);

        crate::kernel::io::early_print("[PERCPU] BSP initialized (LAPIC ID=");
        crate::kernel::io::early_print_hex(bsp_lapic as usize);
        crate::kernel::io::early_print(")\n");
    }
}

/// Set the GS segment base to the given address.
#[inline]
pub unsafe fn set_gs_base(base: u64) {
    let lo = base as u32;
    let hi = (base >> 32) as u32;
    core::arch::asm!(
        "wrmsr",
        in("ecx") 0xC0000101u32, // IA32_GS_BASE
        in("eax") lo,
        in("edx") hi,
        options(nostack)
    );
}

/// Set Kernel GS base MSR (IA32_KERNEL_GS_BASE = 0xC0000102) for the current CPU.
/// Used for SWAPGS in syscall entry/exit.
#[inline]
pub unsafe fn set_kernel_gs_base(base: u64) {
    let lo = base as u32;
    let hi = (base >> 32) as u32;
    core::arch::asm!(
        "wrmsr",
        in("ecx") 0xC0000102u32,
        in("eax") lo,
        in("edx") hi,
        options(nostack)
    );
}

/// Get the PerCpu pointer for a given logical CPU id.
pub fn cpu_by_id(id: u32) -> Option<&'static mut PerCpu> {
    if (id as usize) < MAX_CPUS {
        let percpu = unsafe { &mut PER_CPU[id as usize] };
        if !percpu.self_ptr.is_null() {
            return Some(percpu);
        }
    }
    None
}

/// Register a CPU's PerCpu data at the given slot.
pub fn register_cpu(id: u32, percpu: *mut PerCpu) {
    if (id as usize) < MAX_CPUS {
        unsafe {
            PER_CPU[id as usize].id = id;
            PER_CPU[id as usize].lapic_id = (*percpu).lapic_id;
            PER_CPU[id as usize].self_ptr = percpu;
            PER_CPU[id as usize].is_idle = true;
            PER_CPU[id as usize].current_task = usize::MAX;
        }
    }
}
