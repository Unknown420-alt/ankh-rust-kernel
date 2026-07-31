# ANKH v0.1.0 → S-Grade Production & Enterprise Hardening Plan

> **Author**: PromptForge X — Ruthless Production Kernel Architect
> **Date**: 2026-07-26
> **Target**: S-grade (Production-ready + Enterprise-grade)
> **Source of Truth**: ANKH v0.1.0 Capability Assessment (Security D, Stability D, Hardware C-, Testing 1/10)

---

## 1. Absolute Status Recap (No Softening)

| Attribute | Current | Target | Gap |
|-----------|---------|--------|-----|
| Production-ready | ❌ No | ✅ Yes | Full |
| Enterprise-grade | ❌ No | ✅ Yes | Full |
| Security | D | S | 3 grades |
| Stability | D | S | 3 grades |
| Hardware support | C- | A | 3 grades |
| Testing | 1/10 | 10/10 | 9 points |
| Filesystem | None | Production FS | Full |
| Isolation | None | Full | Full |
| SMP | Stub (1/10) | A | Full |
| Driver Model | Flat/baked | Framework | Full |

### Core Blockers (Ranked by Severity)

1. **No isolation boundaries** — kernel + drivers in single address space. One ATA driver panic corrupts scheduler state. Fixable only through com partmentation or fault isolation.
2. **No filesystem** — no block cache, no VFS, no persistence. Kernel cannot store configs, binaries, logs, or crash dumps. Every checkpoint and audit trail must be rebuilt from scratch.
3. **Untrusted userspace** — 6 of 12 syscalls have no pointer validation. Any user process writes kernel memory at will. Capability tables exist but syscall dispatch never consults them.
4. **QEMU-only** — zero testing on bare metal. ACPI and PCI code assumes QEMU behaviour. Cache coherency, MSR differences, real AHCI/NVMe, actual ACPI tables — all untested.
5. **No fault tolerance** — any panic halts CPU with infinite HLT loop. No process isolation, no watchdog, no recovery path. Single fault = total system loss.
6. **No security posture** — no SMAP/SMEP, no KASLR, no CFI, no stack canaries, no W^X. Capability framework exists but enforcement is absent from every critical path.
7. **No operational readiness** — no structured logging, no performance counters, no crash dump, no serial console framework. Zero observability.

---

## 2. Phase 0 — Survival Foundations (Severity 1 Blockers)

**Goal**: System does not crash from known, preventable faults. Every panic path has a recovery option. Userspace cannot arbitrarily corrupt kernel memory.

### 2.1 Syscall Pointer Validation (CRITICAL — fix TODAY)

**Current**: 6 of 12 syscalls (do_open, do_read, do_write, do_mkdir, do_stat, do_fstat) write through raw user-provided pointers with zero validation.

**Required**:
- Implement `validate_user_ptr(ptr, size)` for every syscall that accepts a pointer.
- Check: pointer is in userspace range (< 0x800000000000), does not overlap kernel image, is not NULL.
- All 12 syscalls gated. No exceptions.
- Kernel-side buffer copies only. No direct dereference of user pointers.

**Acceptance**: Any attempt to pass a kernel address from userspace returns -EFAULT. No segfault originates from a missing check.

### 2.2 Capability Enforcement on Syscall Path

**Current**: Capability system exists (`capability.rs` — dynamic tables, delegation, revocation) but `syscall.rs` never calls it. Any process can call any syscall.

**Required**:
- Every syscall entry point checks `current_task().caps.contains(SyscallOp)`.
- File-descriptor-based syscalls (open, read, write) check `Caps::IO`.
- Process-control syscalls (fork, execve, exit) check `Caps::PROCESS`.
- SBRK checks `Caps::MEMORY`.
- Syscall dispatch returns -EPERM on capability miss.

**Acceptance**: A process without the IO capability cannot read or write files. Removing the PROCESS capability prevents fork.

### 2.3 Fault Containment — Kernel Panic Recovery

**Current**: `panic!` in any kernel module (drivers, heap, scheduler) calls `halt_cpu()` — infinite HLT loop. Total system loss.

**Required**:
- `panic_handler` attempts: (1) log fault to serial ring buffer, (2) kill the current task if user-mode, (3) reboot after 5-second watchdog if kernel-mode.
- Separate IST stack for panic handler (guarantees stack integrity during panic).
- Double fault → triple fault → machine reset (not indefinite hang).

**Acceptance**: A kernel-mode panic in a driver process kills only that driver (if compartmentalised) or logs and reboots within 5 seconds. A userspace panic kills only that process.

