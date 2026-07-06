# Process Management & Multitasking Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use compose:subagent (recommended) or compose:execute to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add proper process lifecycle (fork/exec/wait/exit with cleanup), per-process isolation, COW fork, and FPU state preservation.

**Architecture:** Three phases that each produce a working kernel: (1) unified cleanup + event-driven wait, (2) COW fork with per-process fd tables, (3) FPU/SSE context switch. Each phase builds on the prior one.

**Tech Stack:** Rust no_std, x86_64 assembly (inline asm), QEMU for testing.

## Global Constraints

- `#![no_std]` only — entire codebase uses `#![no_std]`
- Entry point: `kernel_main()` not `main()`
- Target: `x86_64-unknown-none` (bare-metal)
- No heap allocations beyond existing `kmalloc`/`kfree`
- Max 256 tasks, max 256 processes (existing limits)
- Build: `rustup run nightly cargo build --release --target x86_64-unknown-none`
- Binary: `D:\kerneltest1\target\x86_64-unknown-none\release\ankh`
- Must pass existing 16/16 validation after each phase

---

## Phase 1: Unified Cleanup + Event-Driven Wait

### Task 1: Add task_id to Process struct

**Files:**
- Modify: `src/kernel/process.rs:48-76`

**Changes:** Add `pub task_id: i32` field to `Process` struct (default -1). Add `pub children: [u32; 32]` and `pub child_count: u8` fields to track children for reparenting.

```rust
// In Process struct, add after pml4_phys:
pub task_id: i32,            // Scheduler task ID (-1 = no task)
pub children: [u32; 32],     // Child PIDs for reparenting
pub child_count: u8,         // Number of children
```

Update `Process::new()` to initialize `task_id: -1, children: [0; 32], child_count: 0`.

Update `create_process()` to set `ppid` from `CURRENT_PID`.

- [ ] Add fields to Process struct
- [ ] Update Process::new() defaults
- [ ] Update create_process() to set ppid
- [ ] Build: `rustup run nightly cargo build --release --target x86_64-unknown-none`
- [ ] Commit: "Phase 1: add task_id and child tracking to Process"

### Task 2: Proper process exit with full cleanup

**Files:**
- Modify: `src/kernel/syscall.rs:1106-1133` (do_exit)
- Modify: `src/kernel/process.rs` (cleanup_process)

**Changes:**

In `cleanup_process()`, add:
1. Reparent all children to PID 1 (init)
2. Free kernel stack via `kfree`
3. Close all open file descriptors

In `do_exit()`:
1. After setting zombie, call `cleanup_process(pid)` before yielding
2. Remove the HLT loop — just yield and let scheduler pick next task

```rust
pub fn cleanup_process(pid: u32) {
    // 1. Reparent children to init (PID 1)
    unsafe {
        for i in 0..MAX_PROCESSES {
            if let Some(ref mut child) = PROCESSES[i] {
                if child.ppid == pid && child.state != ProcessState::Zombie {
                    child.ppid = 1;
                }
            }
        }
    }
    // 2. Free per-process page tables
    if let Some(p) = get_process(pid) {
        if p.pml4_phys != 0 {
            unsafe { crate::kernel::paging::destroy_process_pml4(p.pml4_phys); }
        }
    }
    // 3. Free kernel stack via scheduler task
    // 4. Close open file descriptors
}
```

In `do_exit()`:
```rust
pub fn do_exit(code: i32) -> ! {
    unsafe {
        let cur_pid = crate::kernel::process::CURRENT_PID.load(Ordering::Relaxed);
        // Set exit code + zombie
        if let Some(p) = get_process_mut(cur_pid) {
            p.exit_code = code;
            p.state = ProcessState::Zombie;
        }
        // Wake parent if sleeping
        if let Some(p) = get_process(cur_pid) {
            let ppid = p.ppid;
            if let Some(parent) = get_process_mut(ppid) {
                if parent.state == ProcessState::Sleeping {
                    parent.state = ProcessState::Running;
                }
            }
        }
        // Cleanup resources
        cleanup_process(cur_pid);
        // Terminate scheduler task + yield
        crate::kernel::scheduler::SCHEDULER.terminate_current();
        crate::kernel::scheduler::SCHEDULER.yield_now();
    }
    loop { unsafe { core::arch::asm!("hlt"); } }
}
```

- [ ] Rewrite cleanup_process with reparenting + kfree + fd close
- [ ] Rewrite do_exit with proper cleanup sequence
- [ ] Build and verify
- [ ] Commit: "Phase 1: proper process exit with cleanup and reparenting"

### Task 3: Event-driven wait4 (replace busy-poll)

**Files:**
- Modify: `src/kernel/syscall.rs:1137-1180` (do_wait4)

**Changes:** Remove the static WAIT_COUNT busy-poll. Instead:
1. Scan for zombie children
2. If found, reap and return
3. If not found, block the current task via `scheduler.block_current()`
4. The `do_exit` wakes the parent by calling `scheduler.wake_task(parent_task_id)`
5. After waking, re-scan for zombies

