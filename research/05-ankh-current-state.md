# ANKH Kernel — Comprehensive Technical Audit

**Date:** 2026-06-30
**Version:** 0.1.0
**Codebase:** D:\kerneltest1\src\ (Rust, no_std, x86_64 bare-metal)

---

## Executive Summary

ANKH is a capability-based x86_64 operating system kernel written in Rust. It boots via Multiboot/PVH, sets up protected mode with paging, and runs a kernel-space shell with an interactive command loop. The kernel includes a full TCP/IP network stack, a RAM filesystem with VFS abstraction, process management with user-mode execution, signal handling, and an AI-native tiered memory allocator. The shell runs in ring 0 — the only process that actually executes — though ELF loading and ring-3 transitions are implemented.

---

## 1. Boot & Initialization (`main.rs`)

### What Exists
- Multiboot2 header for GRUB, PVH ELF note for QEMU direct boot
- Linear initialization sequence: arch → time → heap → memory tiers → capabilities → VFS → RAMFS → ELF → net → IPC → process → TSS → serial → syscall → CPU detection → paging → APIC → VGA → keyboard → VirtIO NIC → PCI scan → interrupts → shell
- Panic handler halts CPU with `hlt` loop
- `#[allow(...)]` directives suppress 12+ warning categories (dead code, unused vars, etc.)

### What Works
- Boots successfully on QEMU (both GRUB and PVH paths)
- Initialization order is correct and debuggable via serial output
- APIC disable-before-interrupt-enable prevents double faults from BIOS state

### What's Missing
- No SMP/multi-core awareness — single CPU only
- No boot parameter passing (memory map, initrd path, etc.)
- No ACPI table parsing — relies on hardcoded memory addresses
- No `rdtsc`-based TSC calibration in boot path

### Architectural Decisions
- Heap at 4MB, tier pools at 8MB-32MB — carefully avoids kernel binary at 1MB
- PIC used instead of APIC for interrupt routing (APIC disabled after BIOS leaves it on)
- IPC init skipped due to MaybeUninit bug (commented out)

---

## 2. Architecture Layer (`src/arch/`)

### 2a. GDT (`gdt.rs`)

**What Exists:** 7-entry GDT with kernel/user code/data segments and TSS descriptor. TSS occupies entries 5-6 (16 bytes as required by x86_64).

**What Works:** Correct segment selectors: 0x08 (kernel CS), 0x10 (kernel DS), 0x1B (user CS, DPL=3), 0x23 (user DS, DPL=3), 0x28 (TSS). CS reload via far return. TSS installed via LTR.

**What's Missing:** No IST entries beyond double fault (IST1). No per-CPU GDT. No IST for NMI, double-fault recovery, or machine check.

### 2b. IDT (`idt.rs`)

**What Exists:** 256-entry IDT populated from assembly ISR stubs. All 20 CPU exceptions (0-19) + 16 IRQs (0x20-0x2F) registered. Central `isr_dispatch` handler prints exception info and sends EOI.

**What Works:** Correct exception handling — page fault prints CR2, GP fault prints error code. Timer (IRQ0), keyboard (IRQ1), COM1 (IRQ4), VirtIO (IRQ11) handled. IST index 1 used for double fault.

**What's Missing:**
- Exceptions print and continue (no recovery, no task kill on page fault in user mode)
- No stack fault recovery mechanism
- No IST for NMI or machine check
- `isr_dispatch` doesn't receive error code from no-error exceptions correctly (all 15 registers pushed, but some exceptions have error codes that need popping)

### 2c. TSS (`tss.rs`)

**What Exists:** TSS with RSP0 (kernel stack for ring-3 interrupts) and IST1 (double-fault stack). RSP0 updated per-task on context switch.

**What Works:** IST for double fault. RSP0 correctly set to task's kernel stack top.

**What's Missing:** Only 1 IST stack. No IST for NMI (would triple-fault on NMI during stack overflow). RSP0 update races if interrupted between `update_rsp0` and context switch completion.

### 2d. Context Switch (`context.rs`)

**What Exists:** `syscall_entry` — full assembly syscall handler that saves all registers, switches to kernel stack, calls `syscall_handler`, checks signals, restores registers, and returns via `sysretq`. `context_switch` — saves/restores callee-saved registers with CR3 switch, branching to `sysretq` for user tasks or `ret` for kernel tasks.

