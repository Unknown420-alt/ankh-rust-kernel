//! Task and Scheduler

use core::sync::atomic::{AtomicBool, Ordering};

/// Maximum number of tasks
const MAX_TASKS: usize = 256;

/// Maximum kernel stack size (8KB)
const KERNEL_STACK_SIZE: usize = 0x4000;

/// User stack size — canonical definition lives in kernel::user
use crate::kernel::user::USER_STACK_SIZE;

/// Task states
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TaskState {
    Running,
    Ready,
    Blocked,
    Terminated,
}

/// Task context saved on context switch
#[derive(Clone, Copy)]
#[repr(C, align(16))]  // 16-byte alignment required for fxsave/fxrstor on fpu_state
pub struct TaskContext {
    pub rax: usize,
    pub rbx: usize,
    pub rcx: usize,
    pub rdx: usize,
    pub rsi: usize,
    pub rdi: usize,
    pub rbp: usize,
    pub r8: usize,
    pub r9: usize,
    pub r10: usize,
    pub r11: usize,
    pub r12: usize,
    pub r13: usize,
    pub r14: usize,
    pub r15: usize,
    pub rip: usize,
    pub rsp: usize,
    pub rflags: usize,
    /// FXSAVE area: XMM0-15, MXCSR, FCW, FSW, FTW, FOP, FIP, FDP, etc.
    /// 16-byte aligned (offset 144 = 9*16)
    pub fpu_state: [u8; 512],
}

impl TaskContext {
    /// Create a new task context matching context_switch's push/pop layout.
    ///
    /// context_switch PUSH order: rbp, rax, rbx, rcx, rdx, rdi, rsi, r8..r15
    /// Stack (lowâ†’high): [rbp, rax, rbx, rcx, rdx, rdi, rsi, r8, r9, r10, r11, r12, r13, r14, r15, entry]
    /// After 15 pops RSP points at entry; `ret` jumps there.
    pub fn new(rip: usize, stack_top: usize) -> Self {
        let frame_size = 16 * core::mem::size_of::<usize>(); // 128 bytes
        let rsp = stack_top - frame_size;
        unsafe {
            let frame = rsp as *mut usize;
            // Push order (low addr first): rbp, rax, rbx, rcx, rdx, rdi, rsi, r8..r15
            *frame.add(0)  = 0;        // rbp
            *frame.add(1)  = 0;        // rax
            *frame.add(2)  = 0;        // rbx
            *frame.add(3)  = 0;        // rcx
            *frame.add(4)  = 0;        // rdx
            *frame.add(5)  = 0;        // rdi
            *frame.add(6)  = 0;        // rsi
            *frame.add(7)  = 0;        // r8
            *frame.add(8)  = 0;        // r9
            *frame.add(9)  = 0;        // r10
            *frame.add(10) = 0;        // r11
            *frame.add(11) = 0;        // r12
            *frame.add(12) = 0;        // r13
            *frame.add(13) = 0;        // r14
            *frame.add(14) = 0;        // r15
            *frame.add(15) = rip;      // return address (entry point)
        }
        TaskContext {
            rax: 0, rbx: 0, rcx: 0, rdx: 0, rsi: 0, rdi: 0, rbp: 0,
            r8: 0, r9: 0, r10: 0, r11: 0, r12: 0, r13: 0, r14: 0, r15: 0,
            rip,
            rsp,
            rflags: 0x200,
            fpu_state: {
                // Default FXSAVE state: FCW=0x037F (round to nearest, all exceptions masked)
                // MXCSR=0x1F80 (all exceptions masked, round to nearest)
                let mut s = [0u8; 512];
                s[0] = 0x7F; s[1] = 0x03;  // FCW at offset 0
                s[24] = 0x80; s[25] = 0x1F; // MXCSR at offset 24
                s
            },
        }
    }
}

/// Task Control Block
#[derive(Clone, Copy)]
pub struct Task {
    pub id: usize,
    pub state: TaskState,
    pub context: TaskContext,
    pub kernel_stack: usize,
    pub user_stack: usize,
    pub priority: u8,
    pub is_kernel: bool,
    /// Corresponding Process PID (0 = kernel task, no process)
    pub pid: u32,
    /// CR3 value for this task's page tables (0 = use kernel CR3)
    pub cr3: usize,
    /// Stack canary value for stack overflow detection (0 = no canary)
    pub stack_canary: usize,
}

