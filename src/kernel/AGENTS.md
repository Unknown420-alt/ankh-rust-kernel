# Kernel Subsystems

**Location:** `src/kernel/`

## OVERVIEW

Core OS subsystems - capability security, process management, VFS, scheduler, ELF loading.

## MODULES

| Module | Purpose |
|--------|---------|
| capability.rs | Capability-based security model |
| ipc.rs | Inter-process communication |
| paging.rs | Virtual memory management |
| scheduler.rs | Process scheduling, user task switching |
| syscall.rs | System call handler, do_execve |
| vfs.rs | Virtual File System layer |
| elf.rs | ELF binary loader |
| ramfs.rs | RAM filesystem |
| process.rs | Process management structures |
| net.rs | Network stack |
| disk.rs | ATA disk driver |

## KEY FUNCTIONS

| Function | Location | Purpose |
|---------|----------|---------|
| do_execve | syscall.rs:588 | Load ELF, enter user mode |
| spawn_user | scheduler.rs | Create user process |
| enter_user_mode | context.rs:231 | Transition to ring 3 |

## RAMFS

Embedded via `include_bytes!()` in `ramfs.rs`:
- `bin/user_test` - test ELF binary

## GOTCHAS

- ELF loading expects PT_LOAD segments at vaddr >= 0x400000
- User mode entry via iretq with CS=0x1B, SS=0x23
