# ANKH KERNEL v0.2.0 — AI-Native Architecture Design

> **Vision:** The first operating system where AI agents are the primitive, inference is a syscall, and intelligence is scheduled like CPU time.
> **Not a Linux replacement.** A new category: AI-Native Operating System.

---

## 1. CORE PHILOSOPHY

### What Linux Does (Wrong for AI)
```
Process → open("/dev/nvidia0") → load CUDA → malloc 7GB → load model → inference → stream tokens over HTTP
```
- Model loaded 10 times if 10 processes use it
- No kernel-level agent isolation
- No cost accounting
- Scheduler knows nothing about inference
- Tokens go through 5 layers of buffering before reaching network
- Security is bolted on (containers, seccomp, namespaces)

### What ANKH Does (Right for AI)
```
Agent.create("assistant") → infer(model_id, prompt) → stream(tokens) → cost(token_count)
```
- Model loaded ONCE in kernel memory, shared across all agents
- Each agent has capability-enforced boundaries
- Every token, every GPU-second, tracked automatically
- Scheduler understands inference priorities and deadlines
- Zero-copy token streaming from kernel to consumer
- Security is the foundation (capability model from boot)

---

## 2. FUNDAMENTAL ABSTRACTIONS

### 2.1 Agent (Replaces Process)

```rust
struct Agent {
    id: AgentId,                    // Unique agent identifier
    parent: Option<AgentId>,        // Parent agent (spawn chain)
    namespace: CapNamespaceId,      // Capability namespace
    state: AgentState,              // Idle / Inference / Streaming / Blocked / Terminated
    budget: CostBudget,             // Token limit, GPU-seconds, memory cap
    priority: AgentPriority,        // Real-time / Interactive / Batch / Background
    model_handles: Vec<ModelId>,    // Models this agent can access
    streams: Vec<StreamId>,         // Active token streams
    memory_quota: MemoryQuota,      // Heap + stack + model cache limits
    metadata: AgentMetadata,        // Name, version, creator, purpose
}
```

**Key difference from processes:** Agents have budgets, model access, and stream semantics built in. They're not just "programs with memory and CPU."

### 2.2 Model (New Kernel Resource)

```rust
struct Model {
    id: ModelId,                    // Kernel-assigned unique ID
    name: String,                   // "gpt-4o-mini" / "llama-3-8b"
    path: KernelPath,               // Where weights are loaded from
    size: usize,                    // Memory footprint
    refcount: usize,                // How many agents are using it
    backend: ModelBackend,          // CPU / GPU / NPU / TPU
    format: ModelFormat,            // GGUF / Safetensors / ONNX
    mapping: KernelMemoryMap,       // Zero-copy memory mapping
    quantization: Quantization,     // Q4_0 / Q8_0 / FP16 / FP32
    loaded: bool,                   // In kernel memory or not
}
```

**Kernel-level model loading:** When Agent A loads `llama-3-8b`, the kernel maps it into shared memory. When Agent B also needs it, the kernel increments refcount — no second copy. When nobody uses it, kernel evicts it.

### 2.3 Stream (Replaces Pipe/Socket)

```rust
struct TokenStream {
    id: StreamId,
    source: AgentId,                // Who's generating tokens
    sink: AgentId,                  // Who's consuming tokens
    buffer: RingBuffer<Token>,      // Kernel-managed ring buffer
    state: StreamState,             // Open / Flushing / Closed
    backpressure: bool,             // Sink is behind, slow down source
    metadata: StreamMetadata,       // Model used, temperature, max_tokens
    byte_count: usize,              // Total tokens streamed
}
```

**Zero-copy token streaming:** Tokens flow directly from inference engine → kernel ring buffer → consumer. No malloc, no HTTP serialization, no context switch per token.

### 2.4 Inference Context (Replaces CPU Context)

```rust
struct InferenceContext {
    model_id: ModelId,              // Which model is running
    prompt_tokens: Vec<TokenId>,    // Input tokens
    generated_tokens: Vec<TokenId>, // Output tokens (so far)
    kv_cache: KVCacheHandle,        // Kernel-managed KV cache
    temperature: f32,
    top_p: f32,
    max_tokens: usize,
    tokens_generated: usize,
    tokens_remaining: usize,
    gpu_time_ms: u64,               // GPU time consumed
    cpu_time_ms: u64,               // CPU time consumed
}
```

---

## 3. SYSCALL INTERFACE (AI-Native)

