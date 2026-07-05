# ANKH Kernel — Status Report (2026-07-03)

## Executive Summary

ANKH is a bare-metal x86_64 OS kernel in Rust (no_std). It has 16 working features validated via automated testing, a fully interactive kernel shell, and ring 3 code execution that enters user mode successfully. The ring 3 interactive shell (help/echo/fork commands) does not yet work because the ring 3 scheduler task is never context-switched to by the timer IRQ.

---

## What Works (16/16 automated tests pass)

### Core Shell Commands
| Command | Status | Notes |
|---------|--------|-------|
| help | PASS | Shows 35+ commands |
| echo | PASS | Echoes text, supports `>` redirect |
| touch/cat | PASS | File create + read |
| ls | PASS | Lists ramfs contents |
| ps | PASS | Shows process table with PID, state, name |
| ifconfig | PASS | Shows network config (10.0.2.15) |
| cpu/mem/version | PASS | System info queries |

### AI Features (6 of 6)
| Feature | Status | Description |
|---------|--------|-------------|
| Neural Memory Scheduler | PASS | 32-unit RNN, 256-entry ring buffer, tier migration |
| Kernel Vector Search | PASS | 4096×128 dim i16 fixed-point SIMD |
| AI-Mediated Security | PASS | 13-node decision tree, reputation scoring |
| Intent-Based Syscalls | PASS | Natural language → syscall sequences |
| Self-Healing Kernel | PASS | CRC32 monitoring, health scoring |
| Semantic File System | PASS | Content hash embeddings, search |

### Infrastructure
| Component | Status | Notes |
|-----------|--------|-------|
| Timer Preemption | PASS | 100Hz, forced switch every 10 ticks |
| TCP Echo Server | PASS | End-to-end through SLIRP |
| Ring 3 Enter | PASS | iretq to 0x390000, VGA markers confirm execution |
| FPU/SSE State | PASS | FXSAVE/FXRSTOR in context_switch |
| Process Table | PASS | task_id, child tracking, cleanup, wait4 |
| Fork Syscall | PASS | do_fork() creates child, VGA test shows F→C+P |

---

## What's Broken

### Ring 3 Interactive Shell (BLOCKER)

