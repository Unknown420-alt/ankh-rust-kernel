//! GPU Command Submission — RDNA3/ROCm Backend
//!
//! This module provides GPU memory management and compute dispatch.
//! Current implementation is a **STUB** that simulates GPU behavior.
//! Real ROCm integration replaces the `GpuBackend` trait implementations.
//!
//! ## Supported minimal ops (matching llama.cpp ROCm usage)
//!
//! | ROCm call                   | Stub equivalent        | Production replacement   |
//! |-----------------------------|------------------------|--------------------------|
//! | `hipMalloc`                 | `GpuBackend::alloc`    | `hipMalloc`              |
//! | `hipMemcpy`                 | `GpuBackend::memcpy`   | `hipMemcpy(…, kind)`     |
//! | `hipModuleLaunchKernel`     | `GpuBackend::launch`   | `hipModuleLaunchKernel`  |
//! | `hipSetDevice` / `hipGetDevice` | `GpuManager::init` | ROCm device management   |
//!
//! ## Hardware target
//!
//! - **GPU:** AMD Radeon 780M (gfx1150 / RDNA3)
//! - **VRAM:** 512 MB (0x2000_0000)
//! - **Wavefront:** 32 lanes (SIMD width)
//!
//! ## Integration path
//!
//! 1. Replace `StubGpuBackend` with a real `RocmBackend` implementing the
//!    same `GpuBackend` trait — no call-site changes needed.
//! 2. For production, replace `GpuManager::new()` with a ROCm initializer
//!    that calls `hipSetDevice(0)`, `hipGetDeviceCount(...)`, etc.
//! 3. The `GpuCommandQueue` ring-buffer maps to asynchronous HIP streams
//!    (`hipStreamCreate` + `hipStreamSynchronize`).

#![no_std]

use core::mem::{self, MaybeUninit};

// ---------------------------------------------------------------------------
// Constants (RDNA3 / gfx1150)
// ---------------------------------------------------------------------------

/// Radeon 780M VRAM: 512 MB = 0x2000_0000 bytes
pub const GPU_VRAM_SIZE: usize = 512 * 1024 * 1024;

/// Default alignment for GPU buffers (4 KB page)
pub const GPU_BUFFER_ALIGN: usize = 4096;

/// Wavefront size for RDNA3 (SIMD width)
pub const GPU_WAVEFRONT_SIZE: usize = 32;

/// Maximum GPU command queue depth
pub const GPU_QUEUE_DEPTH: usize = 256;

/// Maximum number of concurrent GPU buffers
pub const MAX_GPU_BUFFERS: usize = 1024;

/// Base simulated VRAM address
const GPU_VRAM_BASE: usize = 0x1000_0000;

// ---------------------------------------------------------------------------
// Memory flags
// ---------------------------------------------------------------------------

/// Hint flags for GPU memory allocations.
///
/// These are used for buffer classification and transfer-direction hints.
/// In the production ROCm path they would map to `hipHostMalloc` flags,
/// memory type hints, or `hipMemAdvise` calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum GpuMemFlags {
    /// Weight tensors (read-only on GPU)
    ReadOnly = 0,
    /// KV cache (frequent read/write)
    ReadWrite = 1,
    /// Output buffers (GPU writes, CPU reads)
    WriteOnly = 2,
    /// Prefer host → device transfer path
    CpuToGpu = 3,
    /// Prefer device → host transfer path
    GpuToCpu = 4,
}

// ---------------------------------------------------------------------------
// Memcpy direction
// ---------------------------------------------------------------------------

/// Direction for memory copy operations.
///
/// Maps directly to the `hipMemcpyKind` enum used by ROCm:
/// - `HostToDevice`  → `hipMemcpyHostToDevice`
/// - `DeviceToHost`  → `hipMemcpyDeviceToHost`
/// - `DeviceToDevice` → `hipMemcpyDeviceToDevice`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MemcpyKind {
    HostToDevice = 0,
    DeviceToHost = 1,
    DeviceToDevice = 2,
}

// ---------------------------------------------------------------------------
// Grid / Block sizes
// ---------------------------------------------------------------------------

/// Thread-grid dimensions (number of thread-blocks per dimension).
///
/// The total number of thread-blocks launched is `x × y × z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSize {
    /// Grid dimension in X
    pub x: u32,
    /// Grid dimension in Y
    pub y: u32,
    /// Grid dimension in Z
    pub z: u32,
}