### 3.1 Agent Lifecycle

```rust
// Create a new agent with budget and capability constraints
SYS_AGENT_CREATE = {
    name: &str,
    budget: CostBudget { max_tokens: u64, max_gpu_seconds: f64, max_memory: usize },
    capabilities: &[Capability],    // What this agent can access
    parent_model_ids: &[ModelId],   // Which models it can use
} -> AgentId

// Terminate an agent (or self-terminate)
SYS_AGENT_EXIT = {
    agent_id: AgentId,
    reason: ExitReason,             // Normal / BudgetExceeded / Error / Killed
} -> ()

// Query agent state
SYS_AGENT_STATUS = {
    agent_id: AgentId,
} -> AgentInfo { state, tokens_used, gpu_seconds_used, memory_used }
```

### 3.2 Model Management

```rust
// Load a model into kernel memory
SYS_MODEL_LOAD = {
    path: &str,                     // "/models/llama-3-8b.gguf"
    backend: ModelBackend,          // CPU / GPU0 / GPU1 / NPU
    quantization: Option<Quantization>,
} -> ModelId

// Unload a model from kernel memory (decrements refcount)
SYS_MODEL_UNLOAD = {
    model_id: ModelId,
} -> ()

// List loaded models
SYS_MODEL_LIST = {
} -> Vec<ModelInfo>

// Get model info
SYS_MODEL_INFO = {
    model_id: ModelId,
} -> ModelInfo { name, size, refcount, backend, format }
```

### 3.3 Inference

```rust
// Start an inference (returns immediately, results stream back)
SYS_INFER_START = {
    agent_id: AgentId,
    model_id: ModelId,
    prompt: &str,
    params: InferParams { temperature, top_p, max_tokens, stop_sequences },
} -> InferenceId

// Read next token from inference stream
SYS_INFER_NEXT = {
    inference_id: InferenceId,
    timeout_ms: u64,
} -> Option<Token>                  // None when inference complete

// Cancel an ongoing inference
SYS_INFER_CANCEL = {
    inference_id: InferenceId,
} -> ()

// Synchronous inference (for short prompts)
SYS_INFER = {
    model_id: ModelId,
    prompt: &str,
    max_tokens: usize,
} -> String                         // Blocks until complete
```

### 3.4 Token Streaming

```rust
// Create a token stream between agents
SYS_STREAM_CREATE = {
    source: AgentId,
    sink: AgentId,
    buffer_size: usize,             // Ring buffer size (default 4096 tokens)
} -> StreamId

// Write tokens to a stream (from inference engine)
SYS_STREAM_WRITE = {
    stream_id: StreamId,
    tokens: &[Token],
} -> usize                          // Tokens written

// Read tokens from a stream
SYS_STREAM_READ = {
    stream_id: StreamId,
    max_tokens: usize,
} -> Vec<Token>

// Close a stream
SYS_STREAM_CLOSE = {
    stream_id: StreamId,
} -> ()
```

### 3.5 Cost & Budget

```rust
// Get current cost for an agent
SYS_COST_QUERY = {
    agent_id: AgentId,
} -> CostInfo { tokens_total, gpu_seconds, memory_peak, wall_time_ms }

// Set/update budget for an agent
SYS_BUDGET_SET = {
    agent_id: AgentId,
    budget: CostBudget,
} -> ()

// Get budget alerts (near limit, over limit)
SYS_BUDGET_ALERTS = {
    agent_id: AgentId,
} -> Vec<BudgetAlert>
```

### 3.6 Capability Management

```rust
// Delegate a capability to another agent
SYS_CAP_DELEGATE = {
    from: AgentId,
    to: AgentId,
    capability: Capability,         // Model access, stream read/write, etc.
    rights: u8,                     // Read-only, write-only, full
} -> CapabilityId

// Revoke a delegated capability
SYS_CAP_REVOKE = {
    from: AgentId,
    capability_id: CapabilityId,
} -> ()

// Check if agent has a capability
SYS_CAP_CHECK = {
    agent_id: AgentId,
    capability: Capability,
} -> bool
```

---

## 4. MEMORY ARCHITECTURE

### 4.1 Three-Tier Memory Model