impl Task {
    pub fn new_kernel(id: usize, entry: usize, stack_size: usize) -> Option<Self> {
        // Allocate kernel stack and use the TOP as RSP (stacks grow down)
        let kernel_stack = unsafe {
            let ptr = crate::kernel::heap::kmalloc(stack_size);
            if ptr.is_null() {
                crate::kernel::io::early_print("[SCHED] FATAL: kernel stack alloc failed\n");
                return None;
            }
            // Place stack overflow sentinel at bottom of kernel stack
            core::ptr::write(ptr as *mut u64, 0xDEADBEEF);
            (ptr as usize) + stack_size // top of allocated block
        };
        Some(Task {
            id,
            state: TaskState::Ready,
            context: TaskContext::new(entry, kernel_stack),
            kernel_stack,
            user_stack: 0,
            priority: 1,
            is_kernel: true,
            pid: 0,
            cr3: 0, // Use kernel page tables
            stack_canary: 0, // Kernel tasks don't need canary
        })
    }

    pub fn new_user(id: usize, entry: usize, stack_top: usize, cr3_val: usize, pid: u32) -> Option<Self> {
        // Allocate a dedicated kernel stack (NOT shared with user stack)
        let kernel_stack = unsafe {
            let ptr = crate::kernel::heap::kmalloc(KERNEL_STACK_SIZE);
            if ptr.is_null() {
                crate::kernel::io::early_print("[SCHED] FATAL: user kernel stack alloc failed\n");
                return None;
            }
            // Place stack overflow sentinel at bottom of kernel stack
            core::ptr::write(ptr as *mut u64, 0xDEADBEEF);
            (ptr as usize) + KERNEL_STACK_SIZE // top of allocated block (stack grows down)
        };
        let user_stack = stack_top;

        // Generate a stack canary from TSC for stack overflow detection
        let canary: usize = unsafe {
            let tsc_lo: u32;
            core::arch::asm!("rdtsc", out("eax") tsc_lo, out("edx") _);
            tsc_lo as usize ^ 0xDEADBEEF
        };

        // Place canary at the bottom of the user stack (first 8 bytes)
        unsafe {
            let canary_ptr = (user_stack - USER_STACK_SIZE) as *mut usize;
            *canary_ptr = canary;
        }

        // Transition the corresponding Process state to Running
        if let Some(p) = crate::kernel::process::get_process_mut(pid) {
            p.state = crate::kernel::process::ProcessState::Running;
        }
        Some(Task {
            id,
            state: TaskState::Ready,
            context: TaskContext::new(entry, user_stack),
            kernel_stack,
            user_stack,
            priority: 1,
            is_kernel: false,
            pid,
            cr3: cr3_val,
            stack_canary: canary,
        })
    }
}

/// Simple round-robin scheduler
pub struct Scheduler {
    tasks: [Option<Task>; MAX_TASKS],
    pub current_task: usize,
    pub task_count: usize,
}

/// Current task's kernel stack top (updated on every context switch).
/// Read by syscall_entry to avoid using a shared global stack.
///
/// # Safety
///
/// This global is written inside a critical section (`IrqGuard`) during
/// `yield_now()` and read from interrupt / syscall entry context.
/// On SMP systems all access must be serialized by holding `SCHEDULER_LOCK`.
pub static mut CURRENT_KSTACK: usize = 0;
/// Whether the current task is a kernel task (for context_switch ring transition).
///
/// # Safety
///
/// Must be updated atomically with `CURRENT_KSTACK` — both are written
/// together in `yield_now()` under `IrqGuard`. On SMP systems, hold
/// `SCHEDULER_LOCK` when reading or writing.
pub static mut CURRENT_IS_KERNEL: bool = true;

impl Scheduler {
    pub const fn new() -> Self {
        Scheduler {
            tasks: [None; MAX_TASKS],
            current_task: 0,
            task_count: 0,
        }
    }

    /// Add a new kernel task
    pub fn spawn_kernel(&mut self, entry: usize) -> Option<usize> {
        let id = self.task_count;
        if id >= MAX_TASKS {
            return None;
        }

        if let Some(task) = Task::new_kernel(id, entry, KERNEL_STACK_SIZE) {
            self.tasks[id] = Some(task);
            self.task_count += 1;
            NEW_TASK_FLAG.store(true, Ordering::Release);
            Some(id)
        } else {
            None
        }
    }

