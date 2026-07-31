//! AI-Native Syscall Library (Userspace)
//!
//! Provides high-level AI inference API for ANKH userspace programs.
//! Wraps kernel syscalls for model loading, KV cache management, and inference.
//!
//! This is the userspace counterpart to `src/kernel/syscall_ai.rs`
//!
//! ## x86_64 syscall calling convention
//!
//! | Register | Purpose         |
//! |----------|-----------------|
//! | `rax`    | Syscall number  |
//! | `rdi`    | 1st argument    |
//! | `rsi`    | 2nd argument    |
//! | `rdx`    | 3rd argument    |
//! | `r10`    | 4th argument    |
//! | `rax`    | Return value    |
//!
//! Return values: zero or positive indicates success; negative values encode
//! an [`AiError`] discriminant.

#![no_std]

use core::arch::asm;
use core::result::Result;

// ---------------------------------------------------------------------------
// Syscall numbers (must match `src/kernel/syscall.rs`)
// ---------------------------------------------------------------------------
// The kernel dispatch table defines 5 AI syscalls at 264–268:
//   264 = SYS_AI_BATCH_START
//   265 = SYS_AI_BATCH_END
//   266 = SYS_AI_KVCACHE_RESERVE  (maps to kvcache_create)
//   267 = SYS_AI_INFERENCE_STEP   (maps to inference_sync)
//   268 = SYS_GPU_GET_STATS       (maps to gpu_stats)
// Model load/unload, kvcache_destroy, and inference_async are stubs
// that the kernel will reject with EINVAL until implemented.

const SYS_AI_BATCH_START:     usize = 264;
const SYS_AI_BATCH_END:       usize = 265;
const SYS_AI_KVCACHE_CREATE:  usize = 266;
const SYS_AI_INFERENCE_SYNC:  usize = 267;
const SYS_AI_GPU_STATS:       usize = 268;

// Unimplemented stubs — placed above the active range so they won't collide
// with existing kernel syscalls.
const SYS_AI_MODEL_LOAD:      usize = 269;
const SYS_AI_MODEL_UNLOAD:    usize = 270;
const SYS_AI_KVCACHE_DESTROY: usize = 271;
const SYS_AI_INFERENCE_ASYNC: usize = 272;

// ---------------------------------------------------------------------------
// Error types
// ---------------------------------------------------------------------------

/// Errors returned by AI syscall wrappers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum AiError {
    /// Model or file not found.
    NotFound = -1,
    /// Out of memory.
    OutOfMemory = -12,
    /// Invalid argument.
    InvalidArg = -22,
    /// GPU hardware is unavailable.
    GpuUnavailable = -101,
    /// Batch queue is full (try again).
    BatchFull = -105,
    /// Result not ready yet (async operation still in flight).
    NotReady = -110,
}

/// Convenience alias for `Result<T, AiError>`.
pub type AiResult<T> = Result<T, AiError>;

// ---------------------------------------------------------------------------
// Handle types
// ---------------------------------------------------------------------------

/// Opaque handle to a loaded AI model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct ModelHandle(pub u64);

/// Opaque handle to a KV cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct KVCacheHandle(pub u64);

/// Opaque handle for a batch of concurrent inference requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct BatchHandle(pub u64);

// ---------------------------------------------------------------------------
// Metadata types
// ---------------------------------------------------------------------------

/// Model metadata returned by the kernel after loading.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct ModelInfo {
    pub handle: ModelHandle,
    /// Null-terminated model name (up to 63 bytes + NUL).
    pub name: [u8; 64],
    /// Size of model weights in bytes.
    pub weights_size: u64,
    /// Maximum supported batch size.
    pub max_batch: u32,
    /// Maximum supported sequence length (in tokens).
    pub max_seq_len: u32,
    /// Backend the model is actually running on.
    pub backend: ModelBackend,
    /// Current model state.
    pub state: ModelState,
}

/// Execution backend for model inference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ModelBackend {
    /// Run on CPU.
    Cpu = 0,
    /// Run on first GPU.
    Gpu0 = 1,
    /// Run on second GPU.
    Gpu1 = 2,
    /// Run on NPU (neural processing unit).
    Npu = 3,
    /// Let the kernel choose the best available backend.
    Auto = 255,
}