/// Thread-block dimensions (number of work-items / threads per block).
///
/// On RDNA3 the hardware wavefront is 32 lanes — block dimensions that are
/// multiples of 32 give best occupancy. The total work-items per block
/// (`x × y × z`) is typically capped at 1024 by the hardware.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockSize {
    /// Threads in X (wavefront = 32 on RDNA3)
    pub x: u32,
    /// Threads in Y
    pub y: u32,
    /// Threads in Z
    pub z: u32,
}

// ---------------------------------------------------------------------------
// GPU Buffer Handle
// ---------------------------------------------------------------------------

/// Handle for a GPU memory buffer.
///
/// In the stub implementation this carries a monotonic handle and a fake VRAM
/// address. The production ROCm version replaces `handle` with a real
/// `hipDeviceptr_t` and `vram_addr` with the device pointer value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuBuffer {
    /// ROCm BO (buffer object) handle — unique per allocation
    pub handle: u64,
    /// VRAM address (stub: simulated; real: hipDeviceptr_t value)
    pub vram_addr: usize,
    /// Size in bytes
    pub size: usize,
    /// CPU-mapped address (set when buffer is pinned / mapped for access)
    pub mapped_cpu_addr: Option<usize>,
}

// ---------------------------------------------------------------------------
// GPU Kernel Descriptor
// ---------------------------------------------------------------------------

/// Descriptor for a compute kernel to be launched on the GPU.
///
/// In production this wraps a `hipModule_t` and a kernel function pointer
/// obtained via `hipModuleGetFunction`.
#[derive(Debug, Clone, Copy)]
pub struct GpuKernel {
    /// Handle to the loaded kernel module (HSA code object / KFD)
    pub module_handle: u64,
    /// Null-terminated kernel function name (must match the symbol in the
    /// code object)
    pub kernel_name: &'static str,
    /// Default grid size (overridable at launch time)
    pub grid_size: GridSize,
    /// Default block size (overridable at launch time)
    pub block_size: BlockSize,
    /// Dynamically allocated shared memory per thread-block (bytes)
    pub shared_mem_bytes: u32,
}

// ---------------------------------------------------------------------------
// GPU Command (ring-buffer entry)
// ---------------------------------------------------------------------------

/// A single command in the GPU command ring buffer.
///
/// Commands are serialized into the ring buffer by the CPU and consumed by
/// the GPU (or, in stub mode, by `process_commands()`).
#[derive(Debug, Clone, Copy)]
pub enum GpuCommand {
    /// Allocate a GPU buffer
    Alloc {
        size: usize,
        flags: GpuMemFlags,
        result_slot: u64,
    },
    /// Free a previously allocated GPU buffer
    Free {
        handle: u64,
    },
    /// Copy memory between host and device (or device-to-device)
    Memcpy {
        dst: u64,
        src: u64,
        size: usize,
        kind: MemcpyKind,
    },
    /// Launch a compute kernel
    Launch {
        kernel: u64,
        grid_x: u32,
        grid_y: u32,
        grid_z: u32,
        block_x: u32,
        block_y: u32,
        block_z: u32,
        shared_mem: u32,
    },
    /// Insert a synchronization barrier (wait for prior commands to complete)
    Sync,
}

// ---------------------------------------------------------------------------
// GPU Command Queue (ring buffer)
// ---------------------------------------------------------------------------

/// Lock-free ring buffer for GPU command submission.
///
/// The CPU producer writes at `tail`; the GPU consumer reads at `head`.
/// The queue is full when `(tail + 1) % capacity == head` (one slot is
/// sacrificed to distinguish full from empty).
///
/// In the stub, `process_commands()` drains the ring synchronously. In
/// production, commands would be submitted to an asynchronous HIP stream.
pub struct GpuCommandQueue {
    ring: [GpuCommand; GPU_QUEUE_DEPTH],
    head: usize,
    tail: usize,
    submitted_count: u64,
}

impl GpuCommandQueue {
    /// Create an empty command queue.
    pub const fn new() -> Self {
        // Safety: GpuCommand::Sync is the unit variant with no payload, valid
        // as a filler for all slots.  The array is never read before a push.
        GpuCommandQueue {
            ring: [GpuCommand::Sync; GPU_QUEUE_DEPTH],
            head: 0,
            tail: 0,
            submitted_count: 0,
        }
    }

