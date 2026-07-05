//! Task and Scheduler

/// Maximum number of tasks
const MAX_TASKS: usize = 256;

/// Maximum kernel stack size (8KB)
const KERNEL_STACK_SIZE: usize = 0x4000;

/// Maximum user stack size (8KB)
const USER_STACK_SIZE: usize = 0x2000;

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
#[repr(C)]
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
    /// Stack (low→high): [rbp, rax, rbx, rcx, rdx, rdi, rsi, r8, r9, r10, r11, r12, r13, r14, r15, entry]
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
            (ptr as usize) + KERNEL_STACK_SIZE // top of allocated block (stack grows down)
        };
        let user_stack = stack_top;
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
pub static mut CURRENT_KSTACK: usize = 0;
/// Whether the current task is a kernel task (for context_switch ring transition).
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

        self.tasks[id] = Task::new_kernel(id, entry, KERNEL_STACK_SIZE);
        self.task_count += 1;

        Some(id)
    }

    /// Add a new user task
    pub fn spawn_user(&mut self, entry: usize, stack_top: usize, cr3_val: usize, pid: u32) -> Option<usize> {
        let id = self.task_count;
        if id >= MAX_TASKS {
            return None;
        }

        self.tasks[id] = Task::new_user(id, entry, stack_top, cr3_val, pid);
        self.task_count += 1;

        Some(id)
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

        // Simple round-robin: move to next ready task
        let mut checked = 0;
        while checked < self.task_count {
            self.current_task = (self.current_task + 1) % MAX_TASKS;

            if let Some(ref task) = self.tasks[self.current_task] {
                if task.state == TaskState::Ready || task.state == TaskState::Running {
                    return;
                }
            }
            checked += 1;
        }
    }

    /// Yield to scheduler
    pub fn yield_now(&mut self) {
        // Get raw pointer to current task context (before any self mutation)
        let old_ctx: *mut TaskContext;
        {
            let current = self.current_mut();
            if current.is_none() {
                // Diagnostic: why did yield_now bail early?
                unsafe {
                    let slot = (0x502030 as *mut u64);
                    *slot = 0xDEAD_BEEF_0001; // code 1: current is None
                }
                return;
            }
            let current = current.unwrap();
            current.state = TaskState::Ready;
            old_ctx = &mut current.context as *mut TaskContext;
        }

        // Schedule next task
        self.schedule();

        // Get raw pointer to next task context and CR3
        let new_ctx: *const TaskContext;
        let new_cr3: usize;
        let new_kernel_stack: usize;
        let new_is_kernel: bool;
        {
            let next = self.current_mut();
            if next.is_none() {
                return;
            }
            let next = next.unwrap();
            next.state = TaskState::Running;
            new_ctx = &next.context as *const TaskContext;
            new_cr3 = next.cr3;
            new_kernel_stack = next.kernel_stack;
            new_is_kernel = next.is_kernel;
        }

        // Update TSS RSP0 so ring-3 interrupts land on the correct task stack
        unsafe {
            crate::arch::tss::update_rsp0(new_kernel_stack as u64);
            CURRENT_KSTACK = new_kernel_stack;
            CURRENT_IS_KERNEL = new_is_kernel;
            // Diagnostic: confirm we're about to context_switch
            core::ptr::write_volatile(0x502030 as *mut u64, 0xDEAD_BEEF_0002);
            context_switch(old_ctx, new_ctx, new_cr3);
        }
    }

    /// Block current task
    pub fn block_current(&mut self) {
        if let Some(ref mut task) = self.current_mut() {
            task.state = TaskState::Blocked;
        }
        self.schedule();
    }

    /// Terminate current task
    pub fn terminate_current(&mut self) {
        if let Some(ref mut task) = self.current_mut() {
            task.state = TaskState::Terminated;
        }
    }

    /// Wake up a task
    pub fn wake_task(&mut self, task_id: usize) {
        if let Some(ref mut task) = self.get_task_mut(task_id) {
            if task.state == TaskState::Blocked {
                task.state = TaskState::Ready;
            }
        }
    }
}

/// Global scheduler
pub static mut SCHEDULER: Scheduler = Scheduler::new();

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
