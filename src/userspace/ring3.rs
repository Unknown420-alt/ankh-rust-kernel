//! Ring-3 (user mode) launcher
//!
//! Spawns a kernel task that enters ring 3, writes "OK!" to VGA, then loops.
//! The timer IRQ preempts the ring 3 task so the kernel shell stays responsive.

use crate::kernel::io::early_print;

/// Hand-assembled user shell: VGA writes "OK!" + hlt loop
const SHELL_BLOB: [u8; 27] = [
    0x48, 0xC7, 0xC0, 0x00, 0x80, 0x0B, 0x00,
    0x66, 0xC7, 0x00, 0x4F, 0x0F,
    0x66, 0xC7, 0x40, 0x02, 0x4B, 0x0F,
    0x66, 0xC7, 0x40, 0x04, 0x21, 0x0F,
    0xF4, 0xEB, 0xFD,
];

/// Ring 3 task entry point — called by scheduler
pub fn ring3_task_entry() {
    unsafe {
        let cr3 = crate::arch::cpu::cr3() as usize;

        // Set USER bit on PD entries 0-3 (0-8MB)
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

        // Copy blob and enter ring 3
        core::ptr::copy_nonoverlapping(SHELL_BLOB.as_ptr(), 0x390000 as *mut u8, SHELL_BLOB.len());
        early_print("[RING3] Entering ring 3...\n");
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