/// Lifecycle state of a loaded model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ModelState {
    /// Model is not loaded (or was unloaded).
    Unloaded = 0,
    /// Model is currently being loaded into memory.
    Loading = 1,
    /// Model is ready for inference.
    Ready = 2,
    /// Model encountered an error during load or inference.
    Error = 3,
}

// ---------------------------------------------------------------------------
// Inference types
// ---------------------------------------------------------------------------

/// Result returned by [`ai_inference_sync`].
///
/// `output_tokens` points to a kernel-mapped buffer containing the generated
/// token IDs. The caller **must not** free this pointer — the kernel reclaims
/// the memory when the KV cache is destroyed or the process exits.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct InferenceResult {
    /// Pointer to the output token array (kernel-mapped, read-only).
    pub output_tokens: *mut u32,
    /// Number of tokens in the output buffer.
    pub token_count: usize,
    /// Inference latency in microseconds.
    pub latency_us: u64,
}

/// GPU hardware statistics for monitoring.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct GpuStats {
    /// Total VRAM on the device (bytes).
    pub vram_total: u64,
    /// Currently used VRAM (bytes).
    pub vram_used: u64,
    /// GPU utilisation percentage (0–100).
    pub utilization_pct: u8,
    /// Padding to align command_queue_depth to 8 bytes
    _pad: [u8; 7],
    /// Depth of the kernel command queue.
    pub command_queue_depth: u64,
}

// ---------------------------------------------------------------------------
// Internal: error conversion
// ---------------------------------------------------------------------------

/// Map a raw negative syscall return value to an [`AiError`].
#[inline(always)]
const fn ret_to_ai_error(ret: isize) -> AiError {
    // NOTE: match on isize would need an exhaustiveness check that we cannot
    // satisfy, so we use a chain of if-expressions instead.
    if ret == -1 {
        AiError::NotFound
    } else if ret == -12 {
        AiError::OutOfMemory
    } else if ret == -22 {
        AiError::InvalidArg
    } else if ret == -101 {
        AiError::GpuUnavailable
    } else if ret == -105 {
        AiError::BatchFull
    } else if ret == -110 {
        AiError::NotReady
    } else {
        AiError::InvalidArg
    }
}

/// Convert a raw `isize` return value into an `AiResult<T>`.
///
/// The kernel encodes errors as negative numbers matching the [`AiError`]
/// discriminant values. Zero or positive indicates success.
#[inline(always)]
fn ret_to_result<T>(ret: isize, ok_val: T) -> AiResult<T> {
    if ret < 0 {
        Err(ret_to_ai_error(ret))
    } else {
        Ok(ok_val)
    }
}

/// Convenience wrapper for `AiResult<()>`.
#[inline(always)]
fn ret_to_result_unit(ret: isize) -> AiResult<()> {
    ret_to_result(ret, ())
}

// ---------------------------------------------------------------------------
// Internal: raw syscall helpers
// ---------------------------------------------------------------------------
//
// These match the exact register layout used by `syscall_user.rs`.

/// Raw syscall with 0 arguments.
#[inline(always)]
unsafe fn syscall0(nr: usize) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr => ret,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack),
    );
    ret
}

/// Raw syscall with 1 argument (`rdi`).
#[inline(always)]
unsafe fn syscall1(nr: usize, a1: usize) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr => ret,
        in("rdi") a1,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack),
    );
    ret
}

/// Raw syscall with 2 arguments (`rdi`, `rsi`).
#[inline(always)]
#[allow(unused)]
unsafe fn syscall2(nr: usize, a1: usize, a2: usize) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr => ret,
        in("rdi") a1,
        in("rsi") a2,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack),
    );
    ret
}

/// Raw syscall with 3 arguments (`rdi`, `rsi`, `rdx`).
#[inline(always)]
unsafe fn syscall3(nr: usize, a1: usize, a2: usize, a3: usize) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr => ret,
        in("rdi") a1,
        in("rsi") a2,
        in("rdx") a3,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack),
    );
    ret
}

/// Raw syscall with 4 arguments (`rdi`, `rsi`, `rdx`, `r10`).
#[inline(always)]
unsafe fn syscall4(nr: usize, a1: usize, a2: usize, a3: usize, a4: usize) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr => ret,
        in("rdi") a1,
        in("rsi") a2,
        in("rdx") a3,
        in("r10") a4,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack),
    );
    ret
}