### 2.4 Kernel Stack Sentinel Fix

**Current**: `context.rs` checks sentinel against `KSTACK_SIZE = 4096` but actual kernel stacks are `0x4000 = 16384`. Sentinel never fires.

**Required**: `const KSTACK_SIZE: usize = 0x4000;` — exact match to allocation size.

**Acceptance**: Stack overflow detection works. Sentinel mismatch is not a silent no-op.

### 2.5 P0 Acceptance Gate

Phase 0 is complete when:
- All 12 syscalls validate user pointers.
- All 12 syscalls check capabilities.
- A kernel panic in any module logs the fault and reboots within 5 seconds.
- A userspace null-pointer access segfaults the process only (not the kernel).
- Stack sentinel fires correctly.

---

## 3. Phase 1 — Production Prerequisites

**Goal**: System runs on real hardware, persists data, drives multiple cores, and can be tested automatically.

### 3.1 Filesystem — VFS + ext2

**Current**: Zero filesystem code. ATA driver writes raw blocks. No way to install software, save configs, or store crash dumps.

**Required**:
- **VFS layer** (`src/kernel/vfs/`):
  - inode abstraction (regular, directory, device, pipe).
  - dentry cache with mount points.
  - open/close/read/write/readdir/stat/mkdir VFS ops.
  - Path resolution with permission checks.
- **ext2 implementation** (`src/kernel/fs/ext2/`):
  - Read/write block groups, inode tables, directory entries.
  - block cache with LRU eviction.
  - Support for fast symlinks, block pointers (direct + indirect).
  - No extended attributes, no ACLs, no journalling (v1 only — journalling is Phase 2).
- **Block cache**:
  - Generic cache layer between VFS and ATA/AHCI driver.
  - Write-back with periodic sync.
  - Coalescing for sequential access.

**Acceptance**: Create, read, write, delete files and directories on a real ATA disk. `cat /etc/config` loads the file through VFS → ext2 → block cache → ATA.

### 3.2 SMP — Symmetric Multiprocessing

**Current**: `smp.rs` is a stub. Single core only.

**Required**:
- ACPI MADT table parsing (usable PM-mapped IOAPIC/LAPIC).
- AP bring-up via INIT-SIPI-SIPI sequence.
- Per-CPU data area (GDT, TSS, IST stacks, interrupt vectors).
- Scheduler migration: idle task per CPU, work stealing or per-CPU run queue.
- Spinlocks with proper acquire/release semantics (not IrqGuard single-core).
- IPI support for TLB shootdown and inter-processor interrupts.

**Acceptance**: Kernel boots on 2+ cores. Processes migrate between cores. Interrupts are distributed. No data races from missing memory barriers.

### 3.3 Automated Testing Infrastructure

**Current**: Zero tests. "Testing" = boot in QEMU and observe.

**Required**:
- **QEMU-based test harness**: Automated boot, send commands via serial, assert output.
- **Unit tests**: Heap, VFS, scheduler, capability, ring buffer — all `#[test]` functions runnable in QEMU or host (if feature-gated).
- **Fault injection**: Simulate OOM, disk read failure, bad syscall pointer. Verify recovery paths.
- **CI pipeline**: GitHub Actions. Every PR: build + unit tests + QEMU boot test.
- **Coverage tracking**: Which subsystems are exercised by tests. Gate on <80% coverage for new code.

**Acceptance**: `cargo test` runs 100+ tests. CI catches regressions within 10 minutes. Fault injection proves that each recovery path executes.

### 3.4 Driver Model — Framework (Not Baked)

**Current**: Every driver is a hardcoded `init()` call in `main.rs`. No registration, no hotplug, no dependency ordering.

**Required**:
- `Driver` trait with `fn init(bus: &Bus) -> Result<(), Error>`.
- Bus abstraction for PCI, ACPI-enumerated, platform devices.
- MMIO region allocation through a central resource manager (prevents overlapping mappings).
- IRQ line allocation and sharing (prevent collision).
- Driver dependency resolution (ATA depends on PCI controller being initialised).

**Acceptance**: Writing a new driver does not require modifying `main.rs`. Device enumeration happens automatically. Two drivers cannot claim the same MMIO region.

### 3.5 Hardware Bring-Up — Bare Metal Boot

**Current**: Only tested in QEMU. ACPI uses hardcoded QEMU ports.