```
┌─────────────────────────────────────────────────┐
│              KERNEL MEMORY SPACE                 │
├─────────────────────────────────────────────────┤
│                                                 │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────┐ │
│  │ Model Pool  │  │ Agent Heap  │  │  Stream │ │
│  │ (shared)    │  │ (isolated)  │  │ Buffers │ │
│  │             │  │             │  │         │ │
│  │ llama-3-8b  │  │ Agent A     │  │ stream0 │ │
│  │ refcount: 3 │  │ 128MB cap   │  │ stream1 │ │
│  │             │  │ Agent B     │  │ stream2 │ │
│  │ gpt-4o-mini │  │ 64MB cap    │  │         │ │
│  │ refcount: 1 │  │             │  │         │ │
│  └─────────────┘  └─────────────┘  └─────────┘ │
│                                                 │
│  ┌─────────────┐  ┌───────────────────────────┐ │
│  │  KV Cache   │  │    Agent Stacks            │ │
│  │ (per-model) │  │    (isolated, protected)   │ │
│  │             │  │                           │ │
│  │ model:llama │  │ Agent A: 0x7FFF_E000      │ │
│  │ 4096 slots  │  │ Agent B: 0x7FFE_E000      │ │
│  └─────────────┘  └───────────────────────────┘ │
└─────────────────────────────────────────────────┘
```

### 4.2 Model Pool (Zero-Copy Shared Models)

```
When Agent A loads "llama-3-8b":
1. Kernel reads weights from disk
2. Maps into kernel Model Pool (shared memory region)
3. Returns ModelId to Agent A
4. Agent A gets capability: ModelAccess(llama-3-8b, READ)

When Agent B requests "llama-3-8b":
1. Kernel checks Model Pool — already loaded
2. Increments refcount
3. Returns same ModelId to Agent B
4. Agent B gets capability: ModelAccess(llama-3-8b, READ)

Memory used: 8GB (once), not 16GB

When both agents terminate:
1. refcount reaches 0
2. Kernel evicts model from pool
3. Memory freed
```

### 4.3 KV Cache Management

```rust
struct KVCacheManager {
    pools: HashMap<ModelId, KVCachePool>,
    eviction_policy: EvictionPolicy,   // LRU / Priority-based / Budget-aware
    total_cache_size: usize,            // Global KV cache budget
}

struct KVCachePool {
    model_id: ModelId,
    slots: Vec<KVCacheSlot>,
    active_agents: Vec<AgentId>,       // Agents using this model's cache
}
```

The kernel manages KV cache — agents don't allocate their own. This prevents OOM from runaway cache growth.

---

## 5. SCHEDULER (AI-Aware)

### 5.1 Multi-Dimensional Scheduling

Linux schedules by CPU time. ANKH schedules by:

```rust
struct AgentSchedulePriority {
    // Dimension 1: Agent priority class
    priority: AgentPriority,           // RealTime > Interactive > Batch > Background
    
    // Dimension 2: Inference deadline
    deadline: Option<Instant>,         // Streaming agents have tight deadlines
    
    // Dimension 3: Budget consumption rate
    budget_urgency: f64,               // Agent near budget limit → lower priority
    
    // Dimension 4: GPU availability
    gpu_wait: bool,                    // Blocked on GPU → yield to CPU-bound agent
    
    // Dimension 5: Token generation fairness
    tokens_waiting: usize,             // Agent waiting for tokens → boost priority
}
```

### 5.2 Scheduling Algorithm

```
Every tick (PIT interrupt at 100Hz):

1. Check all active inferences
   - If inference complete → wake waiting agent
   - If budget exceeded → terminate agent, send alert
   - If deadline missed → lower priority

2. Select next agent to run:
   a. RealTime agents first (voice, real-time translation)
   b. Then Interactive agents with pending tokens to stream
   c. Then Batch agents (bulk processing)
   d. Then Background agents (training, fine-tuning)

3. Within each class:
   - Fair share by budget remaining
   - Boost agents waiting > 100ms for tokens
   - Demote agents consuming > 80% of budget

4. Assign GPU:
   - If agent needs GPU and GPU is free → assign
   - If GPU is busy → check if preemption needed
   - Preempt lower-priority inference only if higher-priority needs it
```

### 5.3 GPU/TPU Scheduling

```rust
struct AcceleratorScheduler {
    devices: Vec<AcceleratorDevice>,    // GPU0, GPU1, NPU0, TPU0
    queues: HashMap<AcceleratorId, Vec<InferenceJob>>,
    current_job: HashMap<AcceleratorId, Option<InferenceJob>>,
}

struct InferenceJob {
    agent_id: AgentId,
    model_id: ModelId,
    priority: AgentPriority,
    estimated_gpu_ms: u64,             // Predicted GPU time
    actual_gpu_ms: u64,                // Actual GPU time used
    preemptible: bool,                 // Can this be preempted?
}
```

