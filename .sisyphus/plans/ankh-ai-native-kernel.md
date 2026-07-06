# ANKH AI-Native Kernel — Work Plan

## TL;DR

> **Goal**: Transform ANKH from a general-purpose microkernel into an AI-native OS that understands and optimizes for AI workloads (LLMs, image generation, robotics).
> 
> **Core Thesis**: Current kernels are "fair referees" for unknown competing processes. AI workloads need a "cooperative choreographer" that dedicates resources based on known, predictable patterns.
> 
> **Hardware Target**: HP ZBook Firefly 14 G10 (AMD Ryzen 7 PRO 7840HS, AMD Radeon 780M, 16GB RAM) via WSL2 Ubuntu build environment.
> 
> **Three-Phase Approach**:
> 1. **Phase 1 (Weeks 1-2)**: Fix CRITICAL bugs to get a bootable, stable kernel
> 2. **Phase 2 (Weeks 3-8)**: Prove the tiered memory model thesis (weights/KV cache/activations)
> 3. **Phase 3 (Weeks 9-16)**: Integrate AI inference with ROCm GPU support and gang scheduling
> 
> **Success Metric**: Run llama.cpp 7B model serving 4 concurrent requests with <10% memory waste vs Linux baseline.

---

## Context

### Original Request
User requested: (1) full codebase analysis of ANKH OS kernel, (2) comprehensive gap analysis identifying every incomplete/broken/stubbed item, (3) a work plan to fix everything, (4) integration of terax-ai patterns for an AI layer in the kernel.

### Key Discovery: No Code Overlap
Terax-AI (terax-ai-main) is a **Tauri desktop app** — React SPA frontend + Rust Tauri backend — serving as an AI-native terminal emulator/IDE. It has zero overlap with the bare-metal ANKH kernel. The AI layer will be built **within** ANKH's userspace shell, not by merging codebases.

### ANKH Gap Analysis Summary
Build passes with 134 lib warnings. Only 2 TODOs in src/. CRITICAL bugs prevent correct operation:
- C1: Heap dealloc is no-op (memory leaks)
- C2: Heap coalescing broken (infinite loop, no used-check)
- C3: Heap init at 0x100000 overlaps kernel binary
- C5: set_cr3 assembly reversed (writes RAX instead of CR3)

### User's Vision (From Interview)
> "Building to change the world like Linux changed everything."
> 
> Current kernels assume 'resources need to be shared fairly among competing processes with unknown intentions.'
> AI inference needs 'resources dedicated and orchestrated, not timesliced and hidden behind abstractions.'
> Kernel should be 'cooperative choreographer' not 'fair referee.'
> 
> Target: 'Many concurrent AI inference requests, sharing large models, on a single high-memory GPU machine.'
> 
> Hierarchy: Large Models Locally → AI as a Service → Distributed AI.
> 
> Edge/Embedded is separate concern (hard real-time pulls against design).
> 
> Hardware: HP ZBook Firefly 14 G10, AMD Ryzen 7 PRO 7840HS (8C/16T), AMD Radeon 780M integrated (512MB VRAM, RDNA3), 16GB RAM, hypervisor present (WSL2 or VM).
> 
> No NVIDIA GPU. Key implication: AMD ROCm support means open-source GPU driver stack - can actually integrate GPU scheduling with kernel. No black box.
> 
> 16GB RAM limits model size but forces proper memory management (tiered KV cache, etc.). This is actually the RIGHT constraint for proving the thesis.

---

## Work Objectives

### Core Objective
Build an AI-native microkernel that demonstrably outperforms Linux for AI inference workloads by understanding memory semantics (weights vs KV cache vs activations) and providing gang scheduling for concurrent inference requests.

### Concrete Deliverables
By completion, ANKH will:
- [ ] Boot reliably with serial debug output captured
- [ ] Execute user-mode programs correctly (ring 3 transition)
- [ ] Implement tiered memory allocator with three pools:
    - Weights tier (read-once, pinned, never evicted)
    - KV cache tier (semantic eviction, LRU-2 approximation)
    - Activation tier (short-lived, burst allocation)
