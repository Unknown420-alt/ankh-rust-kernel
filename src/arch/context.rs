//! Context switching for ANKH Kernel
//! Handles transitions between kernel and user mode

use crate::kernel::scheduler::TaskContext;

/// User context saved during syscall/interrupt
#[repr(C)]
pub struct UserContext {
    pub r15: usize,
    pub r14: usize,
    pub r13: usize,
    pub r12: usize,
    pub r11: usize,
    pub r10: usize,
    pub r9: usize,
    pub r8: usize,
    pub rdi: usize,
    pub rsi: usize,
    pub rdx: usize,
    pub rcx: usize, // User RIP (syscall saves it here)
    pub rbx: usize,
    pub rax: usize, // Syscall number
    pub rbp: usize,
    pub rip: usize,    // Return RIP
    pub rsp: usize,    // Return RSP
    pub rflags: usize, // Return RFLAGS
}

impl UserContext {}

/// Global user context for current process
pub static mut CURRENT_USER_CONTEXT: UserContext = UserContext {
    r15: 0,
    r14: 0,
    r13: 0,
    r12: 0,
    r11: 0x200,
    r10: 0,
    r9: 0,
    r8: 0,
    rdi: 0,
    rsi: 0,
    rdx: 0,
    rcx: 0,
    rbx: 0,
    rax: 0,
    rbp: 0,
    rip: 0,
    rsp: 0,
    rflags: 0x200,
};

/// Syscall entry point - called via syscall instruction
#[cfg_attr(target_arch = "x86_64", inline(never))]
pub unsafe extern "C" fn syscall_entry() {
    core::arch::asm!(
        // At this point:
        // RAX = syscall number
        // RDI = arg1, RSI = arg2, RDX = arg3, R10 = arg4, R8 = arg5, R9 = R6
        // RCX = user RIP (destroyed by syscall)
        // R11 = user RFLAGS (destroyed by syscall)
        // CS = kernel code segment (from STAR MSR)
        // RIP = syscall_entry
        // RSP = kernel stack

        // Save all registers to kernel stack
        "push r15",
        "push r14",
        "push r13",
        "push r12",
        "push r11",
        "push r10",
        "push r9",
        "push r8",
        "push rdi",
        "push rsi",
        "push rdx",
        "push rcx",        // User RIP (original)
        "push rbx",
        "push rax",        // Syscall number
        "push rbp",

        // Set kernel data segments
        "mov ax, 0x10",
        "mov ds, ax",
        "mov es, ax",

        // Save user RIP/RFLAGS for sysret
        "mov [rsp + 96], rcx",
        "mov [rsp + 104], r11",

        // Call syscall handler
        "call {syscall_handler}",

        // Return value is in RAX
        // Restore user RIP/RFLAGS for sysret
        "mov rcx, [rsp + 96]",
        "mov r11, [rsp + 104]",

        // Restore registers
        "pop rbp",
        "add rsp, 8",
        "pop rbx",
        "pop rcx",
        "pop rdx",
        "pop rsi",
        "pop rdi",
        "pop r8",
        "pop r9",
        "pop r10",
        "pop r11",
        "pop r12",
        "pop r13",
        "pop r14",
        "pop r15",

        // sysret returns to user mode
        "sysretq",

        syscall_handler = sym crate::kernel::syscall::syscall_handler,
        options(noreturn)
    );
}

/// Initialize syscall handling - set up LSTAR MSR
pub fn init_syscall() {
    use crate::kernel::io::early_print;

    unsafe {
        let lstar: u64 = syscall_entry as *const () as u64;
        let lstar_lo = lstar as u32;
        let lstar_hi = (lstar >> 32) as u32;

        core::arch::asm!(
            "mov ecx, 0xC0000082",
            "mov edx, edx",
            "mov eax, eax",
            "wrmsr",
            in("edx") lstar_hi,
            in("eax") lstar_lo
        );

        // STAR MSR: kernel cs = 0x08, user cs = 0x1B
        core::arch::asm!(
            "mov ecx, 0xC0000081",
            "mov edx, edx",
            "mov eax, eax",
            "wrmsr",
            in("edx") 0x08u32,
            in("eax") 0x1B_0000u32
        );

        // FMASK: clear IF on syscall
        core::arch::asm!(
            "mov ecx, 0xC0000084",
            "mov eax, eax",
            "xor edx, edx",
            "wrmsr",
            in("eax") 0x20200u32
        );
    }

    early_print("[OK] syscall instruction initialized\n");
}

/// Context switch function
#[no_mangle]
pub unsafe extern "C" fn context_switch(
    old_context: *mut TaskContext,
    new_context: *const TaskContext,
) {
    core::arch::asm!(
        "push rbp",
        "push rax",
        "push rbx",
        "push rcx",
        "push rdx",
        "push rdi",
        "push rsi",
        "push r8",
        "push r9",
        "push r10",
        "push r11",
        "push r12",
        "push r13",
        "push r14",
        "push r15",
        "mov rax, rdi",
        "add rax, 0xF8",
        "mov [rax], rsp",
        "mov rax, rsi",
        "add rax, 0xF8",
        "mov rsp, [rax]",
        "pop r15",
        "pop r14",
        "pop r13",
        "pop r12",
        "pop r11",
        "pop r10",
        "pop r9",
        "pop r8",
        "pop rsi",
        "pop rdi",
        "pop rdx",
        "pop rcx",
        "pop rbx",
        "pop rax",
        "pop rbp",
        "ret"
    );
}

/// Load user segment registers (0x20 = user data segment)
pub fn set_user_segments() {
    unsafe {
        core::arch::asm!(
            "mov ax, 0x20",
            "mov ds, ax",
            "mov es, ax",
            "mov fs, ax",
            "mov gs, ax",
            "mov ss, ax"
        );
    }
}

/// Enter user mode - used by execve
/// # Safety
/// Only call once per user task
#[inline(never)]
pub unsafe fn enter_user_mode(entry: usize, stack_top: usize, cr3: usize) -> ! {
    // Set up user stack
    let user_stack = stack_top - 8;

    core::arch::asm!(
        // Switch to user page tables
        "mov cr3, {cr3}",

        // Set up stack for iret to user mode
        "mov rsp, {stack}",
        // Push user stack selector and address
        "push 0x23",         // User data segment
        "push {stack}",       // User stack pointer
        // Push RFLAGS (with IF set)
        "push 0x202",        // RFLAGS with IF=1
        // Push user code segment and entry
        "push 0x1B",        // User code segment
        "push {entry}",      // User entry point

        // Load user data segments
        "mov ax, 0x23",
        "mov ds, ax",
        "mov es, ax",
        "mov fs, ax",
        "mov gs, ax",
        "mov ss, ax",

        // Return to user mode
        "iretq",

        stack = in(reg) user_stack,
        entry = in(reg) entry,
        cr3 = in(reg) cr3,
        options(noreturn)
    );
}