**What Works:**
- Correct syscall ABI: RAX=syscall#, RDI/RSI/RDX=args
- Kernel stack switch before any pushes (avoids user-stack writes)
- RCX (user RIP) and R11 (user RFLAGS) correctly preserved in push slots
- Signal delivery check integrated into syscall return path
- STAR MSR correctly configured: kernel CS=0x08, user CS=0x1B, user SS=0x23

**What's Missing:**
- No interrupt stack switching during context switch (if IRQ fires mid-switch, uses wrong stack)
- FMASK only clears IF — doesn't handle other flags
- No swapgs (no per-CPU GS base)
- `enter_user_mode` uses `iretq` which is correct but has no error handling

### 2e. Keyboard (`keyboard.rs`)

**What Exists:** PS/2 keyboard driver with IRQ1 handler, scancode-to-ASCII translation (Set 1), 256-byte ring buffer.

**What Works:** Handles make/break codes, basic key translation, ring buffer overflow protection.

**What's Missing:**
- No Shift/Ctrl/Alt modifier handling
- No extended scancodes (0xE0 prefix ignored)
- No CapsLock/NumLock state
- No key repeat handling

---

## 3. Memory Management

### 3a. Heap (`heap.rs`)

**What Exists:** First-fit block allocator with 8-byte alignment. Block headers track size and used flag. `kfree` coalesces with both next and previous blocks.

**What Works:** Correct splitting, coalescing, double-free guard. 4MB heap starting at 0x400000.

**What's Missing:**
- No free-list — must walk entire heap on every allocation (O(n))
- No size classes or slab allocator
- No guard pages — heap overflow corrupts adjacent memory
- No statistics or fragmentation tracking
- No `realloc` — only malloc/free
- No thread safety (single-threaded kernel, so acceptable)

### 3b. Physical Memory Manager (`memory.rs`)

**What Exists:** Bitmap-based page allocator. 256MB max. 4KB pages. `allocate_page` scans bitmap linearly.

**What Works:** Basic page allocation and freeing with bitmap. Kernel pages reserved at init.