```rust
pub fn do_wait4(pid: isize, status_ptr: *mut i32, _options: usize) -> isize {
    let cur_pid = crate::kernel::process::CURRENT_PID.load(Ordering::Relaxed);
    loop {
        // Scan for zombie children
        unsafe {
            for i in 0..MAX_PROCESSES {
                if let Some(ref p) = PROCESSES[i] {
                    let is_child = p.ppid == cur_pid && (pid == -1 || p.pid as isize == pid);
                    if is_child && p.state == ProcessState::Zombie {
                        let child_pid = p.pid;
                        let exit = p.exit_code;
                        PROCESSES[i] = None;
                        if !status_ptr.is_null() { *status_ptr = exit; }
                        return child_pid as isize;
                    }
                }
            }
        }
        // No zombies — block and yield
        unsafe {
            crate::kernel::scheduler::SCHEDULER.block_current();
        }
    }
}
```

Update `do_exit` to wake parent's task:
```rust
// After cleanup_process, wake parent's scheduler task
if let Some(p) = get_process(cur_pid) {
    let ppid = p.ppid;
    if let Some(parent) = get_process(ppid) {
        if parent.task_id >= 0 {
            crate::kernel::scheduler::SCHEDULER.wake_task(parent.task_id as usize);
        }
    }
}
```

- [ ] Rewrite do_wait4 as event-driven
- [ ] Update do_exit to wake parent task via task_id
- [ ] Build and verify
- [ ] Commit: "Phase 1: event-driven wait4 replacing busy-poll"

### Task 4: Wire task_id during process creation

**Files:**
- Modify: `src/kernel/scheduler.rs` (spawn_user)
- Modify: `src/kernel/syscall.rs` (do_execve)

In `spawn_user()`, after creating the task, set `process.task_id = task.id as i32`.
In `do_execve()`, after creating the process, update `process.task_id` with the scheduler task ID.

- [ ] Update spawn_user to set process.task_id
- [ ] Update do_execve to set process.task_id
- [ ] Build and verify all 16 tests pass
- [ ] Commit: "Phase 1: wire task_id during process creation"

---

## Phase 2: Per-Process FD Table + COW Fork

### Task 5: Per-process file descriptor table

**Files:**
- Create: `src/kernel/fd_table.rs`
- Modify: `src/kernel/syscall.rs` (do_open, do_close, do_read, do_write, do_execve)
- Modify: `src/lib.rs` (add `mod fd_table`)

Create a per-process fd table struct:
```rust
pub struct FdTable {
    pub fds: [Option<FileDesc>; MAX_FDS],
}

pub struct FileDesc {
    pub inode: u32,
    pub offset: u64,
    pub flags: u32,
    pub is_tty: bool,
    pub is_pipe: bool,
    pub pipe_read: usize,
    pub pipe_write: usize,
}

pub const MAX_FDS: usize = 32;

impl FdTable {
    pub const fn new() -> Self { ... }
    pub fn dup(&self) -> Self { ... }  // Deep copy for fork
    pub fn close_all(&mut self) { ... }
}
```

Replace the global `OPEN_FILES` with per-process lookup via `CURRENT_PID → Process → fd_table`.

- [ ] Create fd_table.rs with FdTable struct
- [ ] Add FdTable field to Process struct
- [ ] Update do_open/do_close/do_read/do_write to use per-process fd table
- [ ] Add dup() method for fork
- [ ] Build and verify
- [ ] Commit: "Phase 2: per-process file descriptor table"

### Task 6: COW page table duplication for fork

**Files:**
- Modify: `src/kernel/paging.rs` (add cow functions)
- Modify: `src/kernel/syscall.rs` (add do_fork)
- Modify: `src/kernel/syscall.rs:1187` (wire SYS_FORK)

Add COW support to paging:
```rust
/// Duplicate page tables with COW marks (bit 62 of each PTE = COW flag)
pub unsafe fn cow_duplicate_pml4(src_pml4: usize) -> Option<usize> { ... }

/// Handle COW fault: allocate new page, copy contents, update PTE
pub unsafe fn cow_handle_fault(fault_addr: usize, pml4: usize) -> bool { ... }
```

Update the page fault handler (`src/arch/idt.rs` page fault ISR) to check for COW faults:
```rust
// In page fault handler, after lazy alloc check:
if error_code & 1 != 0 {  // Present bit set = COW fault
    if crate::kernel::paging::cow_handle_fault(fault_addr, cr3) {
        return;  // COW fault handled
    }
}
```

Implement `do_fork`:
```rust
pub fn do_fork() -> isize {
    let cur_pid = CURRENT_PID.load(Ordering::Relaxed);
    // 1. Create new process with ppid = cur_pid
    // 2. Duplicate fd table
    // 3. Duplicate page tables with COW (cow_duplicate_pml4)
    // 4. Copy kernel stack to new kernel stack
    // 5. Create scheduler task pointing to new context
    // 6. Set child return value to 0, parent return value to child_pid
    // 7. Register child in parent's children array
    // Return child PID to parent
}
```

Wire in syscall_handler:
```rust
SYS_FORK => do_fork(),
```