    /// Push a command onto the ring buffer.
    ///
    /// Returns `false` if the queue is full.
    pub fn push(&mut self, cmd: GpuCommand) -> bool {
        let next = (self.tail + 1) % GPU_QUEUE_DEPTH;
        if next == self.head {
            return false; // queue full
        }
        self.ring[self.tail] = cmd;
        self.tail = next;
        self.submitted_count += 1;
        true
    }

    /// Pop the next pending command.
    ///
    /// Returns `None` when the queue is empty.
    pub fn pop(&mut self) -> Option<GpuCommand> {
        if self.head == self.tail {
            return None;
        }
        let cmd = self.ring[self.head];
        self.head = (self.head + 1) % GPU_QUEUE_DEPTH;
        Some(cmd)
    }

    /// Returns the number of commands currently in the queue.
    pub fn depth(&self) -> usize {
        (self.tail + GPU_QUEUE_DEPTH - self.head) % GPU_QUEUE_DEPTH
    }

    /// Returns `true` if the queue has no pending commands.
    pub fn is_empty(&self) -> bool {
        self.head == self.tail
    }

    /// Total number of commands submitted since creation.
    pub fn total_submitted(&self) -> u64 {
        self.submitted_count
    }
}

// ---------------------------------------------------------------------------
// GPU Backend Trait
// ---------------------------------------------------------------------------

/// Abstract GPU backend interface.
///
/// The production kernel will swap `StubGpuBackend` for `RocmBackend`
/// (wrapping the real ROCm / HIP runtime).  All AI-inference code talks to
/// this trait — no direct ROCm calls escape this module.
pub trait GpuBackend {
    /// Allocate a GPU memory buffer of `size` bytes with the given flags.
    ///
    /// **ROCm replacement:** `hipMalloc(&ptr, size)`
    fn alloc(&mut self, size: usize, flags: GpuMemFlags) -> Option<GpuBuffer>;

    /// Free a previously allocated GPU buffer.
    ///
    /// **ROCm replacement:** `hipFree(ptr)`
    fn free(&mut self, buffer: &GpuBuffer) -> bool;

    /// Copy memory between host and device (or device-to-device).
    ///
    /// **ROCm replacement:** `hipMemcpy(dst, src, size, kind)`
    ///
    /// # Safety
    ///
    /// `dst` and `src` must point to valid memory regions of at least `size`
    /// bytes.  The caller is responsible for ensuring that the pointer
    /// provenance matches the `MemcpyKind` direction.
    unsafe fn memcpy(
        &mut self,
        dst: *mut u8,
        src: *const u8,
        size: usize,
        kind: MemcpyKind,
    ) -> bool;

    /// Launch a compute kernel on the GPU.
    ///
    /// **ROCm replacement:** `hipModuleLaunchKernel(func, grid, block, …)`
    fn launch(&mut self, kernel: &GpuKernel, grid: GridSize, block: BlockSize) -> bool;

    /// Query approximate GPU utilization (0–100 %).
    ///
    /// **ROCm replacement:** read the amdgpu KFD performance counters or
    /// query `hipDeviceGetAttribute` for utilization metrics.
    fn utilization(&self) -> u8;

    /// Query the amount of free (available) VRAM in bytes.
    ///
    /// **ROCm replacement:** `hipMemGetInfo(&free, &total)`
    fn available_vram(&self) -> usize;
}

// ---------------------------------------------------------------------------
// Stub GPU Backend
// ---------------------------------------------------------------------------

/// Stub backend: simulates GPU behaviour for development and testing.
///
/// ## Behaviour
///
/// - `alloc` — always succeeds (up to `GPU_VRAM_SIZE`), returns a fake VRAM
///   address in the range `[GPU_VRAM_BASE, GPU_VRAM_BASE + GPU_VRAM_SIZE)`.
/// - `free` — returns the buffer's VRAM to the free pool.
/// - `memcpy` — no-op (does not actually touch memory).
/// - `launch` — no-op (does not execute any kernel).
/// - `utilization` — derived from the VRAM fill ratio.
///
/// ## Production replacement
///
/// Replace all method bodies with the corresponding `hip*` calls listed in
/// the trait documentation.  No other code in the kernel needs to change.
pub struct StubGpuBackend {
    /// Tracks total allocated VRAM for accounting
    vram_used: usize,
    /// Monotonic handle counter
    next_handle: u64,
    /// Registered buffer slots (for handle → buffer lookup)
    buffers: [Option<GpuBuffer>; MAX_GPU_BUFFERS],
    /// Number of buffers currently registered
    buffer_count: usize,
}