**Required**:
- **PCI enumeration**: Real PCI config space scan. Vendor/device ID matching against driver table.
- **AHCI driver**: Replace PIO ATA with proper AHCI (NCQ, DMA, 6+ Gbps). Required for real hardware.
- **Real ACPI**: RSDP scan across EBDA/0xE0000-0xFFFFF. Parse RSDT/XSDT → MADT, FADT, DSDT/SSDT. Poweroff via PM1a registers (not hardcoded QEMU port).
- **UEFI boot**: Alternative boot path via UEFI GOP framebuffer (not just PVH).

**Acceptance**: ANKH boots on a 2019 x86_64 laptop. Disk access via AHCI. ACPI shutdown/reboot works. Keyboard input works (PS/2 or USB HCI).

### 3.6 Phase 1 Acceptance Gate

Phase 1 is complete when:
- Files persist across reboot on an ext2-formatted disk.
- Kernel boots and schedules on 2+ cores.
- CI runs 100+ tests and catches regressions.
- No hardcoded main.rs driver init — all drivers register through framework.
- ANKH boots on real hardware (laptop class).

---

## 4. Phase 2 — Enterprise Hardening

**Goal**: System survives faults, repels attacks, and meets regulatory security requirements.

### 4.1 Memory Safety — SMAP/SMEP + NX

**Current**: No SMAP (user pages accessible in kernel mode), no SMEP (user code execution in kernel mode), no NX enforcement on user pages.

**Required**:
- **SMAP**: Set EFER.SMEP (bit 12) + RFLAGS.AC clear in kernel mode. All user memory access goes through `copy_from_user`/`copy_to_user` with AC-bit toggling.
- **SMEP**: Set EFER.SMEP (bit 11). Kernel mode never executes user pages.
- **NX**: Set IA32_EFER.NXE (bit 11, already done). Enforce NX bit in every page table entry. Mark user stack as NX. Mark kernel code pages as NX-unless-X-bit-set.
- **W^X**: No page is simultaneously writable and executable. Kernel modules loaded as RX, then relocation patching is done on RW pages, then flipped to RX.

**Acceptance**: Kernel-mode code cannot accidentally read/write user memory. Userspace cannot execute code on the stack. Shellcode injection attempts fault.

### 4.2 KASLR — Kernel Address Space Layout Randomisation

**Current**: Kernel loads at fixed address `0x100000`. Predictable layout enables return-oriented programming (ROP) attacks.

**Required**:
- Link kernel as position-independent (PIE/PIC).
- At boot, generate random offset via RDRAND (or TSC if RDRAND unavailable).
- Relocate kernel image to random base.
- Update all page table references in per-CPU PML4.

**Acceptance**: Each boot loads kernel at a different address. `/proc/kallsyms` (if exists) shows randomised offsets. ROP gadgets change on every reboot.

### 4.3 Control Flow Integrity (CFI)

**Current**: No CFI. Indirect calls (function pointers, vtables) are unguarded.

**Required**:
- **Forward-edge CFI**: Before every indirect call, verify that the target address is a valid function entry (via a bitmap of valid entry points).
- **Backward-edge CFI (shadow stack)**: On `call`, push return address to a separate shadow stack. On `ret`, compare and fault on mismatch.
- **Rust-specific**: Use `-Zsanitizer=cfi` or equivalent LLVM CFI when cross-compiling for x86_64-unknown-none.

**Acceptance**: An attacker who corrupts a vtable pointer or return address triggers a fault before control transfer. CFI bypass requires defeating the shadow stack.

### 4.4 Usermode Fault Isolation — Process-Level Recovery

**Current**: A segfault in any process crashes the kernel (no signal delivery, no process reaper).

**Required**:
- **Signal delivery**: Deliver SIGSEGV, SIGILL, SIGFPE, SIGTERM to the faulting process. Process can register signal handlers or die.
- **Process reaper**: On SIGKILL or fatal signal, a kernel reaper walks children, releases MMU resources, returns pages to allocator.
- **Per-process page tables** (already partially done): Ensure each process has an independent PML4. `fork` creates independent copy. Process exit tears down its entire page table hierarchy.
- **Resource limits**: `RLIMIT_AS`, `RLIMIT_NOFILE`, `RLIMIT_STACK`. Prevent OOM from a single process.

**Acceptance**: `fork` → child segfaults → parent receives SIGCHLD → `wait` returns correct status. The system continues running. No kernel memory leak.

### 4.5 Driver Isolation — Compartmentalised Drivers

**Current**: All drivers in ring 0, same address space. One bug corrupts the kernel.

