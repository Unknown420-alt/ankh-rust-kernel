# ANKH Kernel Completion Plan

## TL;DR

> **Objective**: Complete the ANKH bare-metal OS kernel to have a fully functional kernel with working boot, user mode execution, shell commands, and file system.

> **Current State**: 
> - Boot/Serial/VGA/Keyboard: ✅ Working
> - Heap: ⚠️ Basic (no OOM handling)
> - Paging: ⚠️ Partial (no page faults)
> - Process/Scheduler: ⚠️ Stub (no user mode)
> - VFS: ⚠️ Stub (not wired to syscalls)
> - Shell: ⚠️ Partial (most commands broken)
> - Disk: ⚠️ Implemented but not integrated
> - IPC: ⚠️ Pipes work but not used

> **Estimated Effort**: XL (large project)
> **Parallel Execution**: YES - 4 waves
> **Critical Path**: Wave 1 → Wave 2 → Wave 3 → Wave 4

---

## Context

### Previous Work
- Phase 1: Basic kernel infrastructure (boot, GDT, IDT, paging)
- Phase 2: User mode foundation (user segments, enter_user_mode, do_execve)
- Current: Kernel compiles but many subsystems are stubs or partially implemented

### Gap Analysis Summary
| Subsystem | Status | Gap |
|-----------|--------|-----|
| Boot/Serial | ✅ Complete | Working |
| VGA | ✅ Complete | Working |
| Keyboard | ✅ Complete | Working |
| Heap | ⚠️ Basic | OOM handling, expansion |
| Paging | ⚠️ Partial | Page faults, per-process tables |
| Process | ⚠️ Partial | No user mode switch |
| Scheduler | ⚠️ Stub | No round-robin |
| VFS | ⚠️ Stub | No syscalls wired |
| RAMFS | ⚠️ Partial | Not accessible via shell |
| Disk | ⚠️ Implemented | Not integrated |
| IPC/Pipes | ✅ Working | Not used by shell |

---

## Work Objectives

### Core Objective
Create a fully functional ANKH kernel that:
1. Boots and shows serial debug output
2. Executes user programs in ring 3
3. Provides working shell commands
4. Has accessible file system (RAMFS)

### Must Have
- [ ] Serial output visible on boot (already works)
- [ ] User mode programs execute in ring 3
- [ ] Working shell: ls, cd, cat, mkdir, touch, echo
- [ ] VFS integrated with syscalls (open/read/write)
- [ ] Process scheduler with preemption
- [ ] File descriptor table

### Must NOT Have
- [ ] Break floppy boot (keep PVH + floppy compatible)
- [ ] Change kernel load address (0x100000)
- [ ] Remove pure capability security model
- [ ] Add UID/GID (stay with capability-based)

---

## Execution Strategy

### Wave Structure

```
Wave 1 (Foundation - syscall infrastructure):
├── Task 1: Wire VFS to syscalls (open, read, write, close)
├── Task 2: Implement file descriptor table
├── Task 3: Add path resolution (absolute paths)
└── Task 4: Fix shell ls command (real directory listing)

Wave 2 (User Mode Execution):
├── Task 5: Implement actual user mode transition in do_execve
├── Task 6: Add fork() / clone() system call
├── Task 7: Connect scheduler to timer interrupt (preemption)
├── Task 8: Fix shell exec/run command (真正切换到用户模式)
└── Task 9: Test user_test.elf execution

Wave 3 (Shell & Filesystem):
├── Task 10: Fix shell cd command (change cwd)
├── Task 11: Fix shell mkdir/touch commands (create files)
├── Task 12: Fix shell cat command (read files)
├── Task 13: Implement shell pipe (|) operator
└── Task 14: Add process management (ps, kill commands)

Wave 4 (Polish & Integration):
├── Task 15: Improve heap allocator (OOM handling)
├── Task 16: Add per-process page tables
├── Task 17: Integrate disk driver with VFS
├── Task 18: Add signal handling infrastructure
└── Task 19: System integration testing
```

---

## Verification Strategy

### Test Decision
- **Infrastructure exists**: NO (bare-metal kernel)
- **Automated tests**: NO
- **Verification**: Manual QEMU testing + code analysis

### QA Policy
Every task verification via:
- Code analysis (read the implementation)
- Build verification (cargo build --release)
- QEMU boot test when available

---

## TODOs

### Wave 1: Syscall Infrastructure

