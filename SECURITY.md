# ANKH Kernel — Security Audit Baseline & Threat Model

> **Version**: 1.0 | **Date**: 2026-07-27 | **Target**: S-Grade Production/Enterprise

---

## 1. Threat Model

### 1.1 Assets

| Asset | Description | Criticality |
|-------|-------------|-------------|
| **Kernel memory** | All ring-0 code, data, page tables, capability tables, process structs | Critical |
| **User process memory** | Per-process page tables, user stack, code, data | High |
| **Capability tables** | Dynamic `CapTable` entries governing syscall authorization | Critical |
| **Filesystem** | VFS layer, ext2 inodes/block groups, block cache | High |
| **Hardware registers** | MSRs, port I/O, MMIO regions for PCI/ACPI/APIC | Critical |

### 1.2 Adversaries

| Adversary | Capabilities | Mitigation |
|-----------|-------------|------------|
| **Malicious user process** | Ring-3 code, can invoke any syscall | Capability enforcement, pointer validation, SMAP/SMEP |
| **Compromised driver** | Ring-0 code, MMIO access | IST isolation, separate stack regions (future: compartmentalization) |
| **Physical attacker** | RAM dump, PCIe DMA, cold boot | No disk encryption yet (Phase 4) |
| **Supply chain** | Malicious commits via CI/CD | Code review required, no unsigned binaries |

### 1.3 Trust Boundaries

```
        ┌──────────────────────┐
        │     Ring 0           │
        │  Kernel Core         │ ◄── Trust boundary 1
        │  (syscall, sched,    │
        │   VFS, cap, paging)  │
        ├──────────────────────┤
        │  Drivers             │ ◄── Trust boundary 2 (weak)
        │  (ATA, AHCI, PCI,    │     Same address space, ring 0
        │   ACPI, keyboard)    │
        ├──────────────────────┤
        │     Ring 3           │
        │  User Processes      │ ◄── Trust boundary 3
        │  (shell, app code)   │     SMAP/SMEP + capability gated
        └──────────────────────┘
```

---

## 2. Security Hardening Checklist