    /// Add a new user task
    pub fn spawn_user(&mut self, entry: usize, stack_top: usize, cr3_val: usize, pid: u32) -> Option<usize> {
        let id = self.task_count;
        if id >= MAX_TASKS {
            return None;
        }

        if let Some(task) = Task::new_user(id, entry, stack_top, cr3_val, pid) {
            self.tasks[id] = Some(task);
            self.task_count += 1;
            NEW_TASK_FLAG.store(true, Ordering::Release);
            Some(id)
        } else {
            None
        }
    }

    /// Get current task
    pub fn current(&self) -> Option<&Task> {
        if self.task_count == 0 {
            return None;
        }
        self.tasks[self.current_task].as_ref()
    }

    /// Get current task mutably
    pub fn current_mut(&mut self) -> Option<&mut Task> {
        if self.task_count == 0 {
            return None;
        }
        self.tasks[self.current_task].as_mut()
    }

    /// Get task by ID
    pub fn get_task(&self, id: usize) -> Option<&Task> {
        if id >= MAX_TASKS { return None; }
        self.tasks[id].as_ref()
    }

    /// Get task by ID mutably
    pub fn get_task_mut(&mut self, id: usize) -> Option<&mut Task> {
        if id >= MAX_TASKS { return None; }
        self.tasks[id].as_mut()
    }

    /// Insert a task at a specific slot (used by fork to place child at a known id)
    pub fn spawn_with_id(&mut self, id: usize, task: Task) {
        self.tasks[id] = Some(task);
        if id >= self.task_count {
            self.task_count = id + 1;
        }
    }

    /// Schedule next task (round-robin)
    pub fn schedule(&mut self) {
        if self.task_count == 0 {
            return;
        }

        let start = self.current_task;
        let mut checked = 0;
        while checked < self.task_count {
            self.current_task = (self.current_task + 1) % self.task_count;

            if let Some(ref task) = self.tasks[self.current_task] {
                if task.state == TaskState::Ready || task.state == TaskState::Running {
                    return;
                }
            }
            checked += 1;
        }
        // No runnable task found — keep current_task at start
        self.current_task = start;
        // Yield CPU pipeline to avoid busy-loop spinning when all tasks
        // are blocked (critical for single-task / idle scenarios).
        pause();
    }

    /// Yield to scheduler
    pub fn yield_now(&mut self) {
        let _guard = IrqGuard::disable();
        let old_ctx: *mut TaskContext;
        {
            let current = self.current_mut();
            if current.is_none() {
                // Safety: reset current_task to 0 if somehow out of range
                if self.current_task >= self.task_count {
                    self.current_task = 0;
                }
                if self.current_mut().is_none() { return; }
            }
            let current = self.current_mut().unwrap();
            // Don't resurrect terminated tasks
            if current.state != TaskState::Terminated {
                current.state = TaskState::Ready;
            }
            old_ctx = &mut current.context as *mut TaskContext;
        }

        self.schedule();

        // Reclaim orphaned zombie processes (children of PID 1 / init)
        crate::kernel::process::reap_orphans();

        let new_ctx: *const TaskContext;
        let new_cr3: usize;
        let new_kernel_stack: usize;
        let new_is_kernel: bool;
        {
            let next = self.current_mut();
            if next.is_none() {
                if self.current_task >= self.task_count {
                    self.current_task = 0;
                }
                if self.current_mut().is_none() { return; }
            }
            let next = self.current_mut().unwrap();
            // Don't switch to a terminated task
            if next.state == TaskState::Terminated {
                return;
            }
            next.state = TaskState::Running;
            new_ctx = &next.context as *const TaskContext;
            new_cr3 = next.cr3;
            new_kernel_stack = next.kernel_stack;
            new_is_kernel = next.is_kernel;
        }

        crate::kernel::perfcounters::PERF.inc_ctx_switch();

        unsafe {
            crate::arch::tss::update_rsp0(new_kernel_stack as u64);
            CURRENT_KSTACK = new_kernel_stack;
            CURRENT_IS_KERNEL = new_is_kernel;
            context_switch(old_ctx, new_ctx, new_cr3);
        }
    }