**Required**:
- **Option A (heavyweight, Linux-style)**: Drivers as userspace processes (ring 3) communicating via kernel-mediated IPC. MMIO mapped into driver process page tables. Interrupts delivered as signals.
- **Option B (lightweight)**: Drivers in ring 0 but with separate page table root, mapped only to their MMIO regions + a communication page. Kernel switches page table on driver entry/exit. Hardware access mediated by kernel.
- **Recommendation**: Start with Option B (pragmatic for Rust kernel size), graduate to Option A later.

**Acceptance**: A buggy ATA driver that writes to random addresses can corrupt only its own memory. The kernel scheduler and syscall handlers are unaffected.

### 4.6 Hardened Heap — Mitigation Against Heap Exploitation

**Current**: First-fit heap with coalescing. No metadata protection, no freelist integrity, no allocation/ deallocation hooks.

**Required**:
- Freelist entries tagged with canary (detect corrupted free list).
- Heap metadata (size headers, freelist pointers) stored in a separate, guard-mapped page (cannot be reached by linear buffer overflow).
- `kmalloc` returns zeroed memory (prevents information disclosure).
- `kfree` poisons released memory with `0xDEAD` pattern (use-after-free detection).
- Optional: Freelist randomisation (reduce predictability).

**Acceptance**: A linear overflow from a heap allocation cannot corrupt heap metadata. UAF access crashes deterministically. No kernel heap spray technique works unmodified.

### 4.7 Phase 2 Acceptance Gate

Phase 2 is complete when:
- SMAP/SMEP/NX/W^X are enforced. Kernel-mode read/write of user memory requires explicit copy functions.
- KASLR gives different kernel base on each boot.
- CFI detects any indirect call to a non-function entry and faults.
- `fork` + segfault does not crash the kernel.
- A buggy driver cannot corrupt the scheduler or syscall handler.
- Heap metadata is isolated and tagged.

---

## 5. Phase 3 — Operational & Security Readiness

**Goal**: System is observable, auditable, and meets enterprise compliance baselines.

### 5.1 Structured Logging

**Current**: `early_print("[MSG]...\n")` — ad-hoc, no levels, no timestamps, no facility.

**Required**:
- Lockless ring buffer for kernel log (usable from ISRs).
- Log levels: ERROR, WARN, INFO, DEBUG.
- Timestamps from HPET or TSC.
- Log persistence to serial and optional in-memory buffer for crash dump.
- `dmesg`-style syscall to read kernel log from userspace.

**Acceptance**: Every kernel message has a level, timestamp, and subsystem tag. Logs survive a panic via ring buffer. Sysadmins tail logs over serial.

### 5.2 Crash Dump & Core Analysis

**Current**: Panic prints nothing useful and halts. Zero forensics capability.

**Required**:
- On panic: dump registers, stack trace, last 64KB of kernel log, allocator state to serial and a reserved memory region.
- `kexec`-like warm reboot: reserve a crash kernel region at boot. On panic, jump to crash kernel which writes the dump to disk.
- Userspace core dumps: On fatal signal, write process memory image to a configurable path.

**Acceptance**: A kernel panic produces a machine-readable dump with register state, call trace, and log tail. A userspace crash produces a core file with all thread stacks.

### 5.3 Performance Monitoring

**Current**: No counters, no metrics, no profiling.

**Required**:
- **Per-CPU counters**: Syscall count, context switches, page faults, IRQ count.
- **Scheduler metrics**: Run queue depth, idle %, preemption rate.
- **Heap metrics**: Allocations/sec, fragmentation %, peak usage.
- **Disk I/O**: Read/write ops/sec, cache hit ratio.
- Network: Packets in/out, drops, retransmits.
- Userspace access: `/proc/stat`-style syscall.

**Acceptance**: `cat /proc/stat` returns meaningful performance counters. Bottlenecks are measurable, not guessed.

### 5.4 Security Audit Baseline

**Current**: No audit, no handshake, no threat model.

**Required**:
- **Threat model document**: ANKH threat model (assets, adversaries, trust boundaries). Updated every major release.
- **Security hardening checklist**: SMAP/SMEP, KASLR, CFI, W^X, capability enforcement, heap hardening — each verified by automated test.
- **Fuzz harness**: QEMU-based syscall fuzzing. Runs in CI. A fuzz crash = P0 bug.
- **SBOM**: Software bill of materials (cargo dependencies, versions, licences).
- **CVE process**: Documented procedure for receiving and patching reported vulnerabilities.

