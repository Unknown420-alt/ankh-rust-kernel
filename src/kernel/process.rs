//! Process Management for ANKH Kernel

use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use crate::kernel::ipc::SignalHandler;

pub const MAX_PROCESSES: usize = 256;

/// Default signal actions
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SigAction {
    Terminate,
    Stop,
    Continue,
    Ignore,
    Core,
}

/// Determine default action for a signal number
pub const fn default_sig_action(sig: usize) -> SigAction {
    match sig {
        1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 30 | 31 => SigAction::Terminate,
        9 => SigAction::Terminate,  // SIGKILL - cannot be caught/blocked
        17 => SigAction::Ignore,    // SIGCHLD
        18 => SigAction::Continue,  // SIGCONT
        19 => SigAction::Stop,      // SIGSTOP - cannot be caught/blocked
        20 | 21 | 22 => SigAction::Stop,  // SIGTSTP, SIGTTIN, SIGTTOU
        23 | 24 | 25 | 26 | 27 | 28 | 29 => SigAction::Terminate,
        _ => SigAction::Terminate,
    }
}

/// Bit index for each signal in pending/mask bitfields
pub const fn sig_bit(sig: usize) -> u32 {
    if sig == 0 || sig > 32 { 0 } else { 1u32 << (sig - 1) }
}

pub const SIG_HANDLER_COUNT: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProcessState {
    Running,
    Sleeping,
    Stopped,
    Zombie,
    Created,
}

#[derive(Debug, Clone, Copy)]
pub struct Process {
    pub pid: u32,
    pub ppid: u32,
    // UID/GID removed - ANKH uses pure capability-based identity
    pub state: ProcessState,
    pub exit_code: i32,
    pub virtual_memory: usize,
    pub physical_memory: usize,
    pub heap_start: usize,
    pub heap_size: usize,
    pub stack_start: usize,
    pub stack_size: usize,
    pub program_entry: usize,
    pub cwd: [u8; 256],
    pub name: [u8; 64],
    // Capability table for this process - enables delegation
    pub cap_namespace_id: u32,
    // Per-process capability bitmask for O(1) capability checks
    pub caps: u8,
    // Physical address of this process's PML4 (page table root)
    // 0 means use kernel's default page tables
    pub pml4_phys: usize,
    // Signal handling (POSIX compatibility layer)
    pub signal_handlers: [SignalHandler; SIG_HANDLER_COUNT],
    pub signal_mask: u32,
    pub pending_signals: u32,
    // Saved user context for signal handler sigreturn
    pub signal_frame_rip: usize,
    pub signal_frame_rsp: usize,
    // E2: Per-process sigreturn pending state (avoids global races)
    pub sigreturn_pending_rip: usize,
    pub sigreturn_pending_rsp: usize,
    // Scheduler task ID (-1 = no task)
    pub task_id: i32,
    // Child PIDs for reparenting
    pub children: [u32; 32],
    pub child_count: u8,
    // Per-process file descriptor table
    pub fd_table: crate::kernel::fd_table::FdTable,
}

impl Process {
    pub fn new(pid: u32, ppid: u32, name: &str) -> Self {
        let mut p = Process {
            pid,
            ppid,
            // uid/gid removed - ANKH uses pure capability-based identity
            state: ProcessState::Created,
            exit_code: 0,
            virtual_memory: 0,
            physical_memory: 0,
            heap_start: 0,
            heap_size: 0,
            stack_start: 0,
            stack_size: 0,
            program_entry: 0,
            cwd: [0u8; 256],
            name: [0u8; 64],
            // Each process gets its own capability namespace
            cap_namespace_id: pid,
            caps: 0,
            // Default to kernel page tables (0 = use kernel PML4)
            pml4_phys: 0,
            // Signal handling initialised to defaults
            signal_handlers: [SignalHandler::new(); SIG_HANDLER_COUNT],
            signal_mask: 0,
            pending_signals: 0,
            signal_frame_rip: 0,
            signal_frame_rsp: 0,
            sigreturn_pending_rip: 0,
            sigreturn_pending_rsp: 0,
            task_id: -1,
            children: [0; 32],
            child_count: 0,
            fd_table: crate::kernel::fd_table::FdTable::new(),
        };

        p.cwd[0] = b'/';

        let name_bytes = name.as_bytes();
        let len = name_bytes.len().min(63);
        p.name[..len].copy_from_slice(&name_bytes[..len]);

        p
    }

    pub fn set_heap(&mut self, start: usize, size: usize) {
        self.heap_start = start;
        self.heap_size = size;
    }

    pub fn set_stack(&mut self, start: usize, size: usize) {
        self.stack_start = start;
        self.stack_size = size;
    }

    pub fn set_state(&mut self, state: ProcessState) {
        self.state = state;
    }