    /// Block current task
    pub fn block_current(&mut self) {
        let _guard = IrqGuard::disable();
        if let Some(ref mut task) = self.current_mut() {
            task.state = TaskState::Blocked;
        }
        self.schedule();
    }

    /// Terminate current task
    pub fn terminate_current(&mut self) {
        let _guard = IrqGuard::disable();
        if let Some(ref mut task) = self.current_mut() {
            task.state = TaskState::Terminated;
        }
        self.schedule();
    }

    /// Check the stack canary for the current user task.
    /// Returns true if intact, false if corrupted (stack overflow).
    pub fn check_canary(&self) -> bool {
        let task = match self.current() {
            Some(t) => t,
            None => return true,
        };
        if task.is_kernel || task.stack_canary == 0 || task.user_stack == 0 {
            return true;
        }
        unsafe {
            let user_stack_base = task.user_stack - USER_STACK_SIZE;
            let stored_canary = *(user_stack_base as *const usize);
            if stored_canary != task.stack_canary {
                crate::kernel::io::early_print("[SCHED] FATAL: Stack canary corrupted! Stack overflow detected.\n");
                return false;
            }
        }
        true
    }

    /// Clean up a terminated task: free its kernel stack and clear the slot.
    pub fn cleanup_task(&mut self, task_id: usize) {
        let _guard = IrqGuard::disable();
        if task_id >= MAX_TASKS { return; }
        if let Some(task) = self.tasks[task_id].take() {
            if task.kernel_stack != 0 {
                let stack_base = task.kernel_stack - KERNEL_STACK_SIZE;
                unsafe {
                    crate::kernel::heap::kfree(stack_base as *mut u8);
                }
            }
        }
    }

    /// Wake up a task
    pub fn wake_task(&mut self, task_id: usize) {
        let _guard = IrqGuard::disable();
        if let Some(ref mut task) = self.get_task_mut(task_id) {
            if task.state == TaskState::Blocked {
                task.state = TaskState::Ready;
            }
        }
    }
}

/// Global scheduler
///
/// # Safety
///
/// All access to this scheduler must be inside a critical section.
/// On UP, `IrqGuard` (cli/sti) provides sufficient protection against
/// interrupt re-entrancy. On SMP, `SCHEDULER_LOCK` must be held in
/// addition to (or instead of) `IrqGuard`.
pub static mut SCHEDULER: Scheduler = Scheduler::new();

/// Atomic flag set when new tasks are spawned so AP cores can wake from idle
/// and attempt to steal work. The AP idle loop polls this flag (Acquire ordering)
/// before falling back to HLT.
pub static NEW_TASK_FLAG: AtomicBool = AtomicBool::new(false);

/// Spinlock protecting the global SCHEDULER from concurrent access by AP cores.
/// The BSP side uses IrqGuard (cli/sti) which is sufficient for UP but not for SMP.
/// AP work-stealing paths acquire this lock before reading/writing the task array.
///
/// Lock ordering: if both this lock AND IrqGuard are needed, acquire IrqGuard first.
pub static SCHEDULER_LOCK: crate::kernel::spinlock::SpinlockIrqSafe =
    crate::kernel::spinlock::SpinlockIrqSafe::new();

/// Returns true if there exists any task with state Ready (available for stealing).
///
/// This is a non-locking peek — callers should acquire `SCHEDULER_LOCK` before
/// acting on the result in an SMP context.
pub fn has_ready_task() -> bool {
    unsafe {
        let s = &SCHEDULER;
        for i in 0..s.task_count {
            if let Some(ref task) = s.tasks[i] {
                if task.state == TaskState::Ready {
                    return true;
                }
            }
        }
    }
    false
}

/// Find the next task in state `Ready`, atomically claim it for the calling CPU
/// by transitioning its state to `Running`, and return its task index.
///
/// Returns `None` if no ready task exists.
///
/// # Safety
///
/// Callers must hold `SCHEDULER_LOCK` (or otherwise guarantee exclusive access
/// to the scheduler) when calling this function.
pub fn take_next_ready_task() -> Option<usize> {
    unsafe {
        let s = &mut SCHEDULER;
        for i in 0..s.task_count {
            if let Some(ref mut task) = s.tasks[i] {
                if task.state == TaskState::Ready {
                    task.state = TaskState::Running;
                    return Some(i);
                }
            }
        }
    }
    None
}