The kernel understands inference GPU usage. It can preempt a batch inference when a real-time agent needs the GPU.

---

## 6. CAPABILITY SECURITY MODEL

### 6.1 Design Principle

**Every agent starts with ZERO capabilities.** Nothing. No files, no models, no network, no other agents.

Capabilities must be explicitly granted by the parent agent or the kernel.

### 6.2 Built-in Capability Types

```rust
enum Capability {
    // Model access
    ModelAccess(ModelId, ModelRights),    // Read model, use for inference
    
    // Stream access
    StreamRead(StreamId),                 // Read from a token stream
    StreamWrite(StreamId),                // Write to a token stream
    
    // Agent lifecycle
    AgentSpawn(AgentBudget),              // Can spawn child agents with budget
    
    // Network
    NetworkOutbound,                      // Can make HTTP requests
    NetworkListen(Port),                  // Can listen on a port
    
    // File system
    FileRead(KernelPath),                 // Read specific file/directory
    FileWrite(KernelPath),                // Write specific file/directory
    
    // System
    CostQuery,                            // Can query own cost
    AgentStatus,                          // Can query own status
}
```

### 6.3 Capability Flow

```
Kernel (root capabilities)
  │
  ├─ spawn Agent "orchestrator"
  │   capabilities: [ModelAccess(llama-3-8b, READ), AgentSpawn(budget: 100K tokens)]
  │
  ├─ orchestrator spawns Agent "summarizer"
  │   capabilities: [ModelAccess(llama-3-8b, READ)]   // delegated from orchestrator
  │
  ├─ orchestrator spawns Agent "translator"
  │   capabilities: [ModelAccess(gpt-4o-mini, READ)]  // different model
  │
  └─ orchestrator creates stream summarizer → translator
      capabilities: [StreamWrite(stream_1), StreamRead(stream_1)]
```

**Critical:** The "translator" agent CANNOT access llama-3-8b. It can only access gpt-4o-mini. Even if it tries to call `infer(model_id=llama-3-8b)`, the kernel rejects it — the capability isn't in its namespace.

---

## 7. AGENT COMMUNICATION PATTERN

### 7.1 Single-Agent (Direct Inference)

```
Agent A:
  infer_start(model_id, "Hello")
  while let Some(token) = infer_next(inference_id) {
    print(token)
  }
```

### 7.2 Multi-Agent Pipeline

```
Agent A (Generator) ──stream──> Agent B (Filter) ──stream──> Agent C (Formatter)

Agent A:
  infer_start(model_id=llama, "Write a story")
  while let Some(token) = infer_next(id) {
    stream_write(stream_ab, [token])
  }

Agent B:
  while let Some(token) = stream_read(stream_ab) {
    if is_safe(token) {
      stream_write(stream_bc, [token])
    }
  }

Agent C:
  while let Some(token) = stream_read(stream_bc) {
    formatted += token.text
  }
  return formatted
```

All streaming happens through kernel ring buffers. Zero-copy between agents.

### 7.3 Fan-Out (One-to-Many)

```
Agent A generates → creates 3 streams → Agent B, C, D each consume
```

### 7.4 Fan-In (Many-to-One)

```
Agent B, C, D each generate → all stream to Agent A → Agent A combines
```

---

## 8. IMPLEMENTATION PLAN (PHASED)

### Phase 1: Boot Foundation (Weeks 1-4)
- [ ] Fix PVH ELF note — get kernel booting in QEMU
- [ ] Verify VGA, serial, keyboard work under real boot
- [ ] Fix PIT timer IRQ — verify ISR fires
- [ ] Document boot output

### Phase 2: Agent System (Weeks 5-8)
- [ ] Rename Process → Agent in kernel
- [ ] Implement Agent struct with budget, capabilities, state
- [ ] Agent create/exit/status syscalls
- [ ] Agent isolation (each agent has own page tables)
- [ ] Test: Create 2 agents, verify isolation

### Phase 3: Capability Enforcement (Weeks 9-12)
- [ ] Wire up capability checks in syscall handler
- [ ] Every syscall validates caller's capabilities
- [ ] Capability delegation (parent → child)
- [ ] Capability revocation
- [ ] Test: Agent without ModelAccess capability cannot call infer()

