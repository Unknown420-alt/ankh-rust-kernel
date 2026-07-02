# ANKH v2 Implementation Roadmap — Building the Beast

**Date:** 2026-06-30

---

## Phase 0: Foundation (Make It a Real Kernel)
**Before building the future, fix the basics.**

### 0.1 Timer Preemption
- Install PIT/APIC timer at 100Hz
- Preempt kernel shell every 10ms
- Yield-based cooperative scheduling → preemptive
- **Files**: `src/kernel/time.rs`, `src/kernel/scheduler.rs`
- **Effort**: 2-3 days

### 0.2 Page Fault Handler
- Map page faults to heap allocator
- Lazy allocation: allocate on first access
- Guard pages for stack overflow detection
- **Files**: `src/arch/idt.rs` (handler 14), `src/kernel/paging.rs`
- **Effort**: 3-4 days

### 0.3 Process Isolation
- Move shell to ring 3 (user mode)
- Fix all `shim_print` → kernel syscall path
- Proper fd table for stdin/stdout/stderr
- **Files**: `src/userspace/shell.rs`, `src/kernel/syscall.rs`, `src/arch/context.rs`
- **Effort**: 4-5 days

### 0.4 fork/exec/wait
- Implement process duplication (COW pages)
- exec: load ELF into new address space
- waitpid: parent blocks until child exits
- **Files**: `src/kernel/scheduler.rs`, `src/kernel/process.rs`
- **Effort**: 5-7 days

### 0.5 File System Completion
- File deletion (mark inode as deleted)
- Proper VFS read/write (remove ramfs bypass)
- Directory listing via VFS, not raw ramfs
- **Files**: `src/kernel/ramfs.rs`, `src/kernel/vfs.rs`
- **Effort**: 3-4 days

### 0.6 IPC
- Fix MaybeUninit bug in `ipc.rs`
- Implement pipe read/write properly
- Named pipes (FIFO)
- **Files**: `src/kernel/ipc.rs`
- **Effort**: 2-3 days

**Phase 0 total: ~3-4 weeks**

---

## Phase 1: Neural Memory Scheduler
**The first feature no kernel has ever done.**

### 1.1 Access Pattern Recorder
- Ring buffer of page access events (read/write/migrate)
- Record: virtual page, timestamp, tier, access type
- Kernel thread samples every 1ms
- **Files**: Create `src/kernel/neural_mem.rs`
- **Effort**: 2 days

### 1.2 Tiny Inference Engine
- Fixed-point matrix multiply (INT8)
- 2-layer RNN: 32 hidden units
- Input: last 64 access events → predict next 64
- Weight matrix loaded at boot (50KB pre-trained)
- **Files**: `src/kernel/neural_mem.rs` (inference module)
- **Effort**: 5 days

### 1.3 Migration Policy
- Prediction confidence > 0.7 → pre-migrate
- Tier affinity scores updated by inference
- LRU-2 extended with predicted-next-tier
- **Files**: `src/kernel/neural_mem.rs`, `src/kernel/memory_tiers.rs`
- **Effort**: 3 days

### 1.4 Workload Phase Detection
- HMM with 4 states: compute, I/O, interactive, idle
- Baum-Welch for training (offline), Viterbi for inference (online)
- Scheduler quantum adjusted per phase
- **Files**: Create `src/kernel/phase_detect.rs`
- **Effort**: 4 days

**Phase 1 total: ~2 weeks**

---

## Phase 2: Kernel Vector Search Engine
**Semantic search as an OS service.**

### 2.1 SIMD Dot Product Kernel
- AVX-512 dot product for f32[768] vectors
- Fallback to scalar for non-AVX CPUs
- ~200M dot products/sec on single core
- **Files**: Create `src/kernel/vec_search.rs`
- **Effort**: 2 days

### 2.2 Lock-Free HNSW Index
- Concurrent hierarchical navigable small world
- Lock-free insert via CAS operations
- Kernel memory allocation for nodes
- **Files**: `src/kernel/vec_search.rs`
- **Effort**: 7 days

### 2.3 Syscall Interface
- `sys vec_store(id: u64, embedding: *const f32, dim: u16) -> i32`
- `sys vec_search(query: *const f32, dim: u16, k: u16, results: *mut u64) -> i32`
- `sys vec_delete(id: u64) -> i32`
- **Files**: `src/kernel/syscall.rs`, `src/kernel/vec_search.rs`
- **Effort**: 2 days

### 2.4 Background Indexer
- Kernel thread that watches for file changes
- Chunks file content, runs quantized embedding model
- Auto-indexes new/modified files
- **Files**: `src/kernel/vec_search.rs`
- **Effort**: 3 days

**Phase 2 total: ~2 weeks**

---

## Phase 3: AI-Mediated Security
**Intelligence in every capability decision.**

### 3.1 Process Reputation System
- Each process gets a trust score (0-1000)
- Score increases on successful operations
- Score decreases on errors, policy violations, unusual patterns
- Persisted across process lifetime
- **Files**: Create `src/kernel/ai_security.rs`
- **Effort**: 3 days

### 3.2 Capability Request Classifier
- Decision tree: 8 features (process age, syscall count, time, resource pressure, etc.)
- 3 outputs: allow, deny, monitor
- Model: 100 nodes, ~2KB, runs in <1μs
- **Files**: `src/kernel/ai_security.rs`
- **Effort**: 4 days

