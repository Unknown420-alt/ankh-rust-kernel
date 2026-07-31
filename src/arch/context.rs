//! Context switching for ANKH Kernel
//! Handles transitions between kernel and user mode

use crate::kernel::scheduler::TaskContext;

// ── SMAP/SMEP constants ──────────────────────────────────────────────
/// EFLAGS bit 18: AC (Alignment Check) — controls SMAP bypass in supervisor mode.
/// When CR4.SMAP=1: AC=1 allows supervisor access to user pages, AC=0 denies it.
pub const EFLAGS_AC: u64 = 1 << 18;

/// IA32_EFER MSR address (0xC0000080).
pub const IA32_EFER_MSR: u32 = 0xC0000080;
/// IA32_EFER bit 11: NXE (No-Execute Enable) on all x86_64.
/// On some AMD documentation this bit position is also referenced in SMEP context.
pub const IA32_EFER_SMEP: u64 = 1 << 11;
/// IA32_EFER bit 12: reserved on Intel; conceptual SMAP alias on some AMD docs.
pub const IA32_EFER_SMAP: u64 = 1 << 12;

/// Maximum copy size for copy_from_user/copy_to_user to prevent large copies.
const USER_COPY_MAX: usize = 0x10000; // 64 KiB

/// TaskContext.fpu_state must be at a 16-byte aligned offset for fxsave/fxrstor.
/// The struct is #[repr(C, align(16))] and fpu_state is at offset 144 (= 9×16),
/// which satisfies the alignment requirement.
const _: () = assert!(core::mem::offset_of!(TaskContext, fpu_state) % 16 == 0);

/// Read the current RFLAGS.AC flag state.
#[inline]
fn ac_flag_is_set() -> bool {
    let rflags: u64;
    unsafe {
        core::arch::asm!(
            "pushfq",
            "pop {0}",
            out(reg) rflags,
            options(nostack, preserves_flags)
        );
    }
    (rflags & EFLAGS_AC) != 0
}

/// Assert that the AC flag is cleared (SMAP protection active).
/// Panics if AC is set, meaning kernel is about to access user memory without
/// an explicit SMAP bypass window.
#[inline]
pub fn assert_ac_cleared() {
    if ac_flag_is_set() {
        panic!("AC flag is set — kernel accessing user memory without explicit SMAP bypass");
    }
}

/// Safely copy bytes from userspace into a kernel buffer.
///
/// 1. Validates the user pointer range via `validate_user_ptr`.
/// 2. Temporarily ensures SMAP bypass (STAC) if not already active.
/// 3. Copies with `rep movsb` (bounded to `USER_COPY_MAX` bytes).
/// 4. Restores the prior AC state.
///
/// Returns `Ok(())` on success or `Err(())` on invalid pointer.
#[inline]
pub fn copy_from_user(dst: &mut [u8], src: *const u8, len: usize) -> Result<(), ()> {
    if len == 0 {
        return Ok(());
    }
    if len > USER_COPY_MAX || len > dst.len() {
        return Err(());
    }
    if !crate::kernel::syscall::validate_user_ptr(src, len) {
        return Err(());
    }
    unsafe {
        let ac_was_set = ac_flag_is_set();
        if !ac_was_set {
            core::arch::asm!("stac");
        }
        // Use rep movsb for efficient copy — RCX = count, RSI = src, RDI = dst
        core::arch::asm!(
            "rep movsb",
            inout("rcx") len => _,
            inout("rsi") src => _,
            inout("rdi") dst.as_mut_ptr() => _,
            clobber_abi("C"),
            options(nostack),
        );
        if !ac_was_set {
            core::arch::asm!("clac");
        }
    }
    Ok(())
}

