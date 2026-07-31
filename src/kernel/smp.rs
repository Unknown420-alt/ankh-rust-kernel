//! SMP bring-up — discover APs via MADT, wake them via INIT/SIPI IPI.
//!
//! ## AP wake-up sequence
//!
//! 1. BSP copies the trampoline (smp_entry.S) to physical 0x1000.
//! 2. BSP patches trampoline fields (PML4, stack, per-CPU ptr, entry point).
//! 3. For each AP listed in the MADT:
//!    a. Send INIT IPI
//!    b. Wait 10ms
//!    c. Send STARTUP IPI (vector = 0x01 → page 0x1000)
//!    d. Wait 200µs
//!    e. Send second STARTUP IPI
//!    f. Wait up to 100ms for AP to set AP_READY_FLAGS[id]
//! 4. Each AP trampoline transitions real→protected→long mode and calls
//!    `smp_ap_main()` in Rust, which sets its per-CPU data and signals ready.
//!
//! ## References
//! - Intel SDM Vol 3, Ch 8 "Multiple-Processor Management"
//! - MP Initialization Protocol (MPS 1.4 / ACPI MADT)

use crate::kernel::percpu::{self, PerCpu, AP_READY_FLAGS, MAX_CPUS};
use crate::arch::apic::lapic;
use crate::kernel::scheduler::TaskContext;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Number of APs successfully brought up
pub static mut AP_COUNT: usize = 0;

/// Set to true after all APs are initialized
pub static SMP_READY: AtomicBool = AtomicBool::new(false);

/// Used to pass the CPU index to the AP during bringup
pub static AP_INIT_CPU_ID: AtomicU32 = AtomicU32::new(0);

/// Cached PML4 physical address (read from CR3 during init)
pub static mut PML4_PHYS: usize = 0;

/// Per-CPU idle TaskContext — each AP saves its register state here when
/// context_switch'ing away to a stolen task.  When the stolen task yields or
/// completes, a context_switch *to* this slot restores the AP's idle registers
/// and execution resumes in `try_steal_task()` right after the switch call.
pub static mut AP_IDLE_CONTEXTS: [TaskContext; MAX_CPUS] = [IDLE_CTX_INIT; MAX_CPUS];

/// Const initializer for the idle-context slots above (all zeros, safe because
/// the AP never resumes from this context — it is only a save destination).
const IDLE_CTX_INIT: TaskContext = TaskContext {
    rax: 0, rbx: 0, rcx: 0, rdx: 0, rsi: 0, rdi: 0, rbp: 0,
    r8:  0, r9:  0, r10: 0, r11: 0, r12: 0, r13: 0, r14: 0, r15: 0,
    rip: 0, rsp: 0, rflags: 0,
    fpu_state: [0u8; 512],
};

// ── Trampoline symbols (from smp_entry.S) ──────────────────────────────────
extern "C" {
    static _ap_trampoline_start: u8;
    static _ap_trampoline_end: u8;
    static trampoline_pml4: u64;
    static trampoline_percpu: u64;
    static trampoline_stack: u64;
    static trampoline_entry: u64;
}