    pub fn set_exit_code(&mut self, code: i32) {
        self.exit_code = code;
    }
}

pub static NEXT_PID: AtomicU64 = AtomicU64::new(1);
pub static CURRENT_PID: AtomicU32 = AtomicU32::new(0);
pub static mut PROCESSES: [Option<Process>; MAX_PROCESSES] = [None; MAX_PROCESSES];

pub fn create_process(name: &str) -> Option<u32> {
    unsafe {
        let pid = NEXT_PID.fetch_add(1, Ordering::SeqCst) as u32;
        let parent_pid = CURRENT_PID.load(Ordering::SeqCst);

        for i in 0..MAX_PROCESSES {
            if PROCESSES[i].is_none() {
                PROCESSES[i] = Some(Process::new(pid, parent_pid, name));
                return Some(pid);
            }
        }
    }
    None
}

pub fn get_process(pid: u32) -> Option<&'static Process> {
    unsafe {
        for i in 0..MAX_PROCESSES {
            if let Some(ref p) = PROCESSES[i] {
                if p.pid == pid {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn get_process_mut(pid: u32) -> Option<&'static mut Process> {
    unsafe {
        for i in 0..MAX_PROCESSES {
            if let Some(ref mut p) = PROCESSES[i] {
                if p.pid == pid {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn get_process_by_index(index: usize) -> Option<&'static Process> {
    unsafe {
        if index < MAX_PROCESSES {
            PROCESSES[index].as_ref()
        } else {
            None
        }
    }
}

pub fn get_process_mut_by_index(index: usize) -> Option<&'static mut Process> {
    unsafe {
        if index < MAX_PROCESSES {
            PROCESSES[index].as_mut()
        } else {
            None
        }
    }
}

pub fn kill_process(pid: u32, signal: i32) -> bool {
    let mut should_cleanup = false;
    let mut should_stop = false;
    let mut should_continue = false;
    let mut should_ignore = false;
    let mut should_terminate = false;
    
    if let Some(p) = get_process_mut(pid) {
        match signal {
            9 => {
                // SIGKILL: immediate termination, cannot be caught/blocked
                p.set_state(ProcessState::Zombie);
                should_cleanup = true;
                should_stop = false;
                should_continue = false;
                should_ignore = false;
                should_terminate = false;
            }
            19 => {
                // SIGSTOP: immediate stop, cannot be caught/blocked
                p.set_state(ProcessState::Stopped);
                should_cleanup = false;
                should_stop = false;
                should_continue = false;
                should_ignore = false;
                should_terminate = false;
            }
            _ => {
                should_cleanup = false;
                should_stop = false;
                should_continue = false;
                should_ignore = false;
                should_terminate = false;
                // Other signals: queue via notification system
                let sig = signal as usize;
                if sig >= 1 && sig < SIG_HANDLER_COUNT {
                    // Check if signal is masked
                    if p.signal_mask & sig_bit(sig) == 0 {
                        // Copy handler (behind mutable ref)
                        let handler = p.signal_handlers[sig];
                        if handler.handler == crate::kernel::ipc::SIG_IGN {
                            return true;  // Ignored
                        }
                        // Check if there is a user handler
                        if handler.handler > crate::kernel::ipc::SIG_IGN {
                            // User handler registered — set pending, will be delivered on return to userspace
                            p.pending_signals |= sig_bit(sig);
                            return true;
                        }
                    } else {
                        // Signal is masked — mark as pending
                        p.pending_signals |= sig_bit(sig);
                        return true;
                    }
                }
                // Default action for unhandled signals
                let action = default_sig_action(signal as usize);
                match action {
                    SigAction::Terminate | SigAction::Core => {
                        p.set_state(ProcessState::Zombie);
                        should_cleanup = true;
                    }
                    SigAction::Stop => {
                        p.set_state(ProcessState::Stopped);
                        should_stop = true;
                    }
                    SigAction::Continue => {
                        p.set_state(ProcessState::Running);
                        should_continue = true;
                    }
                    SigAction::Ignore => {
                        should_ignore = true;
                    }
                }
            }
        }
    } else {
        return false;
    }
    
    // Perform cleanup outside of the mutable borrow
    if should_cleanup {
        cleanup_process(pid);
    }
    true
}

/// Signal frame on the user stack for signal delivery.
/// Laid out so the handler's return address points to a trampoline
/// that calls SYS_SIGRETURN to restore the original context.
#[repr(C)]
pub struct SigFrame {
    pub sig_num: u32,
    pub _pad: u32,
    pub saved_rip: usize,
    pub saved_rsp: usize,
}

/// x86_64 trampoline: mov eax, 78 (SYS_SIGRETURN); syscall
pub const SIGRETURN_TRAMPOLINE: [u8; 7] = [0xb8, 0x4e, 0x00, 0x00, 0x00, 0x0f, 0x05];

/// Check for pending signals and deliver user-handler signals by setting up
/// a signal frame on the user's stack. Also applies any pending sigreturn restores.
/// Called from the syscall_entry assembly after `syscall_handler` returns.
/// frame_ptr points to the register save area on the kernel stack.
///
/// Layout (15 register pushes, see syscall_entry in context.rs):
///   [0]  = rbp
///   [1]  = rax
///   [2]  = rbx
///   [3]  = rcx  ← user RIP (pop rcx reads this)
///   [9]  = r11  ← user RFLAGS
///   [14] = user RSP (pop rsp reads this)
#[no_mangle]
pub unsafe extern "C" fn signal_check_frame(frame_ptr: *mut usize) {
    const RIP_SLOT: usize = 3;
    const RSP_SLOT: usize = 14;

    // Check pending signals for current process
    let current_pid = CURRENT_PID.load(core::sync::atomic::Ordering::SeqCst);
    if let Some(p) = get_process_mut(current_pid) {
        // E2: Per-process sigreturn restore instead of global state
        let saved_rip = p.sigreturn_pending_rip;
        if saved_rip != 0 {
            let saved_rsp = p.sigreturn_pending_rsp;
            p.sigreturn_pending_rip = 0;
            p.sigreturn_pending_rsp = 0;
            *frame_ptr.add(RIP_SLOT) = saved_rip;
            *frame_ptr.add(RSP_SLOT) = saved_rsp;
            return;
        }
        let pending = p.pending_signals & !p.signal_mask;
        if pending == 0 {
            return;
        }
        for sig in 1..SIG_HANDLER_COUNT {
            if pending & sig_bit(sig) != 0 {
                let handler = p.signal_handlers[sig];
                p.pending_signals &= !sig_bit(sig);

                if handler.handler == crate::kernel::ipc::SIG_IGN {
                    continue;
                }
                if handler.handler > crate::kernel::ipc::SIG_IGN {
                    // ── User-defined handler ──
                    let user_rip = *frame_ptr.add(RIP_SLOT);
                    let user_rsp = *frame_ptr.add(RSP_SLOT);

                    // D9: Validate RSP does not underflow (wrapping_sub would wrap to kernel space)
                    const FRAME_SIZE: usize = 48;
                    if user_rsp < FRAME_SIZE || user_rsp - FRAME_SIZE < 0x8000000 {
                        // Invalid RSP - can't deliver signal, terminate process
                        p.set_state(ProcessState::Zombie);
                        return;
                    }
                    // Build signal frame at user_rsp - sigframe_size
                    // Layout (growing down from user_rsp):
                    //   [user_rsp - 48 .. user_rsp - 40] sig_num + pad
                    //   [user_rsp - 40 .. user_rsp - 32] saved_rip
                    //   [user_rsp - 32 .. user_rsp - 24] saved_rsp
                    //   [user_rsp - 24 .. user_rsp - 17] trampoline code (7 bytes)
                    //   [user_rsp - 17]                  pad (1 byte, aligns return_addr)
                    //   [user_rsp - 16 .. user_rsp - 8]  return_addr (= addr of trampoline)
                    //   [user_rsp - 8]                   ← handler RSP (16-byte aligned)
                    let base = user_rsp - FRAME_SIZE;
                    let tramp_addr = base.wrapping_add(24);

                    // Save original context for sigreturn
                    p.signal_frame_rip = user_rip;
                    p.signal_frame_rsp = user_rsp;

                    // Write sig_num + pad at base
                    core::ptr::write_volatile(base as *mut u32, sig as u32);
                    core::ptr::write_volatile(base.wrapping_add(4) as *mut u32, 0); // pad
                    // Write saved_rip at base+8
                    core::ptr::write_volatile(base.wrapping_add(8) as *mut usize, user_rip);
                    // Write saved_rsp at base+16
                    core::ptr::write_volatile(base.wrapping_add(16) as *mut usize, user_rsp);
                    // Write trampoline code at base+24
                    core::ptr::copy_nonoverlapping(
                        SIGRETURN_TRAMPOLINE.as_ptr(),
                        (base.wrapping_add(24)) as *mut u8,
                        7,
                    );
                    // Write return_addr at base+32 (points to trampoline at base+24)
                    core::ptr::write_volatile(
                        base.wrapping_add(32) as *mut usize,
                        tramp_addr,
                    );

                    // Override saved RIP and RSP in register save area
                    *frame_ptr.add(RIP_SLOT) = handler.handler;
                    *frame_ptr.add(RSP_SLOT) = base.wrapping_add(32);
                    return;
                }
                // Default handler
                let action = default_sig_action(sig);
                match action {
                    SigAction::Terminate | SigAction::Core => {
                        p.set_state(ProcessState::Zombie);
                        return; // process will be cleaned up
                    }
                    SigAction::Stop => {
                        p.set_state(ProcessState::Stopped);
                        return;
                    }
                    SigAction::Continue => {
                        p.set_state(ProcessState::Running);
                        return;
                    }
                    SigAction::Ignore => {}
                }
            }
        }
    }
}

/// Deliver any pending signals for a process (called before returning to userspace).
/// Returns true if the process should be terminated.
pub fn check_pending_signals(pid: u32) -> bool {
    if let Some(p) = get_process_mut(pid) {
        let pending = p.pending_signals & !p.signal_mask;
        if pending == 0 {
            return false;
        }
        // Find and act on the highest-priority pending signal
        for sig in 1..SIG_HANDLER_COUNT {
            if pending & sig_bit(sig) != 0 {
                let handler = p.signal_handlers[sig];
                // Clear the pending bit
                p.pending_signals &= !sig_bit(sig);

                if handler.handler == crate::kernel::ipc::SIG_IGN {
                    continue;  // Ignored, check next
                }
                if handler.handler > crate::kernel::ipc::SIG_IGN {
                    // User-defined handler: in a full implementation we'd set up the
                    // signal frame on the stack. For now, mark as handled (stub).
                    // TODO: invoke user handler by pushing sigframe onto userspace stack
                    continue;
                }
                // Default handler
                let action = default_sig_action(sig);
                match action {
                    SigAction::Terminate | SigAction::Core => {
                        p.set_state(ProcessState::Zombie);
                        return true;
                    }
                    SigAction::Stop => {
                        p.set_state(ProcessState::Stopped);
                        return true;
                    }
                    SigAction::Continue => {
                        p.set_state(ProcessState::Running);
                        return false;
                    }
                    SigAction::Ignore => {}
                }
            }
        }
    }
    false
}

/// Free per-process resources when a process exits.
/// Should be called when a process transitions to Zombie state.
pub fn cleanup_process(pid: u32) {
    // 1. Reparent all children to PID 1 (init)
    unsafe {
        for i in 0..MAX_PROCESSES {
            if let Some(ref mut p) = PROCESSES[i] {
                if p.ppid == pid && p.pid != 1 {
                    p.ppid = 1;
                }
            }
        }
    }

    // 2. Free per-process page tables if the process had its own PML4
    if let Some(p) = get_process(pid) {
        if p.pml4_phys != 0 {
            unsafe {
                crate::kernel::paging::destroy_process_pml4(p.pml4_phys);
            }
        }
    }
    // Clear pml4_phys to prevent dangling pointer reference after cleanup
    if let Some(p) = get_process_mut(pid) {
        p.pml4_phys = 0;
    }

    // 3. Close file descriptors for this process
    if let Some(p) = get_process_mut(pid) {
        // Close all per-process FDs
        p.fd_table.close_all();
    }
}

/// Reap zombie processes whose parent is PID 1 (init).
/// Should be called periodically to prevent zombie accumulation.
/// Mirrors the POSIX init-as-reaper pattern.
pub fn reap_orphans() {
    unsafe {
        let mut any = false;
        for i in 0..MAX_PROCESSES {
            let state = PROCESSES[i].as_ref().map(|p| (p.state, p.ppid, p.task_id));
            let reap = match state {
                Some((ProcessState::Zombie, ppid, _)) if ppid == 1 => true,
                _ => false,
            };
            if reap {
                if let Some((_, _, tid)) = state {
                    if tid >= 0 {
                        crate::kernel::scheduler::SCHEDULER.cleanup_task(tid as usize);
                    }
                }
                PROCESSES[i] = None;
                any = true;
            }
        }
        if any {
            crate::kernel::io::early_print("[REAPER] Reclaimed orphaned zombies\n");
        }
    }
}

pub fn init() {
    use crate::kernel::io::early_print;
    // Create the init process (PID 1) and set it as current
    if let Some(pid) = create_process("init") {
        CURRENT_PID.store(pid, Ordering::SeqCst);
        if let Some(p) = get_process_mut(pid) {
            p.state = ProcessState::Running;
            // PID 1 (init) gets full capabilities for system bootstrapping
            p.caps = crate::kernel::capability::CAP_ALL;
        }
        // Allocate PID 1's capabilities in the CapTable so CapTable-based
        // enforcement and the bitmask stay consistent.
        unsafe {
            crate::kernel::capability::KERNEL_CAP_TABLE.allocate(
                crate::kernel::capability::CAP_ALL,
                pid as u64,
            );
        }
    }
    early_print("[OK] Process management initialized\n");
}
