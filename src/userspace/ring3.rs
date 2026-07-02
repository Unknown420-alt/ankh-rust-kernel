//! Ring-3 (user mode) launcher
//!
//! Spawns a kernel task that enters ring 3 and runs an interactive shell.
//! The timer IRQ preempts the ring 3 task so the kernel shell stays responsive.
//! User shell source: src/arch/boot/user_shell.S

use crate::kernel::io::early_print;

/// Assembled user shell binary from user_shell.S (built by build.rs)
static SHELL_BLOB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/user_shell.bin"));

/// Ring 3 task entry point — called by scheduler
pub fn ring3_task_entry() {
    unsafe {
        let cr3 = crate::arch::cpu::cr3() as usize;

        // Set USER bit on PD entries 0-3 (0-8MB) so ring 3 can access kernel memory
        let pml4 = cr3 as *mut u64;
        let pdpt_e = core::ptr::read(pml4.add(0));
        let pdpt = (pdpt_e & 0x000FFFFFFFFFF000) as *mut u64;
        let pd_e = core::ptr::read(pdpt.add(0));
        let pd = (pd_e & 0x000FFFFFFFFFF000) as *mut u64;
        for i in 0..4u64 {
            let e = core::ptr::read(pd.add(i as usize));
            if e & 1 != 0 {
                core::ptr::write(pd.add(i as usize), e | 0x4);
            }
        }

        let blob_len = SHELL_BLOB.len();
        // Copy shell code to safe address (0x390000 = gap between kernel .bss and heap)
        core::ptr::copy_nonoverlapping(SHELL_BLOB.as_ptr(), 0x390000 as *mut u8, blob_len);
        early_print("[RING3] Shell blob at 0x390000\n");

        crate::arch::context::enter_user_mode(0x390000, 0x3C0000, cr3);
    }
}

/// Shell match arm handler — spawns ring 3 as a scheduler task
pub fn ring3_shell_entry() {
    unsafe {
        let entry = ring3_task_entry as usize;
        crate::kernel::scheduler::SCHEDULER.spawn_kernel(entry);
        early_print("[RING3] Task spawned\n");
    }
}