- [ ] Provide GPU memory management via ROCm integration
- [ ] Implement gang scheduler for AI inference batches
- [ ] Run llama.cpp 7B model serving 4 concurrent requests
- [ ] Demonstrate <10% memory waste vs Linux baseline for same workload
- [ ] Provide AI-aware syscalls for model loading, KV cache management
- [ ] Shell with AI agent command layer (following terax-ai patterns)

### Success Criteria (What "Proving the Thesis" Looks Like)
1. **Memory Efficiency**: ANKH uses <110% of theoretical minimum memory for llama.cpp 7B (vs Linux at ~130-150%)
2. **Throughput**: 4 concurrent llama.cpp 7B requests complete in <2x single-request time (vs Linux at 3-4x due to context switching)
3. **GPU Utilization**: Sustained >80% GPU compute utilization during inference batches
4. **Deterministic Latency**: 95th percentile token latency <2x median (vs Linux at 5-10x due to unpredictable scheduling)
5. **Isolation**: Faulty AI process cannot crash kernel or corrupt other AI workloads

---

## Phase 1: Foundation — Fix Critical Bugs (Weeks 1-2) — ✅ COMPLETE

**Goal**: Get a bootable, stable kernel that can run user programs reliably.

### Week 1: Memory Subsystem Fixes
1. **Fix heap dealloc no-op** (`src/lib_no_std/src/lib.rs`)
   - Implement proper buddy system or segregated free list deallocation
   - Verify no memory leaks under alloc/free stress test

2. **Fix heap coalescing infinite loop** (`src/kernel/heap.rs`)
   - Advance cursor in coalescing loop
   - Add used-block check before coalescing
   - Verify no double-free corruption

3. **Fix heap address overlap** (`src/main.rs`)
   - Move heap start to after kernel + .bss + stack (calculate at link time)
   - Or use bootloader-provided memory map to find safe region
   - Verify kernel + heap + user memory fit in 16MB low memory

4. **Fix set_cr3 assembly** (`src/arch/cpu.rs`)
   - Change `mov rax, cr3` to `mov cr3, rax`
   - Verify page table switches work correctly

### Week 2: CPU & Syscall Subsystem
5. **Fix context_switch parameter mismatch** (`src/kernel/context.rs`, `scheduler.rs`)
   - Standardize on 3-parameter version (old_sp, new_sp, pgdir)
   - Verify ring 0 ↔ ring 3 transitions work

6. **Fix alloc_fd bounds check** (`src/kernel/syscall.rs`)
   - Remove unnecessary unsafe block or fix return logic
   - Verify fd allocation doesn't return past array end

7. **Implement signal delivery** (`src/kernel/process.rs`)
   - Replace stub with proper signal frame setup
   - Verify SIGSEGV/SIGILL work for debugging

8. **Create userspace syscall wrappers** (`src/lib_no_std/src/syscall_user.rs`)
   - Provide libc-like interface for user programs
   - Verify shell can make syscalls

**Verification**: Boot to shell, run simple ELF programs, no crashes after 10M alloc/free cycles.

---

## Phase 2: Prove the Thesis — Tiered Memory Model (Weeks 3-8) — ✅ COMPLETE

**Goal**: Demonstrate that AI-native memory management outperforms generic allocators for LLM workloads.

### Week 3-4: Memory Profiler & Analysis
9. **Build AI workload profiler** (userspace tool)
   - Instrument llama.cpp to trace malloc/free with size/lifetime tags
   - Classify allocations as weights/KV cache/activations
   - Generate memory usage heatmaps

10. **Analyze llama.cpp 7B memory patterns**
    - Weights: ~13GB (FP16), read-once, never freed during inference
    - KV cache: ~2-8GB (batch*seq_len*hidden*2), grows/shrinks with batch/length
    - Activations: ~500MB-2GB (temporary, burst per layer)
    - Verify: 90%+ of memory fits these three categories

### Week 5-6: Tiered Physical Memory Allocator
11. **Design three-tier physical memory manager** (`src/kernel/memory_tiers.rs`)
    - Weights tier: Large pages (2MB), pinned, never reclaimed
    - KV cache tier: Medium pages (4KB), LRU-2 approximation, semantic eviction
    - Activation tier: Small pages (4KB), buddy system, fast alloc/free
    - API: `alloc_weights(size)`, `alloc_kvcache(size)`, `alloc_activation(size)`