/// Initialize SMP: discover APs from ACPI, wake them up.
/// Called after heap, ACPI, and APIC are initialized.
pub fn init() {
    use crate::kernel::io::{early_print, early_print_hex};

    early_print("[SMP] Init...\n");

    // Read BSP's CR3 (PML4 physical address) to pass to APs
    unsafe {
        PML4_PHYS = crate::arch::cpu::cr3() as usize;
    }
    early_print("[SMP] BSP CR3 (PML4 phys) = 0x");
    early_print_hex(unsafe { PML4_PHYS });
    early_print("\n");

    // Get number of CPUs from ACPI (MADT)
    let cpu_count = unsafe { crate::kernel::acpi::CPU_COUNT };
    early_print("[SMP] MADT reports ");
    early_print_hex(cpu_count);
    early_print(" CPU(s)\n");

    if cpu_count <= 1 {
        early_print("[SMP] Single-core — skipping AP bringup\n");
        unsafe { percpu::CPU_COUNT = 1; }
        SMP_READY.store(true, Ordering::Release);
        return;
    }

    // Copy trampoline to physical 0x1000
    let tramp_start = unsafe { &_ap_trampoline_start as *const u8 };
    let tramp_end = unsafe { &_ap_trampoline_end as *const u8 };
    let tramp_size = tramp_end as usize - tramp_start as usize;

    if tramp_size > 4096 {
        early_print("[SMP] ERROR: Trampoline too large (");
        early_print_hex(tramp_size);
        early_print(" bytes, max 4096)\n");
        unsafe { percpu::CPU_COUNT = 1; }
        SMP_READY.store(true, Ordering::Release);
        return;
    }

    early_print("[SMP] Trampoline: ");
    early_print_hex(tramp_size);
    early_print(" bytes\n");

    // The trampoline is linked at its runtime address (0x1000 + offset).
    // Since the kernel is identity-mapped, `tramp_start` already points
    // to phys 0x1000 + offset in the ELF. But actually the linker places
    // it at kernel load address + offset. We need to copy it to 0x1000.
    //
    // We use identity mapping (phys 0x1000 = virt 0x1000) for the copy.
    unsafe {
        let dst = 0x1000usize as *mut u8;
        for i in 0..tramp_size {
            *dst.add(i) = *tramp_start.add(i);
        }
    }
    early_print("[SMP] Trampoline copied to 0x1000\n");

    // Patch trampoline fields (64-bit values at known offsets)
    unsafe {
        // PML4 address
        let pml4_ptr = (0x1000 + (&trampoline_pml4 as *const _ as usize
            - &_ap_trampoline_start as *const _ as usize)) as *mut u64;
        *pml4_ptr = PML4_PHYS as u64;

        // Entry point (smp_ap_main)
        let entry_ptr = (0x1000 + (&trampoline_entry as *const _ as usize
            - &_ap_trampoline_start as *const _ as usize)) as *mut u64;
        *entry_ptr = smp_ap_main as *const () as u64;
    }

    early_print("[SMP] Patched trampoline fields\n");

    // Wake each AP
    let mut ap_count = 0usize;

    let max_cpus = MAX_CPUS as usize;
    for cpu_idx in 1..cpu_count.min(max_cpus) {
        let apic_id = unsafe { crate::kernel::acpi::CPUS[cpu_idx as usize].apic_id };

        if !unsafe { crate::kernel::acpi::CPUS[cpu_idx as usize].enabled } {
            continue;
        }

        early_print("[SMP] Waking AP ");
        early_print_hex(cpu_idx as usize);
        early_print(" (LAPIC ID 0x");
        early_print_hex(apic_id as usize);
        early_print(")...\n");

        // Allocate per-CPU data + stack for this AP
        let percpu_ptr = unsafe { allocate_ap_percpu(cpu_idx as u32, apic_id) };
        if percpu_ptr.is_null() {
            early_print("[SMP] FAIL: percpu alloc for AP ");
            early_print_hex(cpu_idx as usize);
            early_print("\n");
            continue;
        }

        let stack_ptr = unsafe { allocate_ap_stack(cpu_idx as u32) };
        if stack_ptr == 0 {
            early_print("[SMP] FAIL: stack alloc for AP ");
            early_print_hex(cpu_idx as usize);
            early_print("\n");
            continue;
        }

        // Patch per-CPU pointer and stack into trampoline
        unsafe {
            let percpu_field = (0x1000 + (&trampoline_percpu as *const _ as usize
                - &_ap_trampoline_start as *const _ as usize)) as *mut u64;
            *percpu_field = percpu_ptr as u64;

            let stack_field = (0x1000 + (&trampoline_stack as *const _ as usize
                - &_ap_trampoline_start as *const _ as usize)) as *mut u64;
            *stack_field = stack_ptr as u64;
        }

        // Reset AP ready flag
        AP_READY_FLAGS[cpu_idx as usize].store(false, Ordering::Release);

        // Send INIT IPI
        lapic::send_init_ipi(apic_id as u8);

        // Wait 10ms after INIT
        busy_wait_ms(10);

        // Send STARTUP IPI (vector 0x01 => page 0x1000)
        lapic::send_startup_ipi(apic_id as u8, 0x01);

        // Wait 200µs
        busy_wait_us(200);

        // Send second STARTUP IPI (per Intel SDM recommendation)
        lapic::send_startup_ipi(apic_id as u8, 0x01);

        // Wait for AP to signal ready (up to 500ms)
        let timeout_ms = 500u64;
        let start = crate::kernel::time::get_uptime_ms();
        let mut ap_ready = false;
        loop {
            if AP_READY_FLAGS[cpu_idx as usize].load(Ordering::Acquire) {
                ap_ready = true;
                break;
            }
            if crate::kernel::time::get_uptime_ms() - start > timeout_ms {
                break;
            }
            // Small delay
            for _ in 0..1000 {
                unsafe { core::arch::asm!("pause"); }
            }
        }

        if ap_ready {
            early_print("[SMP] AP ");
            early_print_hex(cpu_idx as usize);
            early_print(" ready!\n");
            unsafe {
                crate::kernel::acpi::CPUS[cpu_idx as usize].started = true;
            }
            ap_count += 1;
        } else {
            early_print("[SMP] AP ");
            early_print_hex(cpu_idx as usize);
            early_print(" TIMEOUT - not responding\n");
        }
    }

    unsafe {
        percpu::CPU_COUNT = 1 + ap_count;
        AP_COUNT = ap_count;
    }

    early_print("[SMP] ");
    early_print_hex(unsafe { percpu::CPU_COUNT });
    early_print(" CPU(s) online (");
    early_print_hex(ap_count);
    early_print(" AP(s))\n");

    SMP_READY.store(true, Ordering::Release);
    early_print("[SMP] SMP ready!\n");
}