**Acceptance**: External security researcher can find the threat model and hardening checklist in the repo. CI includes fuzz testing. CVE reporting path exists.

### 5.5 Phase 3 Acceptance Gate

Phase 3 is complete when:
- Kernel log has levels, timestamps, and survives a panic.
- Kernel panic produces a machine-readable dump.
- Performance counters exist and are readable from userspace.
- Threat model document exists.
- CI includes syscall fuzzing.
- SBOM is tracked per release.

---

## 6. Explicit Non-Goals

The following are **excluded** from the S-grade plan. They may be desirable for specific deployments but are not required for production/enterprise general readiness.

| Feature | Reason Excluded |
|---------|----------------|
| **Graphical UI** | VGA text + basic framebuffer is sufficient. A full compositor is a separate product. |
| **Audio stack** | Not required for server-class kernel. Add as Phase 4 if needed. |
| **USB mass storage** | AHCI covers the high-performance path. USB storage is a nice-to-have. |
| **Virtualisation** | No KVM, no Hyper-V, no nested paging. Hobby/research feature. |
| **Container runtime** | Requires cgroups, namespaces, overlayfs — 2+ years of additional work. |
| **Package manager** | Assumes static kernel image. Userspace package mgmt is out of scope. |
| **Formal verification** | Desirable but prohibitive (10x cost). Rust's safety guarantees + rigorous testing suffice for S-grade. |
| **Wireless networking** | PHY/MAC driver complexity is extreme. Wired Ethernet only. |
| **64-bit ARM port** | Requires separate team. x86_64 only for ANKH v1. |

---

## 7. Measurable S-Grade Acceptance Criteria

A documented release qualifies as **S-grade (Production-ready + Enterprise-grade)** iff ALL criteria pass:

### Security (S)
- [ ] SMAP, SMEP, NXE all verified enabled at boot.
- [ ] KASLR provides ≥24 bits of entropy (≥16M possible bases).
- [ ] CFI enforced on all indirect calls (forward-edge). Shadow stack on all function returns.
- [ ] All 12 syscalls have pointer validation AND capability checks.
- [ ] No kernel memory region is simultaneously writable and executable (W^X).
- [ ] Heap metadata is isolated and canary-protected.
- [ ] Unprivileged user cannot read kernel memory via any syscall.
- [ ] External security audit passes (no critical or high findings).
- [ ] CI includes syscall fuzzing with >1M iterations no crashes.

### Stability (S)
- [ ] 72-hour stress test: fork bomb, disk write flood, TCP connection storm. No panic.
- [ ] Userspace process segfault never panics the kernel.
- [ ] Kernel panic always produces a dump and either recovers or reboots within 5 seconds.
- [ ] Double fault does not triple-fault → machine reset on IST double-fault stack.
- [ ] Filesystem survives power loss (fsck passes after simulated crash).
- [ ] All drivers register through the framework — no hardcoded init sequences.

### Hardware Support (A)
- [ ] Boots on ≥3 distinct x86_64 machines (different chipsets).
- [ ] AHCI disk access on real hardware (not just QEMU).
- [ ] ACPI shutdown/reboot works on real hardware.
- [ ] SMP boots and runs on ≥2 cores on real hardware.
- [ ] Real PCI enumeration: all devices found, correct drivers attached.

### Testing (10/10)
- [ ] ≥200 unit tests covering core subsystems.
- [ ] ≥20 integration tests (QEMU boot + scripted interactions).
- [ ] CI runs in ≤15 minutes.
- [ ] Code coverage ≥80% on new code.
- [ ] Every bug fix ships with a regression test.

### Operational (S)
- [ ] Structured logging with levels, timestamps, subsystem tags.
- [ ] Panic dump includes registers, stack trace, and log tail.
- [ ] Performance counters readable from userspace.
- [ ] Threat model document published.
- [ ] SBOM tracked per release.

---

## 8. Effort Reality Check

| Phase | Scope | Team Size | Estimated Duration | Risk |
|-------|-------|-----------|-------------------|------|
| **P0 — Survival** | Syscall validation, cap enforcement, panic recovery, sentinel fix | 1 senior kernel dev | 4-6 weeks | Low — well-understood, isolated changes |
| **P1 — Production** | Filesystem (VFS + ext2), SMP, testing infra, driver model, real hardware | 2-3 devs | 12-18 months | High — SMP and filesystem are the two hardest pieces |
| **P2 — Hardening** | SMAP/SMEP/KASLR/CFI, process isolation, driver compartments, heap hardening | 1-2 security-focused devs | 8-12 months | Medium — well-known techniques, fragile on exotic hardware |
| **P3 — Ops/Security** | Logging, crash dump, perf counters, threat model, fuzz CI | 1 dev + part-time security engineer | 4-6 months | Low — incremental on earlier phases |

