# Ring 3 Fix Plan — 2026-07-03

## Root Cause
`enter_user_mode()` is `-> !` (never returns). Ring 3 shell loops forever. Kernel loses control.

## Fix: Spawn ring3 as a scheduler task
Instead of calling `enter_user_mode` directly in the shell match arm, create a kernel task that calls it. The timer IRQ preempts the ring 3 task and switches to the kernel shell task.

### Files to modify:
1. `src/kernel/scheduler.rs` — spawn kernel task that calls enter_user_mode
2. `src/userspace/ring3.rs` — change ring3_shell_entry to spawn task
3. `src/userspace/shell.rs` — ring3 command calls task spawner instead of enter_user_mode directly

### Implementation:
```rust
// In ring3.rs - ring3_shell_entry becomes a task entry point
pub fn ring3_task_entry() {
    unsafe { launch_ring3_shell(); }
}

// In shell.rs - ring3 command spawns the task
"ring3" => {
    self.println("Launching ring 3 shell as task...");
    unsafe {
        let entry = ring3_task_entry as usize;
        crate::kernel::scheduler::SCHEDULER.spawn_kernel(entry);
    }
}
```

### Key insight
When the kernel task calls `enter_user_mode` (which does iretq to ring 3), the task never returns. But the timer IRQ still fires, saves the ring 3 context via TSS.RSP0, runs the timer handler, and the scheduler can switch to the kernel shell task. This requires the TSS to point to a valid kernel stack.

## Also needed:
- Verify TSS.RSP0 is set correctly for the ring 3 task
- The kernel shell task needs to be the "idle" task that runs when no other task is ready