/// Spin-wait hint — yields the CPU pipeline to improve performance and reduce
/// power consumption on hyper-threaded CPUs during tight polling loops.
#[inline(always)]
pub fn pause() {
    unsafe { core::arch::asm!("pause", options(nostack, preserves_flags)); }
}

/// Guard that disables interrupts on creation and re-enables on drop.
/// Use this to protect critical sections that modify shared state
/// (scheduler, process table, file descriptors) from being interrupted.
pub struct IrqGuard {
    was_enabled: bool,
}

impl IrqGuard {
    /// Disable interrupts and return a guard. Interrupts are restored when dropped.
    pub fn disable() -> Self {
        let was_enabled: u64;
        unsafe {
            core::arch::asm!(
                "pushfq; pop {0}",
                out(reg) was_enabled,
                options(nostack)
            );
            core::arch::asm!("cli");
        }
        IrqGuard {
            was_enabled: (was_enabled & 0x200) != 0,
        }
    }
}

impl Drop for IrqGuard {
    fn drop(&mut self) {
        if self.was_enabled {
            unsafe { core::arch::asm!("sti"); }
        }
    }
}

// Make IrqGuard reusable across modules
pub use IrqGuard as CriticalSection;

/// External context switch function
extern "C" {
    fn context_switch(old: *mut TaskContext, new: *const TaskContext, new_cr3: usize);
    fn switch_to_user(user_stack: usize, user_entry: usize);
}

/// Initialize the scheduler
pub fn init() {
    use crate::kernel::io::early_print;
    early_print("[OK] Scheduler initialized\n");
}

#[no_mangle]
pub extern "C" fn ap_idle_task_entry() -> ! {
    unsafe {
        let cpu = crate::kernel::percpu::my_cpu();
        cpu.is_idle = true;
    }
    loop {
        // Poll for tasks spawned by BSP — Acquire pairs with Release in spawn_kernel/spawn_user
        if NEW_TASK_FLAG.load(Ordering::Acquire) {
            // Scope the lock to just take_next_ready_task (which sets task to Running).
            // Release before context_switch — context_switch uses options(noreturn) so
            // a guard held across it would never be dropped.
            let stolen = {
                let _lock = SCHEDULER_LOCK.lock();
                take_next_ready_task()
            };
            if let Some(task_id) = stolen {
                unsafe {
                    let cpu = crate::kernel::percpu::my_cpu();
                    cpu.current_task = task_id;
                    // Mark task Running (take_next_ready_task already did this,
                    // but the lock was dropped — re-set to guarantee state).
                    if let Some(task) = SCHEDULER.get_task_mut(task_id) {
                        task.state = TaskState::Running;
                    }
                    CURRENT_IS_KERNEL = true;
                    CURRENT_KSTACK = SCHEDULER.tasks[task_id].as_ref().unwrap().kernel_stack;
                    let cr3_val = SCHEDULER.tasks[task_id].as_ref().unwrap().cr3;
                    let ctx = &SCHEDULER.tasks[task_id].as_ref().unwrap().context as *const TaskContext;

                    // Dummy save area — the idle task never resumes via this path,
                    // but context_switch requires a valid writable buffer for fxsave.
                    let mut _save: core::mem::MaybeUninit<TaskContext> =
                        core::mem::MaybeUninit::uninit();
                    context_switch(
                        _save.as_mut_ptr(),
                        ctx,
                        cr3_val,
                    );
                }
            }
        }
        pause();
        unsafe { core::arch::asm!("hlt"); }
    }
}

pub fn spawn_idle_task() -> Option<usize> {
    unsafe { SCHEDULER.spawn_kernel(ap_idle_task_entry as *const () as usize) }
}

pub fn init_ap_idle_tasks() {
    let cpu_count = crate::kernel::smp::cpu_count();
    for cpu_id in 1..cpu_count {
        if let Some(task_id) = spawn_idle_task() {
            if let Some(percpu) = crate::kernel::percpu::cpu_by_id(cpu_id as u32) {
                percpu.idle_task = task_id;
                percpu.current_task = task_id;
                unsafe {
                    if let Some(task) = SCHEDULER.get_task_mut(task_id) {
                        task.state = TaskState::Running;
                    }
                }
            }
        }
    }
}