impl StubGpuBackend {
    /// Create a new stub GPU backend with zero allocated VRAM.
    pub const fn new() -> Self {
        // Work around the inability to initialise a large `[Option; N]` in
        // const context by using `MaybeUninit` + a helper.
        //
        // Safety: `Option<GpuBuffer>` is `Copy`, so repeating `None` is
        // sound – every byte is a valid `None` representation.
        const INIT: Option<GpuBuffer> = None;
        StubGpuBackend {
            vram_used: 0,
            next_handle: 1,
            buffers: [INIT; MAX_GPU_BUFFERS],
            buffer_count: 0,
        }
    }

    /// Find a registered buffer by its handle.
    pub fn find_buffer(&self, handle: u64) -> Option<&GpuBuffer> {
        self.buffers.iter().find_map(|slot| {
            if let Some(buf) = slot {
                if buf.handle == handle {
                    return Some(buf);
                }
            }
            None
        })
    }
}

impl GpuBackend for StubGpuBackend {
    fn alloc(&mut self, size: usize, _flags: GpuMemFlags) -> Option<GpuBuffer> {
        if size == 0 || self.buffer_count >= MAX_GPU_BUFFERS {
            return None;
        }
        if self.vram_used.checked_add(size).map_or(true, |v| v > GPU_VRAM_SIZE) {
            return None;
        }

        let handle = self.next_handle;
        self.next_handle = self.next_handle.wrapping_add(1);
        let vram_addr = GPU_VRAM_BASE + self.vram_used;

        let buffer = GpuBuffer {
            handle,
            vram_addr,
            size,
            mapped_cpu_addr: None,
        };

        // Store in the first free slot
        for slot in &mut self.buffers {
            if slot.is_none() {
                *slot = Some(buffer);
                break;
            }
        }

        self.vram_used += size;
        self.buffer_count += 1;
        Some(buffer)
    }

    fn free(&mut self, buffer: &GpuBuffer) -> bool {
        for slot in &mut self.buffers {
            if let Some(b) = slot {
                if b.handle == buffer.handle && b.vram_addr == buffer.vram_addr {
                    *slot = None;
                    self.vram_used = self.vram_used.saturating_sub(buffer.size);
                    self.buffer_count = self.buffer_count.saturating_sub(1);
                    return true;
                }
            }
        }
        false
    }

    unsafe fn memcpy(
        &mut self,
        _dst: *mut u8,
        _src: *const u8,
        _size: usize,
        _kind: MemcpyKind,
    ) -> bool {
        // STUB: no-op
        // Production: match kind {
        //     MemcpyKind::HostToDevice   => hipMemcpy(dst, src, size, hipMemcpyHostToDevice),
        //     MemcpyKind::DeviceToHost   => hipMemcpy(dst, src, size, hipMemcpyDeviceToHost),
        //     MemcpyKind::DeviceToDevice => hipMemcpy(dst, src, size, hipMemcpyDeviceToDevice),
        // }
        true
    }

    fn launch(&mut self, _kernel: &GpuKernel, _grid: GridSize, _block: BlockSize) -> bool {
        // STUB: simulate successful launch
        // Production:
        //   hipModuleLaunchKernel(
        //       kernel.func, grid.x, grid.y, grid.z,
        //       block.x, block.y, block.z,
        //       kernel.shared_mem_bytes,
        //       stream, null, null,
        //   );
        true
    }

    fn utilization(&self) -> u8 {
        if self.vram_used == 0 {
            return 0;
        }
        let pct = (self.vram_used as u64)
            .saturating_mul(100)
            .checked_div(GPU_VRAM_SIZE as u64)
            .unwrap_or(0) as u8;
        pct.min(100)
    }

    fn available_vram(&self) -> usize {
        GPU_VRAM_SIZE.saturating_sub(self.vram_used)
    }
}

// ---------------------------------------------------------------------------
// GPU Statistics
// ---------------------------------------------------------------------------

