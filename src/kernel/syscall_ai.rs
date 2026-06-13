//! AI Batch System Calls for ANKH Kernel
//!
//! Phase 3 – AI Inference Integration.
//! Provides batch-aware AI inference syscalls that manage concurrent
//! inference batches using the kernel's tiered memory allocator.
//!
//! # SYSALL NUMBERS (defined in `syscall.rs`)
//!
//! | Number | Name                  | Description                      |
//! |--------|-----------------------|----------------------------------|
//! | 264    | `SYS_AI_BATCH_START`  | Open a new inference batch       |
//! | 265    | `SYS_AI_BATCH_END`    | Close a batch, release resources |
//! | 266    | `SYS_AI_KVCACHE_RESERVE` | Reserve KV-cache for tokens   |
//! | 267    | `SYS_AI_INFERENCE_STEP`  | Submit one token for inference |
//!
//! # Memory tier rules
//!
//! - **Activation** tier – short-lived per-inference buffers (bulk-reset).
//! - **KVCache**  tier – long-lived KV-cache blocks (LRU-2 evictable).
//!
//! Actual GPU command submission belongs to Wave C (hardware backend).
//! These syscalls manage the batch lifecycle and kernel-side bookkeeping.

#![no_std]

use core::sync::atomic::{AtomicU64, Ordering};
use crate::kernel::syscall::u64_to_str;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Maximum number of concurrent AI batches.
const MAX_AI_BATCHES: usize = 64;

/// Maximum allowed batch size (sequences).
const MAX_BATCH_SIZE: usize = 4096;

/// Maximum allowed input length (tokens per sequence).
const MAX_INPUT_LENGTH: usize = 65536;

/// Activation bytes allocated per (batch × input) element.
const ACTIVATION_BYTES_PER_ELEMENT: usize = 4;

/// Default KV-cache reservation per token (bytes per (batch × max_tokens)).
const KV_BYTES_PER_TOKEN: usize = 4096;

// ---------------------------------------------------------------------------
// Error constants
// ---------------------------------------------------------------------------

const EINVAL: i64 = -22;
const ENOMEM: i64 = -12;
const EBUSY: i64 = -16;
const EAGAIN: i64 = -11;
const ENOENT: i64 = -2;

// ---------------------------------------------------------------------------
// Handle types
// ---------------------------------------------------------------------------

/// Opaque handle for an active AI batch.
///
/// Returned by [`do_ai_batch_start`] and passed to all other batch syscalls.
/// Returns `SYS_AI_BATCH_END` to free the associated resources.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct AiBatchHandle(pub u64);

impl AiBatchHandle {
    /// Create a handle from a raw `u64`.
    pub const fn new(raw: u64) -> Self {
        AiBatchHandle(raw)
    }

    /// Extract the raw handle value.
    pub const fn as_u64(&self) -> u64 {
        self.0
    }

    /// The null / invalid handle.
    pub const fn null() -> Self {
        AiBatchHandle(0)
    }

    /// Check if this handle is valid (non-zero).
    pub const fn is_valid(&self) -> bool {
        self.0 != 0
    }
}

// ---------------------------------------------------------------------------
// Enums
// ---------------------------------------------------------------------------

/// GPU / accelerator backend that executes the inference.
///
/// Wave C is responsible for mapping these to actual hardware commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum GpuBackend {
    CPU = 0,
    Gpu0 = 1,
    Gpu1 = 2,
    Npu = 3,
}

impl GpuBackend {
    /// Human-readable backend name.
    pub const fn name(&self) -> &'static str {
        match self {
            GpuBackend::CPU => "CPU",
            GpuBackend::Gpu0 => "GPU0",
            GpuBackend::Gpu1 => "GPU1",
            GpuBackend::Npu => "NPU",
        }
    }

    /// Convert from a raw `u8` (e.g. from a model pool entry).
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => GpuBackend::CPU,
            1 => GpuBackend::Gpu0,
            2 => GpuBackend::Gpu1,
            3 => GpuBackend::Npu,
            _ => GpuBackend::CPU,
        }
    }
}