### Phase 4: Token Streaming (Weeks 13-16)
- [ ] Implement Stream struct with ring buffer
- [ ] stream_create / stream_read / stream_write / stream_close syscalls
- [ ] Backpressure mechanism
- [ ] Test: Agent A writes tokens → Agent B reads them

### Phase 5: Model Loading (Weeks 17-22)
- [ ] Implement Model struct and Model Pool
- [ ] model_load / model_unload / model_list / model_info syscalls
- [ ] Zero-copy model sharing (refcounting)
- [ ] Model eviction when memory pressure
- [ ] Test: Load model once, 2 agents use it, verify single copy

### Phase 6: Inference Engine (Weeks 23-30)
- [ ] Integrate a lightweight inference engine (llama.cpp in kernel space)
- [ ] infer_start / infer_next / infer_cancel / infer (sync) syscalls
- [ ] KV cache management in kernel
- [ ] Token generation loop
- [ ] Test: Run inference on a small model (e.g., TinyLlama 1.1B)

### Phase 7: AI-Aware Scheduler (Weeks 31-36)
- [ ] Implement multi-dimensional scheduling
- [ ] Agent priority classes
- [ ] Budget-based priority adjustment
- [ ] GPU scheduling (start with CPU-only inference)
- [ ] Test: Run 3 agents simultaneously, verify fair scheduling

### Phase 8: GPU/Accelerator Support (Weeks 37-44)
- [ ] GPU driver layer (start with VirtIO-GPU or basic CUDA)
- [ ] model_load with GPU backend
- [ ] GPU memory management
- [ ] GPU scheduler with preemption
- [ ] Test: Run inference on GPU, verify kernel manages GPU memory

### Phase 9: Cost Accounting (Weeks 45-48)
- [ ] Token counting per agent
- [ ] GPU-second tracking
- [ ] Budget enforcement (terminate on over-budget)
- [ ] Budget alerts
- [ ] Test: Agent with 10K token budget → enforce limit

### Phase 10: Polish & Demo (Weeks 49-52)
- [ ] Multi-agent pipeline demo (A→B→C)
- [ ] Fan-out / fan-in demos
- [ ] Benchmark vs Linux containers
- [ ] Documentation
- [ ] Release v0.2.0

---

## 9. WHAT MAKES THIS IMPOSSIBLE FOR LINUX TO COPY

| Feature | ANKH (native) | Linux (bolted-on) |
|---------|---------------|-------------------|
| Agent isolation | Capability system from boot | Containers + namespaces + seccomp + AppArmor |
| Model sharing | Kernel-level Model Pool, zero-copy | Each process loads its own copy |
| Token streaming | Kernel ring buffers, zero-copy | HTTP/GRPC with serialization |
| Cost tracking | Per-agent, built into syscalls | Application-level or external monitoring |
| GPU scheduling | Kernel understands inference | NVIDIA driver opaque to kernel |
| KV cache | Kernel-managed, shared, evicted | Each application manages its own |
| Budget enforcement | Kernel terminates over-budget agents | No kernel-level enforcement |
| Inference scheduling | Scheduler knows about tokens/deadlines | CFS scheduler only knows CPU time |

---

## 10. TECHNICAL RISKS & MITIGATIONS

| Risk | Mitigation |
|------|-----------|
| llama.cpp too large for kernel space | Use a smaller inference engine, or run inference in userspace with kernel-managed memory |
| GPU driver complexity | Start with CPU-only, add GPU later. Use VirtIO-GPU for simplicity. |
| Security bugs in capability system | Formal verification of capability checks. Fuzz testing. |
| Performance worse than Linux | Benchmark early. Focus on zero-copy and memory sharing wins. |
| Nobody adopts it | Build compelling demo: multi-agent pipeline running on ANKH that's clearly better than Linux equivalent. |

---

## 11. WHY THIS MATTERS

Right now, running AI agents on Linux is like running a Formula 1 car on a dirt road. The infrastructure fights you at every turn:

- You containerize agents because Linux has no agent isolation
- You load the same model 10 times because Linux has no shared model pool
- You serialize tokens through HTTP because Linux has no native streaming
- You bolt on cost tracking because Linux doesn't count tokens
- You fight with OOM killers because Linux doesn't manage KV cache

**ANKH removes the dirt road.** It's the OS that AI was supposed to have from the start.

---

*Design by Qwen, April 2026. This is not a Linux replacement — it's a new category.*
