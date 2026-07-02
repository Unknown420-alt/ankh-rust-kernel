//! Ring-3 (user mode) launcher
//!
//! Loads the user-mode shell binary into user pages and enters ring 3.

use crate::kernel::io::early_print;

/// User shell binary blob compiled from user_shell.S
const USER_SHELL_BLOB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/user_shell.bin"));

pub fn user_shell_blob() -> (usize, usize) {
    (USER_SHELL_BLOB.as_ptr() as usize, USER_SHELL_BLOB.len())
}

/// Launch the user shell in ring 3.
pub unsafe fn launch_ring3_shell() -> ! {
    let cr3 = crate::arch::cpu::cr3() as usize;

    // Set USER bit on all kernel PD entries (0-8MB)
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

    // Use hand-assembled test blob (no assembly needed)
    let blob = super::ring3_test::ring3_test_blob();
    let code_dst = 0x390000 as *mut u8;
    core::ptr::copy_nonoverlapping(blob.as_ptr(), code_dst, blob.len());

    crate::arch::context::enter_user_mode(0x390000, 0x3C0000, cr3);
}

/// Wrapper called from shell match arm
pub fn ring3_shell_entry() {
    unsafe { launch_ring3_shell(); }
}