**Symptom:** Typing `ring3` at the kernel shell creates a ring 3 task, but the task never executes. The kernel shell continues processing ALL serial input (including ring 3's). Ring 3 commands (`help`, `echo`, `fork`) never reach the ring 3 shell.

**Root Cause (identified this session):** The ring 3 scheduler task is created via `spawn_with_id()` but `context_switch` never switches to it. Two issues:

1. **CR3=0 bug (FIXED):** The ring3 task was created with `cr3: 0`. When `context_switch` loaded CR3=0, the CPU used wrong page tables, causing a GP fault at `iretq`. Fix: set `cr3: kernel_cr3` from `crate::arch::cpu::cr3()`.

2. **Scheduler context_switch never reaches ring3 task:** Despite CR3 fix, the forced `yield_now()` from `ring3_shell_entry` does not cause `ring3_task_entry` to execute. The `yield_now()` call context-switches, but the target task's initial stack frame (set by `TaskContext::new`) may be corrupted or the scheduler's round-robin logic skips the ring3 task slot. The `[RING3] Shell blob at 0x390000` diagnostic never prints.

**Evidence from testing:**
- Ring3 task IS created (log shows "[RING3] Task spawned")
- Ring3_task_entry NEVER runs (no "[RING3] Shell blob" in output, no VGA 'R' marker)
- Calling ring3_task_entry DIRECTLY works (VGA markers appear, shell runs), but blocks kernel shell because `enter_user_mode` never returns
- Timer preemption (yield_now every 10 ticks) fires but doesn't switch to ring3 task
- GP fault at iretq was fixed by setting cr3 to kernel CR3, but ring3 task still never scheduled

**What's needed:**
- Verify context_switch properly loads the ring3 task's RSP from TaskContext and does `ret` to ring3_task_entry
- Check if TaskContext::new's stack frame layout matches what context_switch expects (16-value frame: r15..rbx, rax, rbp, rip)
- Consider that the static RING3_KSTACK might not be identity-mapped for stack operations

### Kernel Shell Serial Contention (BLOCKED by ring3 scheduling)

**Symptom:** When ring3 task DOES run (direct call), both kernel shell and ring3 shell read from the same serial ring buffer. Whichever consumer runs first steals the input.

**Attempted Fixes (all unsuccessful):**
- `RING3_FOREGROUND` AtomicBool — read_volatile didn't prevent kernel shell from consuming data
- `SERIAL_OWNER` volatile u32 — same issue
- Ring buffer drain suppression in process_key — data consumed before check
- UART poll suppression — data consumed via ring buffer path
- Spin-wait in serial_read_buf — ring3 READ still got -1

**Root Cause:** Without proper task scheduling, there's no guaranteed execution order. The kernel shell's `process_key()` runs between timer ticks and drains the ring buffer before the ring3 READ can access it.

---

## Architecture Overview

### Memory Layout
```
0x000000 - 0x100000    Reserved (BIOS, VGA, etc.)
0x100000 - 0x200000    Kernel binary (.text, .rodata, .data, .bss)
0x390000               Ring 3 shell code (copied at runtime)
0x3C0000               Ring 3 stack
0x400000 - 0x800000    Kernel heap (4MB, identity-mapped)
0x800000 - 0x2800000   Neural memory tier pools (32MB)
```

### Scheduler Architecture
- 256 task slots, round-robin scheduling
- Shell task at slot 0 (static stack, avoids heap allocation)
- Ring3 task at slot 1 or 2 (static stack)
- Timer IRQ (100Hz) calls yield_now every 10 ticks
- FPU/SSE state saved via FXSAVE/FXRSTOR per task switch

### Syscall Path
```
Ring 3: syscall instruction
  → CPU: saves RIP→RCX, RFLAGS→R11, clears IF
  → syscall_entry (context.rs): switches to kernel stack, pushes 15 registers, sti
  → syscall_handler (syscall.rs): dispatches to do_read/do_write/do_fork/etc.
  → signal_check_frame: checks pending signals
  → restore registers, cli, sysretq
```

---

## Files Changed This Session

| File | Changes |
|------|---------|
| `src/userspace/ring3.rs` | Shell blob include_bytes!, scheduler task creation, cr3 fix |
| `src/kernel/io.rs` | RING3_ACTIVE flag (attempted), serial_read_buf spin-wait |
| `src/userspace/shell.rs` | process_key RING3_ACTIVE check |
| `src/kernel/scheduler.rs` | spawn_with_id added |
| `src/main.rs` | Static shell stack for task 0 registration |
| `src/arch/boot/user_shell.S` | Interactive shell with help/echo/fork/exit |
| `src/kernel/syscall.rs` | do_fork implementation |
| `src/arch/context.rs` | FXSAVE/FXRSTOR in context_switch |

---

## Remaining Implementation

### Priority 1: Fix Ring 3 Task Scheduling
1. Verify TaskContext::new frame layout matches context_switch's pop order
2. Add diagnostic prints in context_switch assembly to trace RSP values
3. If context_switch works but ring3_task_entry crashes: check page table mapping at the saved RSP
4. Alternative: bypass scheduler entirely, save/restore ring 3 context manually in timer ISR

### Priority 2: Complete Process Management
1. Wire FdTable into do_open/do_close (replace OPEN_FILES global)
2. Implement COW page fault handler (cow_handle_fault)
3. Add do_fork to ring 3 shell's syscall dispatch

### Priority 3: Ring 3 Serial Exclusivity
1. Once ring3 task scheduling works, implement RING3_ACTIVE flag
2. Verify process_key skips serial reading when flag set
3. Verify ring3 READ spin-waits for data instead of returning -1

### Priority 4: Advanced Features
1. Per-process memory isolation (separate page tables per process)
2. User-mode ELF loading (exec from ring 3)
3. Inter-process communication (pipes already partially implemented)

---

## Build Commands

```bash
# Build kernel
rustup run nightly cargo build --release --target x86_64-unknown-none

# Run in QEMU
& "C:\Program Files\QEMU\qemu-system-x86_64.exe" -kernel D:\kerneltest1\target\x86_64-unknown-none\release\ankh -m 128 -nographic -no-reboot -display default -accel tcg -netdev user,id=net0,hostfwd=tcp::7000-:7 -device virtio-net-pci,netdev=net0,disable-legacy=off,disable-modern=on -serial stdio -monitor none

# Assemble ring3 shell (WSL required)
wsl gcc -c -x assembler -o /mnt/d/kerneltest1/target/.../user_shell.o /mnt/d/kerneltest1/src/arch/boot/user_shell.S
wsl objcopy -O binary -j .text /mnt/d/kerneltest1/target/.../user_shell.o /mnt/d/kerneltest1/target/.../user_shell.bin
```