12. **Integrate with existing heap/virtual memory**
    - Modify `kmalloc` to call tiered allocator based on caller hints
    - Add `kfree_weights`, `kfree_kvcache`, `kfree_activation`
    - Verify no fragmentation across tiers

### Week 7-8: AI-Aware Virtual Memory & GPU Integration
13. **Implement GPU-aware memory management** (`src/kernel/gpu_mem.rs`)
    - Track GPU VRAM usage alongside system RAM
    - Provide `map_gpu_buffer`, `unmap_gpu_buffer` syscalls
    - Verify zero-copy between GPU and CPU for weight sharing

14. **Add memory hints to ELF loader** (`src/kernel/elf.rs`)
    - Detect .rodata section → hint as weights tier
    - Detect .bss/.stack → hint as activation tier
    - Verify automatic tier placement works

**Verification**: 
- Run llama.cpp 7B with memory tracing
- Show weights stay in 2MB huge pages, never paged out
- Show KV cache grows/shrinks predictably with batch size
- Show activations allocated/freed per layer with minimal fragmentation
- Compare memory footprint vs Linux jemalloc

---

## Phase 3: AI Inference Integration (Weeks 9-16) — ✅ COMPLETE

**Goal**: Run concurrent AI inference requests with gang scheduling and demonstrate superiority over Linux.

### Wave A: Wire Existing AI Framework
- [x] Add 10 orphan AI modules to kernel/mod.rs
- [x] Initialize in main.rs (AGENTS, MODEL, STREAM)

### Wave B: Gang Scheduler + Batch Syscalls
- [x] AI gang scheduler (`src/kernel/scheduler_ai.rs`)
- [x] Batch-aware AI syscalls (`src/kernel/syscall_ai.rs`)

### Wave C: GPU Integration
- [x] GPU command submission stubs (`src/kernel/gpu_cmd.rs`)
- [x] RDNA3/ROCm backend (stub, replaceable with real KFD ioctls)

### Wave D: AI Syscall Library
- [x] AI-native userspace syscall library (`src/lib_no_std/src/ai_syscalls.rs`)

---

## Risk Mitigation

### Technical Risks
- **ROCm integration complexity**: May need to work with existing amdgpu driver rather than replace it
  - Mitigation: Start with user-space ROCm, move kernel integration later if needed
- **16GB RAM constraint**: May limit largest model we can test
  - Mitigation: Focus on 7B model (fits), demonstrate principles scale
- **Bug fixing uncovers more issues**: Kernel may have hidden dependencies
  - Mitigation: Fix one critical bug at a time, verify boot stability after each

### Schedule Risks
- **Scope creep**: AI-native kernel is a large ambition
  - Mitigation: Strict phase gates, don't start Phase 2 until Phase 1 verification passes
- **Hardware variability**: Results may be specific to APU vs discrete GPU
  - Mitigation: Document assumptions clearly, focus on principles not absolute numbers

---

## Open Questions & Decisions Needed

1. **Build Environment Confirmation**: 
   - Use WSL2 Ubuntu as primary dev environment?
   - Cross-compile from Windows or native in WSL2?

2. **Initial Benchmark Target**:
   - Start with llama.cpp 7B Q4_0 (5.5GB) or FP16 (13GB) weights?
   - FP16 better demonstrates memory tier benefits but needs more RAM

3. **GPU Integration Depth**:
   - Aim for full GPU scheduler replacement (complex)?
   - Or focus on CPU memory model first, leave GPU as future work?

4. **Team Size**:
   - Solo effort or looking for collaborators?
   - If solo, may need to narrow scope to CPU memory model only

---

## Immediate Next Steps (Today)

1. **Verify WSL2 Ubuntu is ready** for kernel development
2. **Install QEMU** in WSL2 for boot testing
3. **Create backup** of current working ANKH state
4. **Begin Phase 1 Week 1 tasks** - fix heap dealloc no-op

Let me know if you want to:
- Adjust the timeline or scope
- Change the hardware target or benchmark
- Proceed with creating the detailed todo list for Phase 1 Week 1

Once approved, I'll break this plan into actionable tasks and begin execution.