**What's Missing:**
- Linear scan for free pages — O(n) per allocation
- No buddy system or free-list optimization
- Not integrated with the heap allocator (heap uses its own block allocator)
- Not used by the rest of the kernel (heap doesn't call `allocate_page`)
- No memory map parsing from bootloader

### 3c. Virtual Memory (`paging.rs`)

**What Exists:** 4-level page tables (PML4 → PDPT → PD → PT). VirtualMemoryManager creates identity-mapped first 4GB with 2MB huge pages for kernel, MMIO mappings for APIC (0xFEE00000), IOAPIC, and VirtIO. Per-process PML4 creation and destruction.

**What Works:**
- Identity mapping correct for kernel space
- MMIO mappings for APIC, IOAPIC, VirtIO BARs
- Per-process PML4 with kernel space shared
- `destroy_process_pml4` frees non-kernel page table pages

**What's Missing:**
- No 4KB page support — only 2MB huge pages (can't map arbitrary user addresses precisely)
- No page fault handler — PF in user mode prints and continues
- No copy-on-write, demand paging, or page replacement
- No TLB flush on CR3 switch (hardware handles this on x86, but INVLPG needed for individual entries)
- No `mmap` with file backing
- `create_process_pml4` has alignment bug: allocates `4096+4096` then aligns, potentially leaking up to 4KB

### 3d. Tiered Memory (`memory_tiers.rs`)

**What Exists:** Three-tier AI-native memory allocator: Weights (2MB aligned, pinned), KVCache (4KB aligned, LRU-2 evictable), Activation (8-byte aligned, bump allocator with snapshot/rollback). Global TierManager. Full stats tracking. Unit tests.

**What Works:**
- Correct allocation and free for all three tiers
- LRU-2 eviction for KVCache with configurable threshold
- Activation tier with fast bump allocation and bulk reset
- Fragmentation tracking per tier
- Backward-compatible API layer

**What's Missing:**
- No NUMA awareness
- No page migration between tiers
- KVCache eviction is O(n) scan of all blocks
- No access frequency decay (counts only increase, never age)
- Activation snapshot/rollback is raw-pointer based, not safe

---

## 4. Process Management (`process.rs`)

### What Exists
- Process struct with PID, PPID, state, memory layout, capability namespace, signal handling
- 256-slot process table (static array)
- Atomic PID generation
- Process states: Created, Running, Sleeping, Stopped, Zombie
- Signal delivery with POSIX compatibility layer (sigaction, sigprocmask, sigreturn)
- Signal frame setup on user stack with trampoline code
- `kill_process` with signal default actions

### What Works
- Process creation and lookup
- Signal delivery to user-mode processes (pending signals checked on syscall return)
- Signal handler registration (sigaction)
- SIGKILL/SIGSTOP cannot be caught or masked
- Signal frame with trampoline for clean return
- Process cleanup with page table destruction

### What's Missing
- No `fork()` — `do_clone` creates a new process but doesn't copy address space
- No `waitpid()` — zombie processes accumulate
- No process groups or sessions
- No file descriptor inheritance (no per-process fd table)
- No `exec` from within a process (shell calls `enter_user_mode` directly)
- No thread support — single-threaded per process
- No process resource limits (RLIMIT)
- No `/proc` filesystem

---

## 5. Scheduler (`scheduler.rs`)

### What Exists
- Round-robin scheduler with 256 task slots
- Task states: Running, Ready, Blocked, Terminated
- Context switch with CR3 switching
- Kernel and user task types
- Per-task kernel stack allocation (8KB)
- TSS RSP0 updated on context switch

### What Works
- Task creation (kernel and user)
- Round-robin scheduling
- Context switch with register save/restore
- Per-task kernel stacks
- TSS RSP0 correctly updated

### What's Missing
- No timer-driven preemption — scheduler only runs on explicit `yield_now()`
- No priority scheduling
- No sleep/wake on I/O (no blocking primitives)
- No load balancing
- No SMP support
- `schedule()` scans all 256 slots — O(n)
- No idle task — if no tasks are ready, falls through to return

---

## 6. System Calls (`syscall.rs`)

### What Exists
- ~40 syscall numbers defined (Linux x86_64 compatible where practical)
- Full dispatch table in `syscall_handler`
- File operations: open, read, write, close, lseek, stat, fstat, mkdir, creat
- Process: fork (stub), execve, exit, getpid, getppid, kill
- Memory: brk, mmap_tier
- Signals: sigaction, sigprocmask, sigreturn
- IPC: pipe, dup, dup2
- Time: clock_gettime, nanosleep, times
- AI: batch_start, batch_end, kvcache_reserve, inference_step, gpu_stats

### What Works
- Correct file descriptor management (128 FDs, stdin/stdout/stderr pre-allocated)
- Working `execve` that loads ELF64 and enters user mode
- Pipe IPC with reader/writer counts and SIGPIPE delivery
- Signal handler registration and delivery
- `brk` for heap management
- Tiered mmap for AI workloads

### What's Missing
- `fork()` doesn't copy address space (creates process but doesn't map memory)
- No `waitpid()` — can't wait for child processes
- No real `mmap` (no file mapping, no MAP_SHARED/MAP_PRIVATE semantics)
- `do_getcwd` always returns "/" (hardcoded)
- `do_sysinfo` returns hardcoded values
- No `ioctl` implementation
- No `fcntl` implementation
- No `chmod`/`chown` (capability-based, but POSIX compat stubs return success)
- `do_exit` halts with `hlt` loop instead of returning to scheduler

---

## 7. File System

### 7a. VFS (`vfs.rs`)

**What Exists:** Virtual filesystem layer with mount table (8 mount points), `FileSystem` trait, path resolution via mount points. Supports open/read/write/create/mkdir/stat/create_dev.

**What Works:** Mount dispatch, path normalization, trait-based filesystem abstraction.

**What's Missing:**
- No `umount` implementation (returns false)
- No symlink resolution
- No directory iteration (no `readdir`)
- No file locking
- No permissions checking (capabilities bypass VFS permissions)
- `data_ptr()` hardcodes to RAMFS instance (breaks abstraction)

### 7b. RAMFS (`ramfs.rs`)

**What Exists:** In-memory filesystem with 256 inodes, 512KB data region. Supports files, directories, and device nodes. Flat namespace (no real directory tree — uses "/" in filenames).

**What Works:** File create/read/write/delete, directory create, device node creation, default file population (bin, etc, home, etc).

**What's Missing:**
- No real directory hierarchy — files stored flat with "/" in names
- No file deletion
- No file renaming
- Data region is a single 512KB static array (no dynamic allocation)
- Inode allocation is linear scan
- No file permissions enforcement

---

## 8. Network Stack (`net.rs`)

### What Exists
- Full Ethernet/IPv4/ICMP/UDP/TCP protocol stack
- ARP with 16-entry cache and resolution (up to 5 retries)
- ICMP echo request/reply (ping)
- UDP sockets (8 max) with send/receive
- TCP connection management (8 max) with state machine (11 states)
- TCP echo server and echo server tick
- Loopback device (64KB MTU)
- VirtIO NIC driver integration
- Internet checksum (RFC 1071)
- IP header checksum calculation
- TCP pseudo-header checksum

### What Works
- ARP resolution and caching
- ICMP ping to loopback and external hosts (via QEMU SLIRP)
- TCP three-way handshake (SYN → SYN+ACK → ACK)
- TCP data transfer with ACK
- TCP FIN/close handling
- UDP send/receive
- Loopback networking
- VirtIO NIC raw frame send/receive

### What's Missing
- No TCP congestion control (no slow start, no拥塞 avoidance)
- No TCP retransmission (lost packets are silently dropped)
- No TCP flow control (window size is static)
- No IP fragmentation/reassembly
- No DNS resolution
- No DHCP — IP hardcoded (10.0.2.15 for SLIRP, 127.0.0.1 for loopback)
- No routing table — single interface only
- No netfilter/firewall
- TCP checksum is computed but pseudo-header has byte-order issues
- `to_string()` for IpAddress uses static mutable buffer (not thread-safe)
- ARP resolve does blocking poll with 5 retries (no async)
- No TCP options (no MSS negotiation, no window scaling, no timestamps)

---

## 9. IPC (`ipc.rs`)

### What Exists
- Pipe implementation (64 pipes, 4KB buffer each) with atomic read/write positions
- Capability notification system (replaces POSIX signals for inter-process notify)
- Notification queue per process (16 pending notifications)
- Signal handler table (32 signals)
- POSIX signal constants (SIGHUP through SIGTTOU)

### What Works
- Pipe creation, read, write with ring buffer semantics
- Reader/writer count tracking
- Signal delivery via notification queue
- SIGPIPE detection (write to pipe with no readers)

### What's Missing
- No blocking on pipe read/write (returns 0 immediately if empty/full)
- No pipe fork inheritance
- IPC init is commented out in main.rs due to MaybeUninit bug
- Notification queues are heap-allocated but init sequence is fragile
- No shared memory segments
- No message queues
- No Unix domain sockets

---

## 10. Capability System (`capability.rs`)

### What Exists
- Capability struct with ID, rights (5-bit: read/write/exec/create/delete), object reference, namespace
- CapTable with dynamic array (heap-allocated, grows by 2x)
- Capability allocation, lookup, revocation
- Delegation with rights reduction
- Namespace-based isolation

### What Works
- Capability allocation and revocation
- Rights checking (`has_right`)
- Delegation with rights reduction (can only reduce, not expand)
- Dynamic array growth

### What's Missing
- Capabilities are never actually checked during file operations (the shell bypasses VFS and goes directly to RAMFS)
- No revocation propagation (delegated caps not tracked for cascading revoke)
- No CHERI-style hardware enforcement
- No capability sealing/unsealing
- Kernel cap table is global (not per-process)
- No capability-based networking or IPC access control

---

## 11. Shell (`shell.rs`)

### What Exists
- Interactive command shell with prompt showing CWD
- Commands: help, ls, cd, pwd, mkdir, touch, cat, edit, exec, run, kill, echo, date, clear, version, cpu, mem, uptime, halt, ps, ping, ifconfig, netstat, tcpserver, tcptest, udpserver, udptest, netpoll, ifdown, reboot, exit
- Pipe support (`cmd1 | cmd2`)
- Line editor (`:w`, `:q`, `:wq`, `:l`, `:d N`, `:r`, `:h`)
- Echo redirect to file (`echo text > file`)
- Auto-demo on startup (runs demo commands)
- Auto-starts TCP/UDP echo servers
- Network packet polling in interactive loop
- Dual input: PS/2 keyboard + serial UART (IRQ + polling)

### What Works
- Full interactive shell loop
- File operations (create, read, write)
- Network commands (ping, ifconfig, netstat, tcp/udp servers)
- Line editor with save/load/quit
- Pipe between commands

### What's Missing
- Shell runs in ring 0 (kernel mode) — no isolation
- No command history (up arrow)
- No tab completion
- No environment variables
- No globbing or wildcard expansion
- No variable expansion (`$HOME`)
- No command substitution
- Pipe implementation is simplified (captures output buffer, not real pipe)
- No background processes (`&`)
- No job control (fg, bg, jobs)
- No signal handling (^C doesn't work)
- 64-byte command buffer limit

---

## 12. ATA/IDE Disk Driver (`disk.rs`)

### What Exists
- PIO mode disk driver with LBA28 and LBA48 support
- Primary and secondary ATA channels
- IDENTIFY DEVICE command parsing (model, serial, sector count)
- Sector read/write with timeout via TSC
- Device request handler for the device abstraction layer

### What Works
- Disk identification and capability detection
- Single-sector read/write
- LBA48 support detection
- TSC-based timeout (no hanging on missing hardware)

### What's Missing**
- Init is commented out in main.rs (hangs without `-drive` flag)
- No DMA mode (PIO only — slow)
- No multi-sector read/write
- No interrupt-driven I/O (polling only)
- No disk cache
- No partition table parsing
- No filesystem on disk (RAMFS only)

---

## 13. Serial I/O (`io.rs`)

### What Exists
- 115200 baud, 8N1 serial port driver (COM1)
- IRQ4 receive handler with 256-byte ring buffer
- `early_print` — busy-wait TX for boot messages
- Direct UART polling fallback for stdin
- `inb`/`outb`/`inw`/`outw` port I/O helpers
- VGA text output alongside serial

### What Works
- Reliable serial output from earliest boot
- IRQ-driven receive with ring buffer
- Polling fallback when IRQ4 doesn't fire (QEMU quirk)

### What's Missing
- No flow control (XON/XOFF or hardware)
- No baud rate negotiation
- No multi-port support beyond COM1/COM2 definitions
- `early_print` busy-waits on every byte (no TX buffer)

---

## 14. Other Subsystems

### ELF Loader (`elf.rs`)
- Parses ELF64 headers and program headers
- Loads PT_LOAD segments into memory
- Validates magic number and header fields

### PCI Scanner (`pci.rs`)
- Scans PCI bus for devices
- Identifies VirtIO NIC for network driver

### VirtIO NIC (`virtio_net.rs`)
- VirtIO net device initialization
- Raw frame send/receive
- MAC address retrieval
- MMIO-based device interaction

### VGA (`vga.rs`)
- VGA text mode output at 0xB8000
- Screen clearing
- Used alongside serial for dual output

### CPU Features (`cpu.rs`)
- Detects TSC, APIC, SSE, AVX
- `set_cr3` for page table loading
- `reboot` via keyboard controller

### Time (`time.rs`)
- Timer tick counting
- Uptime in milliseconds
- Sleep via busy-wait

---

## 15. Code Quality Observations

### Positive
- Consistent module structure with clear responsibilities
- Good use of `const fn` for static initialization
- Proper `#[repr(C)]` for ABI-compatible structures
- Error codes follow Linux conventions (negative errno)
- Serial output for every init step (boot debugging)
- Defensive coding: null checks, bounds checks, double-free guards

### Negative
- Pervasive `unsafe` blocks (expected for kernel, but some are avoidable)
- Heavy use of `static mut` globals (no spinlocks, no atomics for shared state)
- Multiple `static mut BUF` for string formatting (not reentrant)
- `#[allow(dead_code, unused_variables, ...)]` at crate level suppresses real warnings
- Some functions have duplicate implementations (e.g., `u64_to_str` in 3 files)
- No `unsafe` documentation (SAFETY comments rare)
- Magic numbers throughout (0x400000, 0x7FFF_E000, etc.)

---

## 16. Brutally Honest Assessment

### What ANKH Does Well That Others Don't

1. **AI-native memory model**: The tiered allocator (Weights/KVCache/Activation) with LRU-2 eviction and snapshot/rollback is genuinely novel for a from-scratch kernel. Most hobby kernels don't even have a heap, let alone workload-specific memory tiers.

2. **Full TCP/IP stack from scratch**: Implementing ARP, ICMP, UDP, TCP with state machine, checksums, and VirtIO integration is rare in hobby kernels. Most stop at loopback or Ethernet framing.

3. **Capability-based security model**: While not enforced at runtime yet, the infrastructure (namespaces, delegation, rights reduction) is more thought-out than most hobby kernels that just do UID/GID.

4. **Dual input handling**: PS/2 keyboard + serial UART with IRQ + polling fallback shows practical engineering for QEMU compatibility.

5. **PVH boot support**: Booting via both GRUB (Multiboot) and QEMU direct PVH boot with ELF note patching is unusually sophisticated.

### What ANKH Is Missing That Even Simple Kernels Have

1. **No timer-driven preemption**: The scheduler only runs on explicit yield. A simple PIT timer interrupt calling `schedule()` is standard in even the most basic educational kernels.

2. **No page fault handler**: User-mode page faults print and continue. Even a minimal kernel should kill the offending process.

3. **Shell in ring 0**: The shell runs in kernel mode with full hardware access. This is the single biggest security gap. Even TINIX (the simplest teaching OS) runs its shell in ring 3.

4. **No `waitpid()`**: Zombie processes accumulate forever. This is a fundamental process lifecycle bug.

5. **No real `fork()`**: `do_clone` creates a process entry but doesn't copy the address space. The child has no memory.

6. **No file deletion**: RAMFS supports create and write but not unlink. The filesystem can only grow.

7. **No keyboard modifiers**: No Shift, Ctrl, Alt handling. Can't type uppercase letters or use keyboard shortcuts.

8. **No `readdir`/directory iteration**: The VFS has no way to list directory contents through the filesystem interface. Shell `ls` bypasses VFS entirely.

### What's Truly Novel About ANKH's Approach

1. **AI workload-aware memory management**: No other hobby kernel (and few production kernels) have a memory subsystem designed around the specific allocation patterns of neural network inference — large pinned weight buffers, evictable KV caches, and short-lived activation tensors.

2. **Capability + AI syscall integration**: The `SYS_AI_BATCH_*` and `SYS_AI_KVCACHE_RESERVE` syscalls suggest a kernel designed from the ground up for AI inference workloads, not retrofitted.

3. **Hybrid boot**: Supporting both GRUB (Multiboot) and QEMU PVH with a single binary and build system is uncommon.

4. **Full network stack + VirtIO**: Most hobby kernels that implement networking do so as a thin wrapper around a single driver. ANKH has a complete protocol stack.

### Estimated Completion Percentage for Minimal Viable Kernel

| Component | Status | % Complete |
|-----------|--------|------------|
| Boot & Init | Working | 85% |
| GDT/TSS/IDT | Working | 80% |
| Memory Management | Partial (heap works, paging works, no page fault handling) | 45% |
| Process Management | Partial (create works, no fork/wait/exit cleanup) | 35% |
| Scheduler | Partial (round-robin works, no preemption) | 40% |
| System Calls | Partial (file ops work, process ops broken) | 50% |
| File System | Partial (RAMFS works, no real directory tree, no deletion) | 45% |
| Network Stack | Working (ARP/ICMP/UDP/TCP, no congestion control) | 60% |
| IPC | Partial (pipes work, no blocking, init commented out) | 30% |
| Shell | Working (but runs in ring 0) | 55% |
| Capability System | Infrastructure only (not enforced) | 20% |
| AI Memory Tiers | Working | 70% |
| Disk Driver | Code exists (init commented out) | 25% |
| Signal Handling | Working (delivery + trampoline) | 55% |

**Overall: ~45% complete for a minimal viable kernel**

The kernel boots, displays a prompt, handles basic file operations, sends network packets, and can load ELF binaries into user mode. But it lacks the fundamentals that make an OS usable: timer preemption, page fault handling, process lifecycle management (fork/wait/exit), real filesystem operations, and ring-3 execution for user programs.

---

## 17. Priority Fixes (If Continuing Development)

1. **Run shell in ring 3** — Critical for security. Move shell to user mode with proper syscall-based I/O.
2. **Add PIT timer preemption** — Schedule on timer tick, not just on yield.
3. **Implement page fault handler** — Kill user process on invalid access.
4. **Add `waitpid()` and zombie reaping** — Prevent process table exhaustion.
5. **Implement real `fork()`** — Copy-on-write fork with page table duplication.
6. **Add file deletion** — `unlink` in RAMFS.
7. **Handle keyboard modifiers** — Shift for uppercase, basic Ctrl handling.
8. **Add `readdir` to VFS** — Enable proper directory listing through the abstraction layer.