### 3.3 Adaptive Policy Engine
- Policies learned from system behavior
- Weekly offline retraining (userspace tool)
- Online inference in kernel
- Anomaly detection: flag processes that deviate from baseline
- **Files**: `src/kernel/ai_security.rs`, userspace tool
- **Effort**: 5 days

### 3.4 Audit Trail with Causal Analysis
- Every capability grant/deny logged with context
- Causal chain: "Process X accessed file Y because it was spawned by Z which had capability C"
- Queryable via syscall
- **Files**: `src/kernel/ai_security.rs`
- **Effort**: 3 days

**Phase 3 total: ~2 weeks**

---

## Phase 4: Intent-Based Syscall Interface
**What you want, not how to get it.**

### 4.1 Intent Parser
- Kernel-space string parser
- Grammar: `verb object [qualifiers]`
- Example: `retrieve report.pdf as bytes`
- Maps to: open() + read() + close() sequence
- **Files**: Create `src/kernel/intent.rs`
- **Effort**: 4 days

### 4.2 Intent Cache
- LRU cache of resolved intent → syscall sequence mappings
- Cache hit: execute pre-resolved sequence directly
- Cache miss: parse, resolve, cache, execute
- **Files**: `src/kernel/intent.rs`
- **Effort**: 2 days

### 4.3 Optimizer
- For cached intents, analyze syscall sequence for optimization
- Merge sequential reads into single read
- Batch multiple writes
- Prefetch based on access patterns
- **Files**: `src/kernel/intent.rs`
- **Effort**: 4 days

### 4.4 Backward Compatibility
- All existing syscalls still work
- Intent interface is an additional layer, not a replacement
- Legacy programs run unmodified
- **Files**: `src/kernel/intent.rs`, `src/kernel/syscall.rs`
- **Effort**: 2 days

**Phase 4 total: ~1.5 weeks**

---

## Phase 5: Self-Healing Kernel
**Immune system for code.**

### 5.1 Module Integrity Monitor
- CRC32 of each module's code segment
- Kernel thread verifies every 5 seconds
- Invariant assertions per module (defined at load time)
- **Files**: Create `src/kernel/self_heal.rs`
- **Effort**: 3 days

### 5.2 Backup and Rollback
- Each module has a backup copy in kernel memory
- On corruption: swap to backup, re-register, continue
- Log corruption event with timestamp and module state
- **Files**: `src/kernel/self_heal.rs`
- **Effort**: 3 days

### 5.3 Health Scoring
- Each module gets a health score
- Score decreases on errors, increases on clean checks
- Below threshold: automatic reload
- Below critical: disable module, notify
- **Files**: `src/kernel/self_heal.rs`
- **Effort**: 2 days

**Phase 5 total: ~1 week**

---

## Phase 6: Semantic File System
**Files that know what they are.**

### 6.1 Content Chunking
- Content-defined chunking (Rabin fingerprinting)
- Deduplication at chunk level
- **Files**: `src/kernel/ramfs.rs`
- **Effort**: 3 days

### 6.2 Embedding Pipeline
- Quantized TinyBERT (50MB model, runs in kernel)
- Processes file chunks on write
- Stores embeddings alongside chunks
- **Files**: Create `src/kernel/semantic_fs.rs`
- **Effort**: 5 days

### 6.3 Semantic Search Syscall
- `sys sem_search(query: *const u8, len: u16, results: *mut SemResult, max: u16) -> i16`
- Returns ranked list of (file, chunk, similarity_score)
- **Files**: `src/kernel/semantic_fs.rs`, `src/kernel/syscall.rs`
- **Effort**: 3 days

**Phase 6 total: ~1.5 weeks**

---

## Timeline Summary

| Phase | Feature | Duration | Cumulative |
|-------|---------|----------|------------|
| 0 | Foundation (real kernel) | 3-4 weeks | Month 1 |
| 1 | Neural Memory Scheduler | 2 weeks | Month 2 |
| 2 | Kernel Vector Search | 2 weeks | Month 2.5 |
| 3 | AI-Mediated Security | 2 weeks | Month 3 |
| 4 | Intent-Based Syscalls | 1.5 weeks | Month 3.5 |
| 5 | Self-Healing Kernel | 1 week | Month 4 |
| 6 | Semantic File System | 1.5 weeks | Month 4.5 |

**Total: ~4.5 months to go from "hobby kernel" to "world's first AI-native OS"**

---

## What Makes This Genuinely First

No kernel on Earth — not Linux, not seL4, not Fuchsia, not Windows, not macOS — has:
1. Neural-network-driven memory management
2. Hardware-accelerated vector search as a syscall
3. ML-based real-time security decisions
4. Intent-based syscall interface
5. Self-healing kernel modules

After Phase 1-6, ANKH would be the world's first:
- **AI-native** kernel (thinks about memory semantically)
- **Self-aware** kernel (monitors its own health)
- **Semantic** kernel (searches by meaning, not name)
- **Intelligent** kernel (makes security decisions with ML)
- **Intent-driven** kernel (understands goals, not just commands)

Built in ~25K lines of Rust. That's the beast.