// ---------------------------------------------------------------------------
// Public API: Model management
// ---------------------------------------------------------------------------

/// Load an AI model from file.
///
/// The kernel reads the model file, allocates weight memory on the requested
/// (or auto-selected) backend, and returns an opaque handle.
///
/// # Arguments
/// * `path`    — pointer to a null-terminated path string (e.g. `b"/bin/llama-7b.gguf\0"`).
/// * `backend` — preferred execution backend; use [`ModelBackend::Auto`] for
///               kernel-default selection.
///
/// # Returns
/// * [`ModelHandle`] on success.
///
/// # Errors
/// * [`AiError::NotFound`] — the file at `path` does not exist.
/// * [`AiError::OutOfMemory`] — not enough memory to load the model.
/// * [`AiError::InvalidArg`] — unsupported model format or bad path.
/// * [`AiError::GpuUnavailable`] — the requested backend is not available.
///
/// # Safety
/// `path` must point to a valid, null-terminated string accessible from
/// userspace.
pub unsafe fn ai_model_load(path: *const u8, backend: ModelBackend) -> AiResult<ModelHandle> {
    let ret = syscall3(SYS_AI_MODEL_LOAD, path as usize, backend as usize, 0);
    if ret < 0 {
        Err(ret_to_ai_error(ret))
    } else {
        Ok(ModelHandle(ret as u64))
    }
}

/// Unload a model and free its weights memory.
///
/// # Safety
/// `handle` must have been returned by a previous successful call to
/// [`ai_model_load`] and must not have been unloaded already.
pub unsafe fn ai_model_unload(handle: ModelHandle) -> AiResult<()> {
    let ret = syscall1(SYS_AI_MODEL_UNLOAD, handle.0 as usize);
    ret_to_result_unit(ret)
}

// ---------------------------------------------------------------------------
// Public API: KV Cache
// ---------------------------------------------------------------------------

/// Create a KV (key-value) cache for inference.
///
/// The KV cache stores attention key/value tensors across decoding steps,
/// avoiding redundant computation.  It is tied to a specific model because
/// different architectures use different tensor shapes.
///
/// # Arguments
/// * `model`       — model handle from [`ai_model_load`].
/// * `max_batch`   — maximum batch size (number of concurrent requests).
/// * `max_seq_len` — maximum sequence length in tokens.
///
/// # Returns
/// * [`KVCacheHandle`] on success.
///
/// # Safety
/// `model` must be a valid, loaded model handle.
pub unsafe fn ai_kvcache_create(
    model: ModelHandle,
    max_batch: u32,
    max_seq_len: u32,
) -> AiResult<KVCacheHandle> {
    let ret = syscall3(
        SYS_AI_KVCACHE_CREATE,
        model.0 as usize,
        max_batch as usize,
        max_seq_len as usize,
    );
    if ret < 0 {
        Err(ret_to_ai_error(ret))
    } else {
        Ok(KVCacheHandle(ret as u64))
    }
}

/// Destroy a KV cache and release its memory.
///
/// # Safety
/// `cache` must have been returned by [`ai_kvcache_create`] and must not have
/// been destroyed already.
pub unsafe fn ai_kvcache_destroy(cache: KVCacheHandle) -> AiResult<()> {
    let ret = syscall1(SYS_AI_KVCACHE_DESTROY, cache.0 as usize);
    ret_to_result_unit(ret)
}

// ---------------------------------------------------------------------------
// Public API: Inference
// ---------------------------------------------------------------------------