/// Batch state machine.
///
/// Transitions:
/// ```text
/// Allocating → Ready → Running ⇄ Blocked → Complete / Failed
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BatchState {
    /// Resources are being allocated (transient).
    Allocating = 0,
    /// Resources allocated, batch ready to accept tokens.
    Ready = 1,
    /// Inference is actively running on the accelerator.
    Running = 2,
    /// Batch is waiting for GPU / memory (back-pressure).
    Blocked = 3,
    /// All inference steps completed successfully.
    Complete = 4,
    /// An error occurred during inference.
    Failed = 5,
}

impl BatchState {
    /// Human-readable state name.
    pub const fn name(&self) -> &'static str {
        match self {
            BatchState::Allocating => "Allocating",
            BatchState::Ready => "Ready",
            BatchState::Running => "Running",
            BatchState::Blocked => "Blocked",
            BatchState::Complete => "Complete",
            BatchState::Failed => "Failed",
        }
    }
}

// ---------------------------------------------------------------------------
// AI Batch structure
// ---------------------------------------------------------------------------

/// Per-batch state tracked inside the kernel.
pub struct AiBatch {
    /// Unique handle identifying this batch.
    pub handle: AiBatchHandle,
    /// Model identifier (must match a loaded model in the model pool).
    pub model_id: u64,
    /// Number of concurrent sequences in this batch.
    pub batch_size: usize,
    /// Number of input tokens per sequence.
    pub input_length: usize,
    /// Current state.
    pub state: BatchState,
    /// Backend accelerator for this batch.
    pub gpu_backend: GpuBackend,
    /// Timestamp (scheduler ticks) when the batch was created.
    pub created_at: u64,
    /// Total tokens processed so far.
    pub token_count: usize,

    // -- tier-allocated memory ------------------------------------------------

    /// Pointer to the activation buffer (Activation tier).
    pub activation_ptr: *mut u8,
    /// Size of the activation buffer in bytes.
    pub activation_size: usize,

    /// Pointer to the KV-cache block (KVCache tier).
    pub kv_cache_ptr: *mut u8,
    /// Size of the KV-cache block in bytes.
    pub kv_cache_size: usize,
    /// Maximum tokens the KV cache can hold.
    pub kv_cache_max_tokens: usize,
}

impl AiBatch {
    /// Create a new (empty) batch in the `Allocating` state.
    pub fn new(
        handle: AiBatchHandle,
        model_id: u64,
        batch_size: usize,
        input_length: usize,
        gpu_backend: GpuBackend,
        created_at: u64,
    ) -> Self {
        AiBatch {
            handle,
            model_id,
            batch_size,
            input_length,
            state: BatchState::Allocating,
            gpu_backend,
            created_at,
            token_count: 0,
            activation_ptr: core::ptr::null_mut(),
            activation_size: 0,
            kv_cache_ptr: core::ptr::null_mut(),
            kv_cache_size: 0,
            kv_cache_max_tokens: 0,
        }
    }

    /// Release all tier-allocated memory owned by this batch.
    pub fn free_resources(&mut self) {
        if !self.activation_ptr.is_null() {
            crate::kernel::heap::kfree(self.activation_ptr);
            self.activation_ptr = core::ptr::null_mut();
            self.activation_size = 0;
        }
        if !self.kv_cache_ptr.is_null() {
            crate::kernel::heap::kfree(self.kv_cache_ptr);
            self.kv_cache_ptr = core::ptr::null_mut();
            self.kv_cache_size = 0;
            self.kv_cache_max_tokens = 0;
        }
        self.state = BatchState::Complete;
    }
}

// ---------------------------------------------------------------------------
// Global batch table
// ---------------------------------------------------------------------------

/// Next handle value – monotonically increasing, never re-used.
static NEXT_BATCH_HANDLE: AtomicU64 = AtomicU64::new(1);