/// Allocate a PerCpu struct and stack for an AP, register it.
unsafe fn allocate_ap_percpu(cpu_id: u32, lapic_id: u32) -> *mut PerCpu {
    use crate::kernel::heap::kmalloc;

    let size = core::mem::size_of::<PerCpu>();
    let ptr = kmalloc(size) as *mut PerCpu;
    if ptr.is_null() {
        return core::ptr::null_mut();
    }

    // Initialize
    (*ptr).init(cpu_id, lapic_id);
    (*ptr).idle_task = cpu_id as usize + 1; // placeholder; filled by scheduler_init_aps
    (*ptr).is_idle = true;

    // Register in global array
    crate::kernel::percpu::register_cpu(cpu_id, ptr);

    ptr
}

/// Allocate a 4KB stack for the AP.
unsafe fn allocate_ap_stack(_cpu_id: u32) -> usize {
    use crate::kernel::heap::kmalloc;

    let stack_size = 4096usize;
    let ptr = kmalloc(stack_size);
    if ptr.is_null() {
        return 0;
    }
    ptr as usize + stack_size // top of stack (grows down)
}

/// AP entry point — called by the trampoline in 64-bit long mode.
///
/// This function does NOT return. The AP sets up its per-CPU data,
/// signals readiness to the BSP, then enters its idle loop.
#[no_mangle]
pub extern "C" fn smp_ap_main() -> ! {
    // Read our PerCpu from GS:0 (set by trampoline)
    let cpu = unsafe { &mut *crate::kernel::percpu::my_cpu() };

    crate::kernel::io::early_print("[SMP] AP ");
    crate::kernel::io::early_print_hex(cpu.id as usize);
    crate::kernel::io::early_print(" online!\n");

    // Set Kernel GS Base for syscall SWAPGS
    unsafe {
        crate::kernel::percpu::set_kernel_gs_base(cpu as *mut PerCpu as u64);
    }

    // Initialize AP's local APIC
    crate::arch::apic::lapic::init();

    // Enable FPU/SSE on this AP
    unsafe { crate::arch::cpu::enable_fpu_sse(); }

    // Mark this AP as ready (BSP is polling this flag)
    AP_READY_FLAGS[cpu.id as usize].store(true, Ordering::Release);

    // Wait for SMP_READY before entering scheduler idle loop
    while !SMP_READY.load(Ordering::Acquire) {
        unsafe { core::arch::asm!("pause"); }
    }

    // Enter AP work-pulling loop: poll NEW_TASK_FLAG, steal if set, HLT otherwise.
    loop {
        if crate::kernel::scheduler::NEW_TASK_FLAG.load(Ordering::Acquire) {
            try_steal_task(cpu.id);
        } else {
            unsafe { core::arch::asm!("hlt"); }
        }
    }
}