/// Safely copy bytes from a kernel buffer into userspace.
///
/// 1. Validates the user pointer range via `validate_user_ptr_mut`.
/// 2. Temporarily ensures SMAP bypass (STAC) if not already active.
/// 3. Copies with `rep movsb` (bounded to `USER_COPY_MAX` bytes).
/// 4. Restores the prior AC state.
///
/// Returns `Ok(())` on success or `Err(())` on invalid pointer.
#[inline]
pub fn copy_to_user(dst: *mut u8, src: &[u8], len: usize) -> Result<(), ()> {
    if len == 0 {
        return Ok(());
    }
    if len > USER_COPY_MAX || len > src.len() {
        return Err(());
    }
    if !crate::kernel::syscall::validate_user_ptr_mut(dst, len) {
        return Err(());
    }
    unsafe {
        let ac_was_set = ac_flag_is_set();
        if !ac_was_set {
            core::arch::asm!("stac");
        }
        core::arch::asm!(
            "rep movsb",
            inout("rcx") len => _,
            inout("rsi") src.as_ptr() => _,
            inout("rdi") dst => _,
            clobber_abi("C"),
            options(nostack),
        );
        if !ac_was_set {
            core::arch::asm!("clac");
        }
    }
    Ok(())
}

/// User context saved during syscall.
///
/// Layout matches the stack after 15 register pushes in `syscall_entry()`:
///
/// Offset | Field   | Source
/// -------|---------|------------------------
/// 0      | rbp     | push rbp
/// 8      | rax     | push rax  (syscall #)
/// 16     | rbx     | push rbx
/// 24     | rcx     | push rcx  (= user RIP)
/// 32     | rdx     | push rdx
/// 40     | rsi     | push rsi
/// 48     | rdi     | push rdi
/// 56     | r8      | push r8
/// 64     | r9      | push r9
/// 72     | r11     | push r11  (= user RFLAGS)
/// 80     | r12     | push r12
/// 88     | r13     | push r13
/// 96     | r14     | push r14
/// 104    | r15     | push r15
/// 112    | rsp     | push user_RSP (saved before stack switch)
///
/// NOTE: r10 is scratch in the syscall ABI and is NOT saved.
/// NOTE: rcx doubles as user RIP, r11 doubles as user RFLAGS.
#[repr(C)]
pub struct UserContext {
    pub rbp: usize,       // [RSP+0]
    pub rax: usize,       // [RSP+8]   syscall number
    pub rbx: usize,       // [RSP+16]
    pub rcx: usize,       // [RSP+24]  = user RIP (syscall saves RIP in RCX)
    pub rdx: usize,       // [RSP+32]
    pub rsi: usize,       // [RSP+40]
    pub rdi: usize,       // [RSP+48]
    pub r8: usize,        // [RSP+56]
    pub r9: usize,        // [RSP+64]
    pub r11: usize,       // [RSP+72]  = user RFLAGS (syscall saves RFLAGS in R11)
    pub r12: usize,       // [RSP+80]
    pub r13: usize,       // [RSP+88]
    pub r14: usize,       // [RSP+96]
    pub r15: usize,       // [RSP+104]
    pub rsp: usize,       // [RSP+112] user stack pointer
}

impl UserContext {}

/// Global user context for current process
pub static mut CURRENT_USER_CONTEXT: UserContext = UserContext {
    rbp: 0,
    rax: 0,
    rbx: 0,
    rcx: 0,
    rdx: 0,
    rsi: 0,
    rdi: 0,
    r8: 0,
    r9: 0,
    r11: 0x200,
    r12: 0,
    r13: 0,
    r14: 0,
    r15: 0,
    rsp: 0,
};

/// Linker-provided kernel stack top (32 KiB, from linker.ld `.stack` section).
extern "C" {
    static __stack_end: core::ffi::c_void;
}