- [ ] 1. Wire VFS to syscalls (open, read, write, close)

  **What to do**:
  - Add syscall handlers in `kernel/syscall.rs`:
    - `sys_open(path, flags, mode)` - returns fd
    - `sys_read(fd, buf, count)` - returns bytes read
    - `sys_write(fd, buf, count)` - returns bytes written
    - `sys_close(fd)` - returns 0
  - Wire these to the VFS layer
  - Implement file descriptor table in `kernel/process.rs`

  **References**:
  - `src/kernel/syscall.rs` - existing syscall infrastructure
  - `src/kernel/vfs.rs` - VFS layer
  - `src/kernel/process.rs` - add fd table here

  **Acceptance Criteria**:
  - [ ] `cargo build --release` succeeds
  - [ ] open/read/write/close syscalls added
  - [ ] fd table per-process

- [ ] 2. Implement file descriptor table

  **What to do**:
  - Add `fd_table: [Option<Arc<dyn File>>; 64]` to Process struct
  - Implement `fd_alloc()` and `fd_free()`
  - Wire to syscalls

  **References**:
  - `src/kernel/process.rs` - Process struct

  **Acceptance Criteria**:
  - [ ] Process can hold file descriptors
  - [ ] fd table tracks open files

- [ ] 3. Add path resolution (absolute paths)

  **What to do**:
  - Implement `path_lookup(path: &str)` in VFS
  - Support `/bin/file`, `/etc/file`, etc.
  - Return INode for file operations

  **References**:
  - `src/kernel/vfs.rs`

  **Acceptance Criteria**:
  - [ ] Absolute paths resolve to INodes
  - [ ] Works with RAMFS

- [ ] 4. Fix shell ls command

  **What to do**:
  - Replace hardcoded output with real VFS directory listing
  - Call RAMFS `read_dir()` method
  - Print file names with basic info (size if available)

  **References**:
  - `src/userspace/shell.rs` - ls command
  - `src/kernel/ramfs.rs` - directory reading

  **Acceptance Criteria**:
  - [ ] `ls` shows real files from RAMFS
  - [ ] Shows /bin, /etc, /home contents

---

### Wave 2: User Mode Execution

- [ ] 5. Implement actual user mode transition in do_execve

  **What to do**:
  - Load ELF into user memory (0x400000)
  - Set up user stack (below 0x400000)
  - Actually call `enter_user_mode()` with new context
  - Return to kernel only on exit/信号

  **References**:
  - `src/kernel/syscall.rs:588` - do_execve
  - `src/arch/context.rs:231` - enter_user_mode

  **Acceptance Criteria**:
  - [ ] User program runs in ring 3
  - [ ] Returns to kernel on completion

- [ ] 6. Add fork() / clone() system call

  **What to do**:
  - Implement `sys_fork()` - copy process context
  - Copy page table entries for user memory
  - Duplicate fd table (reference count)
  - Return PID to parent, 0 to child

  **References**:
  - `src/kernel/process.rs`
  - `src/kernel/scheduler.rs`

  **Acceptance Criteria**:
  - [ ] fork() creates new process
  - [ ] Child has copied memory

- [ ] 7. Connect scheduler to timer interrupt

  **What to do**:
  - Set up PIT (Programmable Interval Timer) or HPET interrupt
  - On tick: save current process context
  - Select next process (round-robin)
  - Restore next process context
  - Enable context switching

  **References**:
  - `src/arch/isr.rs` - interrupt handlers
  - `src/kernel/scheduler.rs`

  **Acceptance Criteria**:
  - [ ] Timer interrupt fires
  - [ ] Scheduler switches between processes

- [ ] 8. Fix shell exec/run command

  **What to do**:
  - Make exec actually switch to user mode
  - Wait for user program to complete
  - Print output to VGA/serial

  **References**:
  - `src/userspace/shell.rs` - exec/run

  **Acceptance Criteria**:
  - [ ] `exec /bin/user_test` runs in user mode
  - [ ] Prints "Hello from user mode!"

- [ ] 9. Test user_test.elf execution

  **What to do**:
  - Load from RAMFS
  - Map into user space
  - Execute with proper segments
  - Capture any output

  **Acceptance Criteria**:
  - [ ] user_test runs successfully
  - [ ] Returns exit code 0

---

### Wave 3: Shell & Filesystem

- [ ] 10. Fix shell cd command

  **What to do**:
  - Store current working directory in process
  - cd changes process cwd
  - Resolve relative paths from cwd

  **References**:
  - `src/userspace/shell.rs`
  - `src/kernel/process.rs`

  **Acceptance Criteria**:
  - [ ] `cd /bin` changes to /bin
  - [ ] `pwd` shows new directory