- [ ] Add cow_duplicate_pml4 to paging.rs
- [ ] Add cow_handle_fault to paging.rs
- [ ] Update page fault ISR for COW
- [ ] Implement do_fork
- [ ] Wire SYS_FORK in syscall_handler
- [ ] Build and verify
- [ ] Commit: "Phase 2: COW fork with page table duplication"

### Task 7: Fork test in ring 3 shell

**Files:**
- Modify: `src/arch/boot/user_shell.S`

Add a `fork` command to the ring 3 shell:
```asm
.Lnot_exit:
    # Check "fork" command
    cmp rbx, 4
    jne .Lnot_fork
    cmp dword ptr [rip + line_buf], 0x6B726F66   # "fork"
    jne .Lnot_fork
    mov rax, 57       # SYS_FORK
    syscall
    # rax = child_pid (or 0 in child)
    test rax, rax
    jz .Lchild        # child jumps here
    # Parent: print "forked: pid=N"
    ...
    jmp .Lloop
.Lchild:
    # Child: print "child running"
    ...
    jmp .Lloop
```

- [ ] Add fork command to user_shell.S
- [ ] Build and test: ring3 → fork → verify both parent and child output
- [ ] Commit: "Phase 2: fork test in ring 3 shell"

---

## Phase 3: FPU/SSE State Preservation

### Task 8: Add FPU state to TaskContext

**Files:**
- Modify: `src/kernel/scheduler.rs:22-43` (TaskContext)

Add FPU state storage to TaskContext:
```rust
pub struct TaskContext {
    // ... existing 18 GP registers ...
    /// 512 bytes for FXSAVE format (XMM0-15, MXCSR, FCW, etc.)
    pub fpu_state: [u8; 512],
}
```

Update `TaskContext::new()` to zero-initialize fpu_state and set MXCSR to default (0x1F80) at offset 24 in the FXSAVE area.

- [ ] Add fpu_state field to TaskContext
- [ ] Update TaskContext::new() to initialize MXCSR default
- [ ] Update frame_size calculation in new() (no change needed — fpu_state is separate from stack frame)
- [ ] Build and verify
- [ ] Commit: "Phase 3: add FPU state buffer to TaskContext"

### Task 9: Save/restore FPU in context_switch

**Files:**
- Modify: `src/arch/context.rs:259-333` (context_switch)

Add FXSAVE/FXRSTOR around the existing register save/restore:
```rust
pub unsafe extern "C" fn context_switch(
    old_context: *mut TaskContext,
    new_context: *const TaskContext,
    new_cr3: usize,
) {
    let is_user = !crate::kernel::scheduler::CURRENT_IS_KERNEL;
    // Pointer to fpu_state in old_context
    let old_fpu = (old_context as *const u8)
        .add(core::mem::offset_of!(TaskContext, fpu_state)) as *mut u8;
    let new_fpu = (new_context as *const u8)
        .add(core::mem::offset_of!(TaskContext, fpu_state)) as *const u8;

    core::arch::asm!(
        // Save FPU state BEFORE GP registers (FXSAVE is non-destructive)
        "fxsave [{old_fpu}]",

        // ... existing push/save/switch/cr3/pop sequence ...

        // Restore FPU state AFTER GP registers
        "fxrstor [{new_fpu}]",

        // ... existing sysretq/ret ...

        old_fpu = in(reg) old_fpu,
        new_fpu = in(reg) new_fpu,
        // ... existing constraints ...
    );
}
```

- [ ] Add FXSAVE/FXRSTOR to context_switch inline asm
- [ ] Build and verify
- [ ] Commit: "Phase 3: FXSAVE/FXRSTOR in context_switch"

### Task 10: Enable FPU with CR4.OSFXSR

**Files:**
- Modify: `src/arch/cpu.rs` (ensure FPU/SSE enabled at boot)

Verify CR4.OSFXSR (bit 9) and CR4.OSXMMEXCPT (bit 10) are set. If not, add:
```rust
// Enable FPU/SSE
let mut cr4: u64;
core::arch::asm!("mov {}, cr4", out(reg) cr4);
cr4 |= (1 << 9) | (1 << 10);  // OSFXSR + OSXMMEXCPT
core::arch::asm!("mov cr4, {}", in(reg) cr4);
// Enable x87 FPU
core::arch::asm!("fninit");
```

- [ ] Verify/add CR4.FPU/SSE enable
- [ ] Build and verify
- [ ] Commit: "Phase 3: enable FPU/SSE in CR4"

### Task 11: Full validation

- [ ] Run full 16-test validation suite
- [ ] Test fork + wait from ring 3 shell
- [ ] Verify no crashes, no hangs, kernel shell responsive
- [ ] Commit: "Phase 3: full process management validation"

---

## Summary

| Phase | Tasks | What it delivers |
|-------|-------|-----------------|
| 1 | Tasks 1-4 | Proper exit/wait, event-driven scheduling, cleanup |
| 2 | Tasks 5-7 | Per-process fd tables, COW fork, fork test |
| 3 | Tasks 8-11 | FPU/SSE state preservation, full validation |