/// Table of active batches.  `None` means the slot is free.
///
/// # Safety
///
/// Accessed only from the syscall handler, which runs in a single-threaded
/// context (no preemptive multi-tasking in the kernel *yet*).  When SMP is
/// added, this must become a lock-protected data structure.
static mut BATCH_TABLE: [Option<AiBatch>; MAX_AI_BATCHES] = {
    const NONE: Option<AiBatch> = None;
    [NONE; MAX_AI_BATCHES]
};

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

/// Allocate a free slot in the batch table.
///
/// Returns the slot index, or `None` if the table is full.
fn alloc_batch_slot() -> Option<usize> {
    // SAFETY: single-threaded kernel context.
    unsafe {
        for i in 0..MAX_AI_BATCHES {
            if BATCH_TABLE[i].is_none() {
                return Some(i);
            }
        }
    }
    None
}

/// Find a batch by its handle.
///
/// Returns `(slot_index, &mut AiBatch)` if found, else `None`.
fn find_batch_mut(handle: u64) -> Option<(usize, &'static mut AiBatch)> {
    // SAFETY: single-threaded kernel context; we hand out a `'static` borrow
    // that is live only within a single syscall invocation.
    unsafe {
        for i in 0..MAX_AI_BATCHES {
            if let Some(ref mut batch) = BATCH_TABLE[i] {
                if batch.handle.as_u64() == handle {
                    return Some((i, batch));
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Formatting helper (imported from syscall.rs)
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Syscall implementations
// ---------------------------------------------------------------------------

/// **SYS_AI_BATCH_START** – Start a new AI inference batch.
///
/// Allocates an activation buffer from the Activation tier and returns a
/// batch handle that must be passed to the other batch syscalls.
///
/// # Arguments
///
/// * `model_id`     – Identifier of a loaded model (non-zero).
/// * `batch_size`   – Number of concurrent sequences (1..4096).
/// * `input_length` – Input-token count per sequence (1..65536).
///
/// # Returns
///
/// On success: a positive `batch_handle` (≤ `i64::MAX`).
/// On failure: a negative errno (`-EINVAL`, `-ENOMEM`).
pub fn do_ai_batch_start(model_id: u64, batch_size: usize, input_length: usize) -> i64 {
    // ---- validate arguments -------------------------------------------------
    if model_id == 0 {
        return EINVAL;
    }
    if batch_size == 0 || batch_size > MAX_BATCH_SIZE {
        return EINVAL;
    }
    if input_length == 0 || input_length > MAX_INPUT_LENGTH {
        return EINVAL;
    }

    // ---- allocate a table slot ----------------------------------------------
    let slot = match alloc_batch_slot() {
        Some(s) => s,
        None => {
            // Maximum concurrent batches reached.
            return ENOMEM;
        }
    };

    // ---- generate a unique handle -------------------------------------------
    let raw_handle = NEXT_BATCH_HANDLE.fetch_add(1, Ordering::SeqCst);
    let handle = AiBatchHandle::new(raw_handle);

    // ---- determine GPU backend ----------------------------------------------
    // In a full implementation this would look up the model in the pool.
    // For now, default to CPU.
    let gpu_backend = GpuBackend::CPU;
    let created_at = crate::kernel::time::get_ticks();

    // ---- allocate activation buffer (Activation tier) -----------------------
    // The activation buffer holds per-element intermediate values during the
    // forward pass.  It is sized as (batch_size × input_length × 4 bytes)
    // for float32 activations.
    let activation_size = batch_size
        .checked_mul(input_length)
        .and_then(|v| v.checked_mul(ACTIVATION_BYTES_PER_ELEMENT))
        .unwrap_or(usize::MAX);

    // Clamp to avoid pathological allocation requests.
    let activation_size = if activation_size > 64 * 1024 * 1024 {
        // 64 MB cap
        64 * 1024 * 1024
    } else {
        activation_size
    };

    let activation_ptr = crate::kernel::heap::kmalloc(activation_size);

    if activation_ptr.is_null() {
        // SAFETY: slot was just allocated – it is still `None`.
        unsafe {
            BATCH_TABLE[slot] = None;
        }
        return ENOMEM;
    }

    // ---- store the batch entry ----------------------------------------------
    let mut batch = AiBatch::new(handle, model_id, batch_size, input_length, gpu_backend, created_at);
    batch.activation_ptr = activation_ptr;
    batch.activation_size = activation_size;
    batch.state = BatchState::Ready;

    unsafe {
        BATCH_TABLE[slot] = Some(batch);
    }

    raw_handle as i64
}

/// **SYS_AI_BATCH_END** – End an AI batch and release all resources.
///
/// Frees both the activation buffer and the KV-cache block, then marks
/// the table slot as free.
///
/// # Arguments
///
/// * `batch_handle` – Handle returned by [`do_ai_batch_start`].
///
/// # Returns
///
/// `0` on success, negative errno on failure.
pub fn do_ai_batch_end(batch_handle: u64) -> i64 {
    if batch_handle == 0 {
        return EINVAL;
    }

    let (slot, batch) = match find_batch_mut(batch_handle) {
        Some(pair) => pair,
        None => return ENOENT,
    };

    // Release tier-allocated memory.
    batch.free_resources();

    // Free the table slot.
    unsafe {
        BATCH_TABLE[slot] = None;
    }

    0
}

/// **SYS_AI_KVCACHE_RESERVE** – Reserve KV-cache memory for a batch.
///
/// Allocates `batch_size × max_tokens × KV_BYTES_PER_TOKEN` bytes from the
/// KVCache tier.  This must be called *after* `do_ai_batch_start` but *before*
/// the first `do_ai_inference_step`.
///
/// # Arguments
///
/// * `batch_handle` – Handle returned by [`do_ai_batch_start`].
/// * `max_tokens`   – Maximum number of tokens the KV cache must hold.
///
/// # Returns
///
/// On success: the `batch_handle` (acting as the cache handle).
/// On failure: negative errno (`-EINVAL`, `-ENOMEM`, `-EBUSY`).
pub fn do_ai_kvcache_reserve(batch_handle: u64, max_tokens: usize) -> i64 {
    if batch_handle == 0 || max_tokens == 0 {
        return EINVAL;
    }

    let (_slot, batch) = match find_batch_mut(batch_handle) {
        Some(pair) => pair,
        None => return ENOENT,
    };

    // Must be in Ready state (resources allocated, inference not started).
    if batch.state != BatchState::Ready {
        return EBUSY;
    }

    // Must not already have a KV-cache allocation.
    if !batch.kv_cache_ptr.is_null() {
        return EBUSY;
    }

    // ---- compute allocation size --------------------------------------------
    let kv_size = batch
        .batch_size
        .checked_mul(max_tokens)
        .and_then(|v| v.checked_mul(KV_BYTES_PER_TOKEN))
        .unwrap_or(usize::MAX);

    // Clamp to 256 MB.
    let kv_size = if kv_size > 256 * 1024 * 1024 {
        256 * 1024 * 1024
    } else {
        kv_size
    };

    let kv_ptr = crate::kernel::heap::kmalloc(kv_size);

    if kv_ptr.is_null() {
        return ENOMEM;
    }

    batch.kv_cache_ptr = kv_ptr;
    batch.kv_cache_size = kv_size;
    batch.kv_cache_max_tokens = max_tokens;

    // Return the batch handle as the cache handle (one-to-one mapping).
    batch_handle as i64
}

/// **SYS_AI_INFERENCE_STEP** – Submit a single inference token to a batch.
///
/// Copies `token_len` bytes from the user-supplied `token_data` pointer into
/// the activation buffer and simulates an inference step.  In a full
/// implementation (Wave C) this would invoke the actual GPU/accelerator.
///
/// # Arguments
///
/// * `batch_handle` – Handle returned by [`do_ai_batch_start`].
/// * `token_data`   – Pointer to the input token data in (user) memory.
/// * `token_len`    – Length of the token data in bytes.
///
/// # Returns
///
/// On success: a positive `output_token` (simulated, always `0x01`).
/// On failure: negative errno (`-EINVAL`, `-ENOMEM`, `-EAGAIN`).
pub fn do_ai_inference_step(batch_handle: u64, token_data: u64, token_len: usize) -> i64 {
    if batch_handle == 0 || token_data == 0 || token_len == 0 {
        return EINVAL;
    }
    if token_len > 4096 {
        // Token larger than 4 KB is almost certainly bogus.
        return EINVAL;
    }

    let (_slot, batch) = match find_batch_mut(batch_handle) {
        Some(pair) => pair,
        None => return ENOENT,
    };

    // Batch must have a KV cache reserved before inference.
    if batch.kv_cache_ptr.is_null() {
        // KV cache not allocated – caller forgot `do_ai_kvcache_reserve`.
        return EAGAIN;
    }

    // Must be in a state that can accept tokens.
    if batch.state != BatchState::Ready && batch.state != BatchState::Running {
        return EBUSY;
    }

    // ---- copy token data into activation buffer -----------------------------
    // The activation buffer must be large enough to hold the token.
    if token_len > batch.activation_size {
        return ENOMEM;
    }

    batch.state = BatchState::Running;

    // Copy token data from user-provided pointer into the activation buffer.
    unsafe {
        let src = token_data as *const u8;
        core::ptr::copy_nonoverlapping(src, batch.activation_ptr, token_len);
    }

    batch.token_count = batch.token_count.wrapping_add(1);

    // ---- simulated output ---------------------------------------------------
    // Wave C will replace this with an actual GPU/accelerator invocation.
    // For now, return a deterministic "dummy" output token (0x01 = SOH).
    0x01
}

// ---------------------------------------------------------------------------
// Debug / introspection helpers
// ---------------------------------------------------------------------------

/// Return the number of currently active (live) batches.
pub fn active_batch_count() -> usize {
    unsafe {
        let mut count = 0usize;
        for i in 0..MAX_AI_BATCHES {
            if BATCH_TABLE[i].is_some() {
                count += 1;
            }
        }
        count
    }
}

/// Dump batch table state to the debug serial port.
pub fn dump_batch_table() {
    unsafe {
        let active = active_batch_count();
        crate::kernel::io::early_print("[BATCH] Active batches: ");
        crate::kernel::io::early_print(u64_to_str(active as u64));
        crate::kernel::io::early_print("\n");
        for i in 0..MAX_AI_BATCHES {
            if let Some(ref batch) = BATCH_TABLE[i] {
                crate::kernel::io::early_print("  slot=");
                crate::kernel::io::early_print(u64_to_str(i as u64));
                crate::kernel::io::early_print(" handle=");
                crate::kernel::io::early_print(u64_to_str(batch.handle.as_u64()));
                crate::kernel::io::early_print(" model=");
                crate::kernel::io::early_print(u64_to_str(batch.model_id));
                crate::kernel::io::early_print(" state=");
                crate::kernel::io::early_print(batch.state.name());
                crate::kernel::io::early_print(" tokens=");
                crate::kernel::io::early_print(u64_to_str(batch.token_count as u64));
                crate::kernel::io::early_print(" kv=");
                crate::kernel::io::early_print_hex(batch.kv_cache_ptr as usize);
                crate::kernel::io::early_print("\n");
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Self-test
// ---------------------------------------------------------------------------

/// Exercise the batch syscall lifecycle with simulated concurrent users.
///
/// # Test scenario
///
/// 1. Create 4 concurrent batches (simulating 4 users).
/// 2. Allocate KV cache for each.
/// 3. Run 10 inference steps on each batch.
/// 4. Clean up by ending each batch.
/// 5. Verify that the batch table is empty (no memory leaks).
///
/// # Safety
///
/// Must be called from a context where the kernel heap and tier pools are
/// fully initialized and the syscall handler is ready.
///
/// # Returns
///
/// `true` if all checks pass.
pub unsafe fn test_batch_syscalls() -> bool {
    use crate::kernel::io::early_print;

    early_print("[TEST] AI batch syscalls – starting\n");

    const TEST_MODEL_ID: u64 = 42;
    const TEST_BATCH_SIZE: usize = 2;
    const TEST_INPUT_LEN: usize = 128;
    const TEST_MAX_TOKENS: usize = 512;
    const TEST_STEPS: usize = 10;
    const NUM_USERS: usize = 4;

    // ---- step 1: create batches ---------------------------------------------
    let mut handles = [0u64; NUM_USERS];

    for user in 0..NUM_USERS {
        let h = do_ai_batch_start(TEST_MODEL_ID, TEST_BATCH_SIZE, TEST_INPUT_LEN);
        if h < 0 {
            early_print("[TEST] FAIL: batch_start returned ");
            early_print(u64_to_str(h as u64));
            early_print("\n");
            return false;
        }
        handles[user] = h as u64;
        early_print("[TEST] batch_start OK handle=");
        early_print(u64_to_str(handles[user]));
        early_print("\n");
    }

    // Verify we have exactly NUM_USERS active batches.
    if active_batch_count() != NUM_USERS {
        early_print("[TEST] FAIL: expected ");
        early_print(u64_to_str(NUM_USERS as u64));
        early_print(" active batches, got ");
        early_print(u64_to_str(active_batch_count() as u64));
        early_print("\n");
        // Clean up before returning.
        for &h in &handles {
            do_ai_batch_end(h);
        }
        return false;
    }
    early_print("[TEST] active_batch_count = ");
    early_print(u64_to_str(NUM_USERS as u64));
    early_print(" OK\n");

    // ---- step 2: allocate KV cache for each batch ---------------------------
    for &h in &handles {
        let ret = do_ai_kvcache_reserve(h, TEST_MAX_TOKENS);
        if ret < 0 {
            early_print("[TEST] FAIL: kvcache_reserve returned ");
            early_print(u64_to_str(ret as u64));
            early_print("\n");
            for &h2 in &handles {
                do_ai_batch_end(h2);
            }
            return false;
        }
        early_print("[TEST] kvcache_reserve OK handle=");
        early_print(u64_to_str(h));
        early_print("\n");
    }

    // ---- step 3: run inference steps ----------------------------------------
    for step in 0..TEST_STEPS {
        for &h in &handles {
            // Provide a dummy token from a stack-local array.
            let dummy_token: [u8; 4] = [step as u8, 0, 0, 0];
            let ret = do_ai_inference_step(h, &dummy_token as *const _ as u64, 4);
            if ret < 0 {
                early_print("[TEST] FAIL: inference_step returned ");
                early_print(u64_to_str(ret as u64));
                early_print(" at step ");
                early_print(u64_to_str(step as u64));
                early_print("\n");
                for &h2 in &handles {
                    do_ai_batch_end(h2);
                }
                return false;
            }
            early_print("[TEST] inference OK handle=");
            early_print(u64_to_str(h));
            early_print(" step=");
            early_print(u64_to_str(step as u64));
            early_print("\n");
        }
    }

    // ---- step 4: end all batches --------------------------------------------
    for &h in &handles {
        let ret = do_ai_batch_end(h);
        if ret < 0 {
            early_print("[TEST] FAIL: batch_end returned ");
            early_print(u64_to_str(ret as u64));
            early_print("\n");
            return false;
        }
        early_print("[TEST] batch_end OK handle=");
        early_print(u64_to_str(h));
        early_print("\n");
    }

    // ---- step 5: verify no memory leaks -------------------------------------
    if active_batch_count() != 0 {
        early_print("[TEST] FAIL: batch table not empty after cleanup (");
        early_print(u64_to_str(active_batch_count() as u64));
        early_print(" entries)\n");
        return false;
    }
    early_print("[TEST] PASS – all AI batch syscalls verified\n");
    true
}
