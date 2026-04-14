//! Task and Scheduler

/// Maximum number of tasks
const MAX_TASKS: usize = 256;

/// Maximum kernel stack size (8KB)
const KERNEL_STACK_SIZE: usize = 0x2000;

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
}

impl TaskContext {
    pub fn new(rip: usize, rsp: usize) -> Self {
        TaskContext {
            rax: 0,
            rbx: 0,
            rcx: 0,
            rdx: 0,
            rsi: 0,
            rdi: 0,
            rbp: 0,
            r8: 0,
            r9: 0,
            r10: 0,
            r11: 0,
            r12: 0,
            r13: 0,
            r14: 0,
            r15: 0,
            rip,
            rsp,
            rflags: 0x200, // Interrupt flag set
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
}

impl Task {
    pub fn new_kernel(id: usize, entry: usize, stack_size: usize) -> Self {
        let kernel_stack = stack_size;
        Task {
            id,
            state: TaskState::Ready,
            context: TaskContext::new(entry, kernel_stack),
            kernel_stack,
            user_stack: 0,
            priority: 1,
            is_kernel: true,
        }
    }

    pub fn new_user(id: usize, entry: usize, stack_top: usize) -> Self {
        let kernel_stack = stack_top;
        let user_stack = stack_top;
        Task {
            id,
            state: TaskState::Ready,
            context: TaskContext::new(entry, user_stack),
            kernel_stack,
            user_stack,
            priority: 1,
            is_kernel: false,
        }
    }
}

/// Simple round-robin scheduler
pub struct Scheduler {
    tasks: [Option<Task>; MAX_TASKS],
    current_task: usize,
    task_count: usize,
}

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

        self.tasks[id] = Some(Task::new_kernel(id, entry, KERNEL_STACK_SIZE));
        self.task_count += 1;

        Some(id)
    }

    /// Add a new user task
    pub fn spawn_user(&mut self, entry: usize, stack_top: usize) -> Option<usize> {
        let id = self.task_count;
        if id >= MAX_TASKS {
            return None;
        }

        self.tasks[id] = Some(Task::new_user(id, entry, stack_top));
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
        self.tasks[id].as_ref()
    }

    /// Get task by ID mutably
    pub fn get_task_mut(&mut self, id: usize) -> Option<&mut Task> {
        self.tasks[id].as_mut()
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
        if let Some(ref mut task) = self.current_mut() {
            task.state = TaskState::Ready;
        }
        self.schedule();
        if let Some(ref mut task) = self.current_mut() {
            task.state = TaskState::Running;
        }
    }

    /// Block current task
    pub fn block_current(&mut self) {
        if let Some(ref mut task) = self.current_mut() {
            task.state = TaskState::Blocked;
        }
        self.schedule();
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
    fn context_switch(old: *mut TaskContext, new: *const TaskContext);
    fn switch_to_user(user_stack: usize, user_entry: usize);
}

/// Switch to a new task
pub fn switch_to(new_task: &Task) {
    let current = unsafe { SCHEDULER.current_mut() };
    if let Some(curr) = current {
        if curr.state == TaskState::Running {
            curr.state = TaskState::Ready;
        }
    }

    // Note: In a full implementation, we'd save current context and switch
    // For now, we just update the state
    // unsafe {
    //     context_switch(&mut curr.context, &new_task.context);
    // }

    if let Some(ref mut task) = unsafe { SCHEDULER.current_mut() } {
        task.state = TaskState::Running;
    }
}

/// Initialize the scheduler
pub fn init() {
    use crate::kernel::io::early_print;
    early_print("[OK] Scheduler initialized\n");
}