/// Synchronous inference — blocks the calling thread until complete.
///
/// The kernel schedules the compute on the model's backend, waits for
/// completion, and maps the output token buffer into the caller's address
/// space.  The returned [`InferenceResult`] borrows kernel-managed memory;
/// the output tokens remain valid until the KV cache is destroyed or the
/// process exits.
///
/// # Arguments
/// * `model`     — model handle.
/// * `cache`     — KV cache handle.
/// * `input`     — pointer to an array of input token IDs.
/// * `input_len` — number of input tokens.
///
/// # Returns
/// * [`InferenceResult`] containing the generated tokens and latency.
///
/// # Safety
/// * `model` and `cache` must be valid handles returned by the corresponding
///   creation functions.
/// * `input` must point to at least `input_len` valid `u32` values.
pub unsafe fn ai_inference_sync(
    model: ModelHandle,
    cache: KVCacheHandle,
    input: *const u32,
    input_len: usize,
) -> AiResult<InferenceResult> {
    if input.is_null() {
        return Err(AiError::InvalidArg);
    }
    if input_len == 0 {
        return Err(AiError::InvalidArg);
    }
    let ret = syscall4(
        SYS_AI_INFERENCE_SYNC,
        model.0 as usize,
        cache.0 as usize,
        input as usize,
        input_len,
    );
    if ret < 0 {
        Err(ret_to_ai_error(ret))
    } else {
        // The kernel returns a pointer to an InferenceResult in shared /
        // kernel-mapped memory.  We read the struct through that pointer.
        Ok(core::ptr::read(ret as *const InferenceResult))
    }
}

/// Submit an asynchronous inference request to a batch.
///
/// Returns immediately without waiting for completion.  Use a polling
/// mechanism (e.g. a shared readiness flag) to check when the result is
/// available.
///
/// # Arguments
/// * `batch`     — batch handle from [`ai_batch_start`].
/// * `input`     — pointer to an array of input token IDs.
/// * `input_len` — number of input tokens.
///
/// # Safety
/// * `batch` must be a valid handle returned by [`ai_batch_start`].
/// * `input` must point to at least `input_len` valid `u32` values.
pub unsafe fn ai_inference_async(
    batch: BatchHandle,
    input: *const u32,
    input_len: usize,
) -> AiResult<()> {
    let ret = syscall4(
        SYS_AI_INFERENCE_ASYNC,
        batch.0 as usize,
        input as usize,
        input_len as usize,
        0,
    );
    ret_to_result_unit(ret)
}

// ---------------------------------------------------------------------------
// Public API: Batch management (gang scheduling)
// ---------------------------------------------------------------------------

/// Start an AI inference batch for gang-scheduled concurrent requests.
///
/// A batch groups multiple independent inference requests so the kernel can
/// schedule them together on the accelerator, maximising utilisation.
///
/// # Arguments
/// * `model`         — model handle.
/// * `batch_size`    — number of concurrent requests in this batch.
/// * `input_length`  — expected input length per request (used for pre-allocation).
///
/// # Returns
/// * [`BatchHandle`] that can be passed to [`ai_inference_async`].
///
/// # Safety
/// `model` must be a valid, loaded model handle.
pub unsafe fn ai_batch_start(
    model: ModelHandle,
    batch_size: usize,
    input_length: usize,
) -> AiResult<BatchHandle> {
    let ret = syscall3(
        SYS_AI_BATCH_START,
        model.0 as usize,
        batch_size,
        input_length,
    );
    if ret < 0 {
        Err(ret_to_ai_error(ret))
    } else {
        Ok(BatchHandle(ret as u64))
    }
}

/// End a batch and release all associated resources.
///
/// Pending (in-flight) async requests are cancelled.
///
/// # Safety
/// `batch` must have been returned by [`ai_batch_start`] and must not have
/// been ended already.
pub unsafe fn ai_batch_end(batch: BatchHandle) -> AiResult<()> {
    let ret = syscall1(SYS_AI_BATCH_END, batch.0 as usize);
    ret_to_result_unit(ret)
}

// ---------------------------------------------------------------------------
// Public API: Device monitoring
// ---------------------------------------------------------------------------

/// Query GPU hardware statistics.
///
/// The caller provides a [`GpuStats`] buffer that the kernel fills with
/// current VRAM usage, utilisation, and command queue depth.
///
/// # Errors
/// * [`AiError::GpuUnavailable`] — no GPU is available or the GPU driver
///   is not initialised.
pub fn ai_gpu_stats() -> AiResult<GpuStats> {
    let mut stats = GpuStats {
        vram_total: 0,
        vram_used: 0,
        utilization_pct: 0,
        command_queue_depth: 0,
    };
    // SAFETY: the kernel writes to a stack-local buffer whose lifetime covers
    // the syscall.  This is safe because the syscall is synchronous.
    let ret = unsafe { syscall1(SYS_AI_GPU_STATS, &mut stats as *mut GpuStats as usize) };
    if ret < 0 {
        Err(ret_to_ai_error(ret))
    } else {
        Ok(stats)
    }
}