/// Snapshot of GPU resource and command-queue state.
///
/// This struct is `#[repr(C)]` so it can be returned directly to userspace
/// via the `SYS_GPU_GET_STATS` syscall without intermediate serialisation.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct GpuStats {
    /// Total physical VRAM (bytes)
    pub vram_total: usize,
    /// Currently allocated VRAM (bytes)
    pub vram_used: usize,
    /// Estimated GPU utilisation (0–100 %)
    pub utilization_pct: u8,
    /// Padding to align `command_queue_depth` to 8 bytes
    _pad: [u8; 7],
    /// Number of commands pending in the ring buffer
    pub command_queue_depth: usize,
}

// ---------------------------------------------------------------------------
// GPU Manager (singleton)
// ---------------------------------------------------------------------------

/// Global GPU resource manager.
///
/// Wraps the concrete backend and the command queue behind a single
/// initialisable singleton.  Access is mediated by the module-level free
/// functions (`gpu_init`, `gpu_alloc_buffer`, …).
pub struct GpuManager {
    backend: StubGpuBackend,
    command_queue: GpuCommandQueue,
    stats: GpuStats,
}

impl GpuManager {
    /// Create a new GPU manager with a stub backend.
    ///
    /// ## Production replacement
    ///
    /// Replace `StubGpuBackend::new()` with a ROCm initialiser:
    ///
    /// ```ignore
    /// let device_count = hipGetDeviceCount();
    /// hipSetDevice(0);  // pick the first GPU
    /// let (free, total) = hipMemGetInfo();
    /// ```
    pub fn new() -> Self {
        GpuManager {
            backend: StubGpuBackend::new(),
            command_queue: GpuCommandQueue::new(),
            stats: GpuStats {
                vram_total: GPU_VRAM_SIZE,
                vram_used: 0,
                utilization_pct: 0,
                _pad: [0u8; 7],
                command_queue_depth: 0,
            },
        }
    }

    /// Allocate a GPU buffer.
    pub fn alloc_buffer(&mut self, size: usize, flags: GpuMemFlags) -> Option<GpuBuffer> {
        let buf = self.backend.alloc(size, flags);
        if let Some(b) = &buf {
            self.stats.vram_used = self.backend.vram_used;
            self.stats.utilization_pct = self.backend.utilization();
            let _ = b; // suppress unused
        }
        self.stats.command_queue_depth = self.command_queue.depth();
        buf
    }

    /// Free a previously allocated GPU buffer.
    pub fn free_buffer(&mut self, buffer: &GpuBuffer) -> bool {
        let ok = self.backend.free(buffer);
        if ok {
            self.stats.vram_used = self.backend.vram_used;
            self.stats.utilization_pct = self.backend.utilization();
        }
        self.stats.command_queue_depth = self.command_queue.depth();
        ok
    }

    /// Copy memory between host and device.
    ///
    /// # Safety
    ///
    /// See `GpuBackend::memcpy`.
    pub unsafe fn memcpy(
        &mut self,
        dst: *mut u8,
        src: *const u8,
        size: usize,
        kind: MemcpyKind,
    ) -> bool {
        self.backend.memcpy(dst, src, size, kind)
    }

    /// Launch a compute kernel.
    pub fn launch(&mut self, kernel: &GpuKernel, grid: GridSize, block: BlockSize) -> bool {
        self.backend.launch(kernel, grid, block)
    }

    /// Enqueue a command into the ring buffer.
    pub fn submit_command(&mut self, cmd: GpuCommand) -> bool {
        let ok = self.command_queue.push(cmd);
        self.stats.command_queue_depth = self.command_queue.depth();
        ok
    }

    /// Process all pending commands (stub: drain the ring buffer).
    ///
    /// Returns the number of commands processed.
    /// In production this would submit to an asynchronous HIP stream and
    /// return immediately.
    pub fn process_commands(&mut self) -> usize {
        let mut count = 0;
        while let Some(cmd) = self.command_queue.pop() {
            // Stub: discard without executing.
            // Production: dispatch to hipStream.
            let _ = cmd;
            count += 1;
        }
        self.stats.command_queue_depth = 0;
        count
    }

    /// Take a snapshot of current GPU statistics.
    pub fn get_stats(&self) -> GpuStats {
        self.stats
    }
}

// ---------------------------------------------------------------------------
// Global singleton
// ---------------------------------------------------------------------------

/// Global GPU manager instance.
///
/// Initialised by [`gpu_init`].  Access through the module-level helpers
/// below (never directly, to preserve interior-mutability safety).
pub static mut GPU_MANAGER: Option<GpuManager> = None;

