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
    early_print("[RING3] start\n");
    let cr3 = crate::arch::cpu::cr3() as usize;

    early_print("[RING3] walk pml4\n");
    let pml4 = cr3 as *mut u64;
    let pdpt_e = core::ptr::read(pml4.add(0));
    early_print("[RING3] pdpt_e=");
    crate::kernel::io::early_print_hex(pdpt_e as usize);
    early_print("\n");

    let pdpt = (pdpt_e & 0x000FFFFFFFFFF000) as *mut u64;
    let pd_e = core::ptr::read(pdpt.add(0));
    early_print("[RING3] pd_e=");
    crate::kernel::io::early_print_hex(pd_e as usize);
    early_print("\n");

    let pd = (pd_e & 0x000FFFFFFFFFF000) as *mut u64;
    early_print("[RING3] pd=");
    crate::kernel::io::early_print_hex(pd as usize);
    early_print("\n");

    for i in 0..4u64 {
        let e = core::ptr::read(pd.add(i as usize));
        early_print("[RING3] PD[");
        crate::kernel::io::early_print_hex(i as usize);
        early_print("]=");
        crate::kernel::io::early_print_hex(e as usize);
        if e & 1 != 0 {
            core::ptr::write(pd.add(i as usize), e | 0x4);
            early_print(" -> USER set\n");
        } else {
            early_print(" not present\n");
        }
    }

    early_print("[RING3] copy code\n");
    let (blob_ptr, blob_size) = user_shell_blob();
    core::ptr::copy_nonoverlapping(blob_ptr as *const u8, 0x390000 as *mut u8, blob_size);
    early_print("[RING3] ");
    crate::kernel::io::early_print_hex(blob_size);
    early_print("B copied\n");

    early_print("[RING3] iretq\n");
    crate::arch::context::enter_user_mode(0x390000, 0x3C0000, cr3);
}

/// Wrapper called from shell match arm
pub fn ring3_shell_entry() {
    unsafe {
        launch_ring3_shell();
    }
}