/// Busy-wait for N milliseconds.
fn busy_wait_ms(ms: u64) {
    let start = crate::kernel::time::get_uptime_ms();
    while crate::kernel::time::get_uptime_ms() - start < ms {
        unsafe { core::arch::asm!("pause"); }
    }
}

/// Busy-wait for N microseconds (approximate via TSC or pause loop).
fn busy_wait_us(us: u64) {
    // Approximate: each pause is ~1-5 cycles at ~2GHz, so 1000 iterations ≈ 1µs
    // Conservative: 100 iterations per µs
    let count = (us * 100) as usize;
    for _ in 0..count {
        unsafe { core::arch::asm!("pause"); }
    }
}

/// Get the number of online CPUs.
pub fn cpu_count() -> usize {
    unsafe { percpu::CPU_COUNT }
}

/// Halt the current CPU (used for idle / spin-down).
pub fn halt_this_core() {
    unsafe { core::arch::asm!("hlt"); }
}

/// Spin-wait hint — yields the CPU pipeline to improve throughput and reduce
/// power on hyper-threaded CPUs during tight polling loops.
#[inline(always)]
pub fn pause() {
    unsafe { core::arch::asm!("pause", options(nostack, preserves_flags)); }
}

/// Attempt to steal one ready task from the global scheduler and context_switch
/// to it on this AP.
///
/// 1. Acquires `SCHEDULER_LOCK` and calls `take_next_ready_task()`.
/// 2. If a task is obtained, saves the AP's current (idle) register state into
///    `AP_IDLE_CONTEXTS[cpu_id]` and restores the stolen task's context,
///    page tables, and kernel-stack top.
/// 3. After the task eventually yields or completes (and something
///    context_switches back to the AP idle slot), execution resumes here and
///    the per-CPU state is reset to idle.
fn try_steal_task(cpu_id: u32) {
    use crate::kernel::scheduler::{
        SCHEDULER, SCHEDULER_LOCK, take_next_ready_task,
        NEW_TASK_FLAG, CURRENT_KSTACK, CURRENT_IS_KERNEL,
    };

    let task_id = {
        let _guard = SCHEDULER_LOCK.lock();
        take_next_ready_task()
    };

    let task_id = match task_id {
        Some(id) => id,
        None => {
            NEW_TASK_FLAG.store(false, Ordering::Relaxed);
            return;
        }
    };

    let (ctx_ptr, cr3_val, kstack, is_kernel) = unsafe {
        let task = SCHEDULER.get_task(task_id)
            .expect("take_next_ready_task returned bogus index");
        (
            &task.context as *const TaskContext,
            task.cr3,
            task.kernel_stack,
            task.is_kernel,
        )
    };

    unsafe {
        let cpu = crate::kernel::percpu::my_cpu();
        cpu.current_task = task_id;
        cpu.is_idle = false;
        CURRENT_KSTACK = kstack;
        CURRENT_IS_KERNEL = is_kernel;
        crate::arch::tss::update_rsp0(kstack as u64);
    }

    NEW_TASK_FLAG.store(false, Ordering::Relaxed);

    unsafe {
        let idle_ctx = &mut AP_IDLE_CONTEXTS[cpu_id as usize] as *mut TaskContext;
        crate::arch::context::context_switch(idle_ctx, ctx_ptr, cr3_val);
    }

    unsafe {
        let cpu = crate::kernel::percpu::my_cpu();
        cpu.current_task = cpu.idle_task;
        cpu.is_idle = true;
    }
}

/// Return true if the system has more than one CPU online.
pub fn is_smp() -> bool {
    cpu_count() > 1
}
