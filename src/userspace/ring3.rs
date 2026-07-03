//! Ring-3 (user mode) launcher
//!
//! Fork test: writes 'F' to VGA, calls SYS_FORK, child writes 'C', parent writes 'P'.

use crate::kernel::io::early_print;

/// Fork test blob — assembled from fork_test.S, verified with objdump.
const FORK_BLOB: [u8; 58] = [
    0x48, 0xC7, 0xC0, 0x00, 0x80, 0x0B, 0x00, // mov rax, 0xB8000
    0x66, 0xC7, 0x00, 0x46, 0x0F,              // mov word [rax], 0x0F46 ('F')
    0x48, 0xC7, 0xC0, 0x39, 0x00, 0x00, 0x00, // mov rax, 57
    0x0F, 0x05,                                 // syscall
    0x48, 0x85, 0xC0,                           // test rax, rax
    0x75, 0x10,                                 // jnz .parent (+16)
    0x48, 0xC7, 0xC0, 0x00, 0x80, 0x0B, 0x00, // mov rax, 0xB8000
    0x66, 0xC7, 0x40, 0x02, 0x43, 0x0F,        // mov word [rax+2], 0x0F43 ('C')
    0x90,                                       // nop
    0xEB, 0xFD,                                 // jmp -3
    0x48, 0xC7, 0xC0, 0x00, 0x80, 0x0B, 0x00, // mov rax, 0xB8000
    0x66, 0xC7, 0x40, 0x04, 0x50, 0x0F,        // mov word [rax+4], 0x0F50 ('P')
    0x90,                                       // nop
    0xEB, 0xFD,                                 // jmp -3
];

/// Static kernel stack for ring 3 task — avoids heap allocation
static mut RING3_KSTACK: [u8; 0x4000] = [0u8; 0x4000];

/// Ring 3 task entry — copies fork blob and enters user mode
pub fn ring3_task_entry() {
    unsafe {
        let cr3 = crate::arch::cpu::cr3() as usize;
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
        core::ptr::copy_nonoverlapping(
            FORK_BLOB.as_ptr(), 0x390000 as *mut u8, FORK_BLOB.len(),
        );
        early_print("[RING3] Fork test at 0x390000\n");
        crate::arch::context::enter_user_mode(0x390000, 0x3C0000, cr3);
    }
}

/// Spawn ring 3 task using a static kernel stack (no heap allocation)
pub fn ring3_shell_entry() {
    unsafe {
        let kstack_top = RING3_KSTACK.as_ptr() as usize + 0x4000;
        let task_id = {
            let mut found = 0usize;
            for i in 0..256usize {
                if crate::kernel::scheduler::SCHEDULER.get_task(i).is_none() {
                    found = i;
                    break;
                }
            }
            found
        };
        let ctx = crate::kernel::scheduler::TaskContext::new(
            ring3_task_entry as *const () as usize,
            kstack_top,
        );
        let task = crate::kernel::scheduler::Task {
            id: task_id,
            state: crate::kernel::scheduler::TaskState::Ready,
            context: ctx,
            kernel_stack: kstack_top,
            user_stack: 0,
            priority: 1,
            is_kernel: true,
            pid: 0,
            cr3: 0,
        };
        crate::kernel::scheduler::SCHEDULER.spawn_with_id(task_id, task);
        early_print("[RING3] Task spawned (static stack)\n");
    }
}