/// Initialise the GPU subsystem.
///
/// Must be called once during kernel boot, after heap initialisation.
///
/// ## Returns
///
/// `true` on success (stub always succeeds).
pub fn gpu_init() -> bool {
    unsafe {
        if GPU_MANAGER.is_some() {
            return true;
        }
        GPU_MANAGER = Some(GpuManager::new());
        true
    }
}

/// Allocate a GPU buffer from the global manager.
///
/// Returns `None` if the GPU manager is not initialised, VRAM is exhausted,
/// or the maximum number of buffers has been reached.
pub fn gpu_alloc_buffer(size: usize, flags: GpuMemFlags) -> Option<GpuBuffer> {
    unsafe {
        GPU_MANAGER
            .as_mut()
            .and_then(|mgr| mgr.alloc_buffer(size, flags))
    }
}

/// Free a GPU buffer through the global manager.
pub fn gpu_free_buffer(buffer: &GpuBuffer) -> bool {
    unsafe {
        GPU_MANAGER
            .as_mut()
            .map(|mgr| mgr.free_buffer(buffer))
            .unwrap_or(false)
    }
}

/// Get a snapshot of GPU statistics.
///
/// Returns zeroed stats if the manager is not yet initialised.
pub fn gpu_get_stats() -> GpuStats {
    unsafe {
        GPU_MANAGER
            .as_ref()
            .map(|mgr| mgr.get_stats())
            .unwrap_or(GpuStats {
                vram_total: GPU_VRAM_SIZE,
                vram_used: 0,
                utilization_pct: 0,
                _pad: [0u8; 7],
                command_queue_depth: 0,
            })
    }
}

/// Enqueue a command into the global GPU command queue.
pub fn gpu_submit_command(cmd: GpuCommand) -> bool {
    unsafe {
        GPU_MANAGER
            .as_mut()
            .map(|mgr| mgr.submit_command(cmd))
            .unwrap_or(false)
    }
}

/// Process all pending GPU commands synchronously.
pub fn gpu_process_commands() -> usize {
    unsafe {
        GPU_MANAGER
            .as_mut()
            .map(|mgr| mgr.process_commands())
            .unwrap_or(0)
    }
}

// ---------------------------------------------------------------------------
// Self-test
// ---------------------------------------------------------------------------