/// Syscall entry point - called via syscall instruction
///
/// Bugs fixed in this rewrite:
///   1. `UserContext` struct layout now matches push order.
///   2. Switches to kernel stack BEFORE saving registers (no writes to user stack).
///   3. No longer overwrites saved r13/r14 with RCX/R11 (rcx+r11 restored by pop).
///   4. Clean push/pop save/restore without manual slot manipulation.
#[cfg_attr(target_arch = "x86_64", inline(never))]
pub unsafe extern "C" fn syscall_entry() {
    // Read the current task's kernel stack (set by scheduler on context switch)
    let kernel_sp = crate::kernel::scheduler::CURRENT_KSTACK as u64;

    // Stack overflow sentinel check: the scheduler places 0xDEADBEEF at the bottom
    // of each kernel stack during task creation. If the sentinel is overwritten,
    // the kernel stack grew past its allocation and we must halt before corrupting
    // adjacent memory. KSTACK_SIZE must match the scheduler's kernel stack size.
    const KSTACK_SIZE: usize = 0x4000;
    const KSTACK_SENTINEL: u64 = 0xDEADBEEF;
    // Guard: only check when CURRENT_KSTACK is populated (post-context-switch).
    // Before first switch, CURRENT_KSTACK is 0 and the check would underflow.
    if kernel_sp as usize >= KSTACK_SIZE {
        assert_eq!(
            unsafe { *((kernel_sp as usize - KSTACK_SIZE) as *const u64) },
            KSTACK_SENTINEL,
            "kernel stack overflow detected"
        );
    }

    core::arch::asm!(
        // ── Syscall entry register state ──────────────────────────────
        // RAX = syscall number
        // RDI = arg1, RSI = arg2, RDX = arg3, R10 = arg4, R8 = arg5, R9 = arg6
        // RCX = user RIP   (clobbered by `syscall`)
        // R11 = user RFLAGS (clobbered by `syscall`)
        // RSP = **user** stack pointer  (syscall does NOT switch stacks)
        // CS  = kernel code segment (from STAR MSR)
        // RIP = this function

        // ── Switch to kernel stack BEFORE any pushes ──────
        "mov r10, rsp",                // save user RSP in r10 (arg4 is scratch)
        "mov rsp, {ksp}",              // load kernel stack pointer

        // ── Push register save area (15 pushes, 120 bytes) ────────────
        // First push = user RSP (popped LAST during restore, via `pop rsp`)
        "push r10",                    // [RSP+112] user RSP
        "push r15",                    // [RSP+104]
        "push r14",                    // [RSP+96]
        "push r13",                    // [RSP+88]
        "push r12",                    // [RSP+80]
        "push r11",                    // [RSP+72]  user RFLAGS (for sysret)
        // r10 was clobbered as temp — scratch register, OK to lose
        "push r9",                     // [RSP+64]
        "push r8",                     // [RSP+56]
        "push rdi",                    // [RSP+48]
        "push rsi",                    // [RSP+40]
        "push rdx",                    // [RSP+32]
        "push rcx",                    // [RSP+24]  user RIP  (for sysret)
        "push rbx",                    // [RSP+16]
        "push rax",                    // [RSP+8]   syscall number
        "push rbp",                    // [RSP+0]

        // ── Kernel data segments ─────────────────────────────────────
        "mov ax, 0x10",
        "mov ds, ax",
        "mov es, ax",

	        // ── Re-enable interrupts (syscall cleared IF via FMASK) ──────
	        // Without this, the kernel blocks forever on serial_read_buf
	        // because hardware interrupts (timer, keyboard, serial) can't fire.
	        "sti",
	        // Enable SMAP bypass (STAC) for supervisor access to user pages.
	        // CR4.SMAP=1 blocks all supervisor-mode reads/writes to user-mapped
	        // pages, which would #GP every time a syscall dereferences a user
	        // buffer (do_read, do_write, do_execve, etc.). We intentionally scope
	        // the bypass to the entire syscall handler — per-access wrapping
	        // would need to touch every dereference site. CLAC restores the
	        // protection before returning to user mode.
	        "stac",

        // ── Remap args from Linux syscall ABI to C ABI ────────────────
        // User: RAX=syscall_num, RDI=arg1, RSI=arg2, RDX=arg3
        // C ABI: RDI=syscall_num, RSI=arg1, RDX=arg2, RCX=arg3
        "mov rcx, rdx",   // arg3: user RDX → RCX
        "mov rdx, rsi",   // arg2: user RSI → RDX
        "mov rsi, rdi",   // arg1: user RDI → RSI
        "mov rdi, rax",   // syscall_num: user RAX → RDI

        // ── Call C syscall dispatch ──────────────────────────────────
        "call {syscall_handler}",

        // ── Signal delivery check ────────────────────────────────────
        "mov rdi, rsp",
        "call {signal_check}",

        // ── Bug fix #1: clean register restore (reverse of pushes) ───
        "pop rbp",
        "add rsp, 8",                  // skip rax  (return value already in RAX)
        "pop rbx",
        "pop rcx",                     // RCX = user RIP  ✓  (for sysret)
        "pop rdx",
        "pop rsi",
        "pop rdi",
        "pop r8",
        "pop r9",
        "pop r11",                     // R11  = user RFLAGS  ✓  (for sysret)
        "pop r12",
        "pop r13",
        "pop r14",
        "pop r15",
        "pop rsp",                     // RSP  = user stack    ✓  (allows signal delivery)

	        // ── Return to user mode ──────────────────────────────────────
	        // sysretq loads RIP from RCX, RFLAGS from R11 (both restored above)
	        // Clear IF before sysret — user RFLAGS (from R11) will restore it
	        "clac",   // re-enable SMAP: block supervisor access to user pages
	        "cli",
        "sysretq",

        ksp = in(reg) kernel_sp,
        syscall_handler = sym crate::kernel::syscall::syscall_handler,
        signal_check = sym crate::kernel::process::signal_check_frame,
        options(noreturn)
    );
}