**Total estimate**: **2-3 years for a team of 2-3 experienced kernel developers.** Single-developer timeline: 5-8 years.

### Bottleneck Summary

| Bottleneck | Why It's Hard | Mitigation |
|------------|---------------|------------|
| **SMP correctness** | Data races only show on real multi-core hardware. Single-core testing misses everything. | Early bare-metal testing, QEMU -smp 4, memory model documentation |
| **Filesystem reliability** | Power-loss bugs are silent until data is lost. | Block-level journalling (Phase 2), automated crash-replay tests |
| **Real hardware diversity** | Every motherboard has quirks. Cannot fix without access to the hardware. | Hardware lab (5+ machines), community testing program |
| **Driver compartment isolation** | Ring-0 drivers with separate page tables require careful TLB management. | Start with simple MMIO-only drivers, validate with fault injection |
| **CFI on no_std** | LLVM CFI may need patches for bare-metal. Shadow stack requires ring-3 transitions. | Prototype on Linux first (kernel module), then port to ANKH |

---

## Appendix A — Current vs Target Score Card

| Subsystem | Current | P0 Target | P1 Target | P2 Target | P3 Target | S-Grade |
|-----------|---------|-----------|-----------|-----------|-----------|---------|
| Syscall safety | 5/10 | 8/10 | 9/10 | 10/10 | 10/10 | 10/10 |
| Capability enforcement | 5/10 | 8/10 | 9/10 | 10/10 | 10/10 | 10/10 |
| Panic recovery | 1/10 | 6/10 | 7/10 | 9/10 | 10/10 | 10/10 |
| Filesystem | 0/10 | 0/10 | 8/10 | 9/10 | 10/10 | 10/10 |
| SMP | 1/10 | 1/10 | 8/10 | 9/10 | 10/10 | 10/10 |
| Testing | 1/10 | 3/10 | 8/10 | 9/10 | 10/10 | 10/10 |
| Driver model | 2/10 | 3/10 | 8/10 | 9/10 | 10/10 | 10/10 |
| Hardware readiness | 3/10 | 4/10 | 8/10 | 9/10 | 10/10 | 10/10 |
| SMAP/SMEP/NX/W^X | 2/10 | 2/10 | 4/10 | 10/10 | 10/10 | 10/10 |
| KASLR | 0/10 | 0/10 | 0/10 | 10/10 | 10/10 | 10/10 |
| CFI | 0/10 | 0/10 | 0/10 | 10/10 | 10/10 | 10/10 |
| Process isolation | 3/10 | 5/10 | 7/10 | 10/10 | 10/10 | 10/10 |
| Logging | 2/10 | 3/10 | 5/10 | 7/10 | 10/10 | 10/10 |
| Crash dump | 0/10 | 2/10 | 4/10 | 6/10 | 10/10 | 10/10 |
| Performance counters | 0/10 | 0/10 | 0/10 | 5/10 | 10/10 | 10/10 |
| Security audit readiness | 0/10 | 0/10 | 2/10 | 5/10 | 10/10 | 10/10 |

## Appendix B — Key Architectural Decisions

| Decision | Rationale |
|----------|-----------|
| **ext2 as first filesystem** | Simple, well-documented, no journalling complexity for Phase 1. Graduate to ext4 or RedoxFS in Phase 2. |
| **Per-CPU run queues** | Work-stealing scheduler is simpler than load balancer, scales to 8-16 cores without complex migration logic. |
| **Driver compartments via separate page tables (Option B)** | Full userspace drivers require TLB flush on every driver call → 1-3µs overhead. Page-table switching is ~0.2µs. |
| **Shadow stack over Intel CET** | CET is widely available on recent Intel/AMD CPUs. CET shadow stack is hardware-accelerated (near-zero overhead). |
| **Serial console as primary observability channel** | Works without display hardware, survives panic (serial IRQ off → polling mode), trivial to capture in CI/logs. |
| **No dynamic driver loading / kernel modules** | Static linking for Phase 1-2. Module loading adds complexity (relocation, symbol resolution, ELF parsing) for ~1% boot-time flexibility gain. Add in Phase 3 if demanded. |

---

*This document is the single source of truth for ANKH's production hardening roadmap. All implementation work must reference this plan. Any deviation requires a documented amendment.*