/// Verify stub backend accounting and command queue operations.
///
/// This test is callable from kernel init (for early boot verification) and
/// also exposed for `cargo test` via the `#[cfg(test)]` module below.
pub fn test_gpu_stub() -> bool {
    let mut backend = StubGpuBackend::new();

    // --- Initial state ---
    assert_eq!(backend.available_vram(), GPU_VRAM_SIZE);
    assert_eq!(backend.utilization(), 0);

    // --- Allocate 10 buffers (4 KB each) ---
    let mut bufs = [GpuBuffer {
        handle: 0,
        vram_addr: 0,
        size: 0,
        mapped_cpu_addr: None,
    }; 10];

    for (i, b) in bufs.iter_mut().enumerate() {
        *b = backend.alloc(4096, GpuMemFlags::ReadWrite).unwrap();
        assert!(b.handle > 0);
        assert!(b.vram_addr >= GPU_VRAM_BASE);
        assert_eq!(b.size, 4096);
        // After i+1 allocations:
        assert_eq!(
            backend.available_vram(),
            GPU_VRAM_SIZE - ((i + 1) * 4096)
        );
    }

    // --- Launch 10 simulated kernels ---
    let kernel = GpuKernel {
        module_handle: 1,
        kernel_name: "test_kernel",
        grid_size: GridSize {
            x: 1,
            y: 1,
            z: 1,
        },
        block_size: BlockSize {
            x: GPU_WAVEFRONT_SIZE as u32,
            y: 1,
            z: 1,
        },
        shared_mem_bytes: 0,
    };
    let grid = GridSize {
        x: 1,
        y: 1,
        z: 1,
    };
    let block = BlockSize {
        x: GPU_WAVEFRONT_SIZE as u32,
        y: 1,
        z: 1,
    };

    for _ in 0..10 {
        assert!(backend.launch(&kernel, grid, block));
    }

    // --- Free all buffers ---
    for b in &bufs {
        assert!(backend.free(b));
    }

    // --- Verify VRAM tracking ---
    assert_eq!(backend.available_vram(), GPU_VRAM_SIZE);
    assert_eq!(backend.utilization(), 0);

    // --- Test allocation failure when too large ---
    assert!(backend.alloc(GPU_VRAM_SIZE + 1, GpuMemFlags::ReadOnly).is_none());

    // --- Test double-free detection ---
    let b = backend.alloc(64, GpuMemFlags::ReadOnly).unwrap();
    assert!(backend.free(&b));
    // Second free should fail (already removed)
    assert!(!backend.free(&b));

    // --- GpuCommandQueue ---
    let mut q = GpuCommandQueue::new();
    assert!(q.is_empty());
    assert_eq!(q.depth(), 0);

    assert!(q.push(GpuCommand::Sync));
    assert!(!q.is_empty());
    assert_eq!(q.depth(), 1);

    assert!(q.pop().is_some());
    assert!(q.is_empty());

    // --- Fill queue to capacity ---
    for _ in 0..(GPU_QUEUE_DEPTH - 1) {
        assert!(q.push(GpuCommand::Sync));
    }
    // One more should fail (ring buffer full)
    assert!(!q.push(GpuCommand::Sync));

    // Drain
    let mut drained = 0;
    while q.pop().is_some() {
        drained += 1;
    }
    assert_eq!(drained, GPU_QUEUE_DEPTH - 1);

    // --- GpuManager singleton integration ---
    assert!(gpu_init());
    // Double init is safe
    assert!(gpu_init());

    let stats = gpu_get_stats();
    assert_eq!(stats.vram_total, GPU_VRAM_SIZE);
    assert_eq!(stats.vram_used, 0);

    let buf = gpu_alloc_buffer(8192, GpuMemFlags::ReadWrite).unwrap();
    assert!(buf.handle > 0);

    let stats = gpu_get_stats();
    assert_eq!(stats.vram_used, 8192);

    assert!(gpu_free_buffer(&buf));
    let stats = gpu_get_stats();
    assert_eq!(stats.vram_used, 0);

    // --- Command queue processing via manager ---
    assert!(gpu_submit_command(GpuCommand::Sync));
    assert!(gpu_submit_command(GpuCommand::Sync));
    assert_eq!(gpu_process_commands(), 2);

    true
}

// ---------------------------------------------------------------------------
// cargo test support
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gpu_stub_works() {
        assert!(test_gpu_stub());
    }

    #[test]
    fn test_alloc_zero_size() {
        let mut backend = StubGpuBackend::new();
        assert!(backend.alloc(0, GpuMemFlags::ReadOnly).is_none());
    }

    #[test]
    fn test_buffer_handle_uniqueness() {
        let mut backend = StubGpuBackend::new();
        let b1 = backend.alloc(64, GpuMemFlags::ReadOnly).unwrap();
        let b2 = backend.alloc(64, GpuMemFlags::ReadOnly).unwrap();
        assert_ne!(b1.handle, b2.handle);
    }

    #[test]
    fn test_queue_wrap_around() {
        let mut q = GpuCommandQueue::new();
        // Fill to capacity
        for i in 0..(GPU_QUEUE_DEPTH - 1) {
            assert!(q.push(GpuCommand::Sync), "push {} failed", i);
        }
        // Pop one, push one (wrap-around)
        assert!(q.pop().is_some());
        assert!(q.push(GpuCommand::Sync));
        // Drain
        let mut count = 0;
        while q.pop().is_some() {
            count += 1;
        }
        assert_eq!(count, GPU_QUEUE_DEPTH - 1);
    }

    #[test]
    fn test_vram_exhaustion() {
        let mut backend = StubGpuBackend::new();
        // Allocate almost all VRAM
        let b = backend.alloc(GPU_VRAM_SIZE - 4096, GpuMemFlags::ReadOnly).unwrap();
        assert_eq!(b.size, GPU_VRAM_SIZE - 4096);
        // Only 4096 bytes left
        assert_eq!(backend.available_vram(), 4096);
        // This should fit
        let b2 = backend.alloc(4096, GpuMemFlags::ReadOnly).unwrap();
        assert_eq!(b2.size, 4096);
        // Now VRAM is exhausted
        assert_eq!(backend.available_vram(), 0);
        assert!(backend.alloc(1, GpuMemFlags::ReadOnly).is_none());
        // Free the large buffer
        assert!(backend.free(&b));
        assert_eq!(backend.available_vram(), GPU_VRAM_SIZE - 4096);
    }
}