/// Initialize syscall handling - set up LSTAR MSR
pub fn init_syscall() {
    use crate::kernel::io::early_print;

    unsafe {
        // Enable SYSCALL/SYSRET via IA32_EFER.SCE (bit 0)
        let efer_lo: u32;
        let efer_hi: u32;
        core::arch::asm!(
            "mov ecx, 0xC0000080",
            "rdmsr",
            out("eax") efer_lo,
            out("edx") efer_hi,
        );
        crate::kernel::io::early_print("[SYSCALL] EFER before: 0x");
        crate::kernel::io::early_print_hex(((efer_hi as u64) << 32 | efer_lo as u64) as usize);
        crate::kernel::io::early_print("\n");

        let efer_new = efer_lo | 1; // Set SCE bit
        core::arch::asm!(
            "mov ecx, 0xC0000080",
            "wrmsr",
            in("eax") efer_new,
            in("edx") efer_hi,
        );

        let efer_check_lo: u32;
        let efer_check_hi: u32;
        core::arch::asm!(
            "mov ecx, 0xC0000080",
            "rdmsr",
            out("eax") efer_check_lo,
            out("edx") efer_check_hi,
        );
        crate::kernel::io::early_print("[SYSCALL] EFER after: 0x");
        crate::kernel::io::early_print_hex(((efer_check_hi as u64) << 32 | efer_check_lo as u64) as usize);
        crate::kernel::io::early_print("\n");

        let lstar: u64 = syscall_entry as *const () as u64;
        crate::kernel::io::early_print("[SYSCALL] LSTAR=0x");
        crate::kernel::io::early_print_hex(lstar as usize);
        crate::kernel::io::early_print("\n");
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

        // STAR MSR: kernel cs = 0x08, user cs = 0x1B, user ss = 0x23
        // EDX[15:0]=SYSCALL CS(0x08), EDX[31:16]=SYSRET SS(0x23)
        // EAX[15:0]=SYSRET CS compat(0x08), EAX[31:16]=SYSRET CS(0x1B)
        core::arch::asm!(
            "mov ecx, 0xC0000081",
            "mov edx, edx",
            "mov eax, eax",
            "wrmsr",
            in("edx") 0x0023_0008u32,
            in("eax") 0x001B_0008u32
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

/// Context switch function - switches tasks and page tables.
/// For kernel tasks: uses `ret` to return to caller in ring 0.
/// For user tasks: uses `sysretq` to drop from ring 0 to ring 3.
#[no_mangle]
pub unsafe extern "C" fn context_switch(
    old_context: *mut TaskContext,
    new_context: *const TaskContext,
    new_cr3: usize,
) {
    let is_user = !crate::kernel::scheduler::CURRENT_IS_KERNEL;

    // Update TSS.RSP0 so the new task's kernel stack is used on ring 3→0 transitions
    crate::arch::tss::update_rsp0(crate::kernel::scheduler::CURRENT_KSTACK as u64);

    core::arch::asm!(
        // ── SMAP safety: clear AC before saving context ────────────────
        // If we entered context_switch from a syscall handler, AC may be set
        // (due to STAC at syscall_entry). We must clear it to prevent any
        // speculative access to user pages during the save sequence.
        "clac",

        // Save FPU state (non-destructive, does not affect flags)
        "fxsave [{fpu_old}]",

        // Save callee-saved registers to current stack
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

        // Save current RSP into old_context.rsp
        "mov rax, rdi",
        "add rax, {rsp_off}",
        "mov [rax], rsp",

        // Switch page tables
        "mov cr3, rdx",

        // Load new RSP
        "mov rax, rsi",
        "add rax, {rsp_off}",
        "mov rsp, [rax]",

        // Restore callee-saved registers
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

        // Restore FPU state
        "fxrstor [{fpu_new}]",

        // Branch: user task needs sysretq, kernel task uses ret
        "cmp byte ptr [{is_user_flag}], 0",
        "je 2f",

        // User task: prepare sysretq
        // Pop the entry address (frame[15]) into RCX = user RIP for sysretq
        "pop rcx",
        // ── SMAP bypass: re-enable STAC before returning to user mode ──
        // If this task was preempted while in a syscall handler, AC was
        // cleared above. Restore it so the resumed syscall can access user
        // buffers. sysretq returns to ring 3 where SMAP does not apply.
        "stac",
        "mov r11, 0x202",
        "mov ax, 0x23",
        "mov ds, ax",
        "mov es, ax",
        "mov fs, ax",
        "mov gs, ax",
        "sysretq",

        "2:",
        "ret",

        rsp_off = const { core::mem::offset_of!(TaskContext, rsp) },
        fpu_old = in(reg) ((old_context as *const u8).add(core::mem::offset_of!(TaskContext, fpu_state))) as *mut u8,
        fpu_new = in(reg) ((new_context as *const u8).add(core::mem::offset_of!(TaskContext, fpu_state))) as *const u8,
        is_user_flag = in(reg) &is_user as *const bool,
        options(noreturn)
    );
}

/// Load user segment registers (0x20 = user data segment)
pub fn set_user_segments() {
    unsafe {
        // 0x23 = user data segment (index 4) with RPL=3
        core::arch::asm!(
            "mov ax, 0x23",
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

        // Set argc=0 (RDI) and argv=NULL (RSI) for C ABI
        "xor edi, edi",
        "xor esi, esi",

        // Load user data segments (NOT SS — iretq handles that)
        "mov ax, 0x23",
        "mov ds, ax",
        "mov es, ax",
        "mov fs, ax",
        "mov gs, ax",

        // ── SMAP safety: ensure AC is cleared before entering user mode ─
        // In user mode, SMAP does not apply (user can access user pages).
        // But before iretq we're still in ring 0 — CLAC ensures no
        // supervisor-mode access to user pages after the transition.
        "clac",

        // Return to user mode
        "iretq",

        stack = in(reg) user_stack,
        entry = in(reg) entry,
        cr3 = in(reg) cr3,
        options(noreturn)
    );
}