| Feature | Status | Location | Verification |
|---------|--------|----------|--------------|
| SMAP (EFLAGS.AC toggling) | ✅ | `src/arch/context.rs` — CLAC/STAC in context_switch, enter_user_mode | Boot-time CPU feature detect |
| SMEP (IA32_EFER.SMEP) | ✅ | `src/arch/context.rs` — EFER.SMEP set in init_syscall | Boot-time CPU feature detect |
| IA32_EFER.NXE (NX bit) | ✅ | `src/main.rs:157` — `efer \| 0x800` | Boot-time verify |
| KASLR (userspace layout) | ✅ | `src/kernel/aslr.rs` — RDTSC seed, LCG, randomize_offset/binary_base/heap_base/stack_base | Verified by code review |
| CFI (forward-edge) | ✅ | `src/kernel/cfi.rs` — hash-based indirect call validation + dual-cookie syscall dispatch | Verified by code review |
| Heap freelist randomization | ✅ | `src/kernel/heap.rs` — LCG with MAX_CANDIDATES=4, Knuth constants | Verified by code review |
| Heap allocation zeroing | ✅ | `src/kernel/heap.rs:105` — `write_bytes(ptr, 0, user_size)` after redzone | Verified by code review |
| Syscall pointer validation | ✅ | `src/arch/context.rs` — `validate_user_ptr()` gating all user pointer derefs | Boot-time syscall tests |
| Capability enforcement | ✅ | `src/kernel/capability.rs` + `src/kernel/syscall.rs` — `KERNEL_CAP_TABLE` checked per syscall | Verified by code review |
| Panic recovery (user) | ✅ | `src/main.rs:91-129` — user PID>1 → zombie + cleanup + yield | Boot-time fault injection |
| Panic recovery (kernel) | ✅ | `src/main.rs:131-141` — 5s watchdog → ACPI reboot | Verified by code review |
| IST stacks (DF/PF/GP/SF/NMI/MC) | ✅ | `src/arch/tss.rs` — dedicated stacks for double fault (#1), PF (#3), GP (#4), SF (#5), NMI (#2), MC (#6) | Verified by code review |
| Stack sentinel | ✅ | `src/arch/context.rs` — KSTACK_SIZE=0x4000 matches allocation | Verified by code review |
| Process isolation | ✅ | Per-process page tables, signal delivery (SIGSEGV/SIGILL/SIGFPE), process reaper | Verified by code review |
| Crash dump (registers + stack) | ✅ | `src/main.rs:61-112` — CR0/CR2/CR3/PID dump + RBP chain walk (16 frames) | Verified by code review |
| Performance counters | ✅ | `src/kernel/perfcounters.rs` — syscall/ctx_switch/pfault/IRQ/kalloc/pclaim atomic counters | Build verified |
| Structured logging | ✅ | Ring buffer (256 entries, 128B each, RDTSC timestamps), ERROR/WARN→serial, levels, `dump_logs()` | Verified by code review |
| Kernel image KASLR (PIE/PIC) | ❌ | Not yet implemented — kernel loads at fixed 0x100000 | Requires linker PIE support |
| Driver compartmentalization | ❌ | All drivers in ring 0, single address space | Phase 2, Item 4.5 of S-grade plan |
| Shadow stack (CET backward-edge CFI) | ❌ | Not yet implemented | Hardware CET expected on Intel 12th-gen+ |
| SBOM (software bill of materials) | ❌ | Not yet tracked per release | Phase 3, Item 5.4 |
| Fuzz CI pipeline | ⚠️ | QEMU harness exists (`test.ps1`/`test.sh`) but syscall fuzzing not automated | Phase 3, Item 5.4 |

---

## 3. CVE Reporting Process

### 3.1 Reporting a Vulnerability

If you believe you have found a security vulnerability in the ANKH kernel:

1. **Do NOT** open a public GitHub issue.
2. Send an email to the security team: **security@ankh-kernel.org** (placeholder — configure actual address)
3. Encrypt with the PGP key published on the ANKH website (key ID placeholder).
4. Include:
   - Description of the vulnerability
   - Steps to reproduce
   - Affected versions
   - Any proof-of-concept code

### 3.2 Response Timeline

| Phase | Duration | Description |
|-------|----------|-------------|
| Acknowledgment | 48 hours | Security team confirms receipt |
| Triage | 5 business days | Severity assessment, CVE assignment |
| Fix | 30 days (critical), 90 days (moderate) | Patch development |
| Disclosure | Coordinated with reporter | Public CVE + advisory |

### 3.3 Scope

The following are **in scope** for CVE reporting:
- Kernel privilege escalation
- Capability bypass
- Memory safety violations in kernel code
- SMAP/SMEP/CFI bypass techniques
- Heap exploitation against kernel allocator

The following are **out of scope**:
- User-space application bugs
- Documentation typos
- Theoretical attacks requiring unrealistic prerequisites

---

## 4. Fuzz Testing Status

- ✅ **QEMU test harness**: `test.ps1` (Windows) / `test.sh` (Unix) — automated QEMU boot + serial interaction
- ✅ **Kernel test suite**: `src/tests.rs` — 22+ tests across 10 categories (paging, heap, string, syscall, scheduler, etc.)
- ❌ **Syscall fuzzing CI**: Not yet implemented. Planned for Phase 3. The kernel exports `SYS_PERF_COUNTERS = 370` for observability.
- ❌ **Coverage tracking**: Not yet implemented. Target: ≥80% coverage on new code.

---

## 5. Security Feature Summary

| # | Feature | Status | Code Location | Test |
|---|---------|--------|--------------|------|
| 1 | SMAP/SMEP | ✅ | `src/arch/context.rs` | Boot CPU detect |
| 2 | NXE | ✅ | `src/main.rs:157` | MSR readback |
| 3 | KASLR (user) | ✅ | `src/kernel/aslr.rs` | Review |
| 4 | CFI | ✅ | `src/kernel/cfi.rs` | Review |
| 5 | Heap randomize | ✅ | `src/kernel/heap.rs` | Review |
| 6 | Heap zeroing | ✅ | `src/kernel/heap.rs:105` | Review |
| 7 | Pointer validation | ✅ | `src/arch/context.rs` | Boot syscall tests |
| 8 | Capability check | ✅ | `src/kernel/syscall.rs` | Review |
| 9 | Panic recovery | ✅ | `src/main.rs:60-142` | Boot test |
| 10 | IST stacks | ✅ | `src/arch/tss.rs` | Review |
| 11 | Stack sentinel | ✅ | `src/arch/context.rs` | Review |
| 12 | Signal delivery | ✅ | `src/arch/isr.rs` | Review |
| 13 | Crash dump | ✅ | `src/main.rs:61-112` | Review |
| 14 | Perf counters | ✅ | `src/kernel/perfcounters.rs` | Build verified |
| 15 | Structured log | ✅ | `src/kernel/log.rs` | Review |
| 16 | Kernel KASLR | ❌ | — | Future |
| 17 | Driver isolation | ❌ | — | Future |
| 18 | Shadow stack | ❌ | — | Future |
| 19 | SBOM | ❌ | — | Future |
| 20 | Fuzz CI | ⚠️ | `test.ps1`/`test.sh` | Future |

---

## 6. Operational Security

- **Serial console**: Primary observability channel, survives panic (polling mode)
- **Boot-time syscall tests**: 11 verification tests run before shell starts (in non-test mode)
- **Per-CPU data**: Accessed via GS segment, no cross-CPU pointer sharing for critical structs
- **Interrupt safety**: `cli`/`sti` discipline, IPI for TLB shootdown
- **Memory barriers**: `compiler_fence(Release)` on run-queue operations

---

*This document is updated with every major release. Last updated: 2026-07-27.*