- [ ] 11. Fix shell mkdir/touch commands

  **What to do**:
  - mkdir calls RAMFS `create_dir()`
  - touch calls RAMFS `create_file()`
  - Actually modify RAMFS structure

  **References**:
  - `src/kernel/ramfs.rs`
  - `src/userspace/shell.rs`

  **Acceptance Criteria**:
  - [ ] `mkdir /test` creates directory
  - [ ] `touch /test/file` creates file

- [ ] 12. Fix shell cat command

  **What to do**:
  - cat opens file via VFS
  - Reads content
  - Prints to VGA output

  **References**:
  - `src/userspace/shell.rs`
  - `src/kernel/vfs.rs`

  **Acceptance Criteria**:
  - [ ] `cat /etc/hostname` shows content

- [ ] 13. Implement shell pipe operator

  **What to do**:
  - Parse `cmd1 | cmd2` syntax
  - Create pipe IPC
  - Connect stdout of cmd1 to stdin of cmd2
  - Execute both processes

  **References**:
  - `src/kernel/ipc.rs` - pipe implementation

  **Acceptance Criteria**:
  - [ ] `echo hello | cat` works

- [ ] 14. Add process management commands

  **What to do**:
  - `ps` - list processes with status
  - `kill <pid>` - send signal to process
  - `exit` - terminate current process

  **References**:
  - `src/userspace/shell.rs`
  - `src/kernel/process.rs`

  **Acceptance Criteria**:
  - [ ] `ps` shows running processes
  - [ ] `kill` can terminate process

---

### Wave 4: Polish & Integration

- [ ] 15. Improve heap allocator

  **What to do**:
  - Add OOM handling (return error, don't halt)
  - Implement page-aligned allocations
  - Add slab allocator for common sizes
  - Support heap expansion

  **References**:
  - `src/kernel/heap.rs`

  **Acceptance Criteria**:
  - [ ] kmalloc returns null on OOM
  - [ ] No kernel panic on allocation failure

- [ ] 16. Add per-process page tables

  **What to do**:
  - Each process gets own PML4
  - Map kernel read-only into user space
  - User pages isolated per process
  - Switch CR3 on context switch

  **References**:
  - `src/kernel/paging.rs`
  - `src/kernel/process.rs`

  **Acceptance Criteria**:
  - [ ] Process A cannot read Process B's memory
  - [ ] Context switch changes CR3

- [ ] 17. Integrate disk driver with VFS

  **What to do**:
  - Register ATA driver as block device
  - Implement block device interface in VFS
  - Add mounting of disk partitions
  - Optionally: implement simple FATfs

  **References**:
  - `src/kernel/disk.rs`
  - `src/kernel/vfs.rs`

  **Acceptance Criteria**:
  - [ ] Can read sectors from disk
  - [ ] Optionally: mount disk as /disk

- [ ] 18. Add signal handling

  **What to do**:
  - Implement signal delivery
  - Add signal handler registration
  - Implement default actions (terminate, core, stop, continue)
  - Connect to shell kill command

  **References**:
  - `src/kernel/ipc.rs` - existing notification system

  **Acceptance Criteria**:
  - [ ] `kill -9 <pid>` terminates process
  - [ ] SIGINT (Ctrl+C) handled

- [ ] 19. System integration testing

  **What to do**:
  - Full boot test in QEMU
  - Verify serial output
  - Run through all shell commands
  - Test user program execution

  **Acceptance Criteria**:
  - [ ] Kernel boots to shell prompt
  - [ ] All basic commands work
  - [ ] User programs execute

---

## Final Verification

- [ ] F1. Boot test - Serial output visible
- [ ] F2. User mode - Programs run in ring 3
- [ ] F3. Shell - All basic commands functional
- [ ] F4. Filesystem - VFS/RAMFS accessible

---

## Commit Strategy

Each wave can be committed separately:
- `feat(syscall): wire VFS to syscalls`
- `feat(scheduler): add timer interrupt and preemption`
- `feat(shell): fix all basic commands`
- `feat(process): implement fork and exec`

---

## Success Criteria

### Verification Commands
```bash
# Build
cargo build --release

# Test in QEMU (when available)
qemu-system-x86_64 -cdrom ankh.iso -m 128 -serial stdio

# Expected outputs:
# - Serial: "ANKH Kernel v0.1.0 starting..."
# - Shell prompt: "ankh> "
# - ls: shows /bin /etc /home /root /tmp /var /dev /proc
# - exec /bin/user_test: runs in user mode
```

### Final Checklist
- [ ] Serial output on boot
- [ ] User mode execution works
- [ ] Shell commands functional (ls, cd, pwd, cat, mkdir, touch, echo)
- [ ] VFS accessible via syscalls
- [ ] Process scheduling works
- [ ] No regressions in existing functionality
