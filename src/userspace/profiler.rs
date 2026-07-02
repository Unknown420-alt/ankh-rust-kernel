//! AI Workload Memory Profiler
//!
//! Instruments memory allocation traces for AI workloads (e.g. llama.cpp).
//! Provides a [`#[global_allocator]`]-compatible wrapper that intercepts every
//! alloc / dealloc and records a trace entry for post-hoc analysis.
//!
//! # Usage (standalone / test)
//! ```ignore
//! use ankh::userspace::profiler::*;
//!
//! #[global_allocator]
//! static PROFILER: ProfilerAllocator<std::alloc::System> =
//!     ProfilerAllocator::new(std::alloc::System);
//!
//! fn main() {
//!     profiler::enable();
//!     profiler::set_tag(AllocationTag::Weights);
//!     let _ = Box::new([0u8; 1024]);
//!     let stats = profiler::get_stats();
//! }
//! ```
//!
//! This module is no_std compatible and can be compiled as part of the kernel.

use core::alloc::{GlobalAlloc, Layout};
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};

// ---------------------------------------------------------------------------
// Allocation tag
// ---------------------------------------------------------------------------

/// Semantic category of an AI-workload allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AllocationTag {
    /// Large, pinned weight tensors (model parameters).
    Weights = 0,
    /// KV-cache blocks (medium-lived, evictable).
    KVCache = 1,
    /// Per-layer activation buffers (short-lived).
    Activation = 2,
    /// Any other allocation (scratch, bookkeeping, …).
    Other = 3,
}

impl AllocationTag {
    /// Number of defined variants.
    pub const COUNT: usize = 4;

    /// Convert a `u8` discriminant back to an `AllocationTag`.
    ///
    /// # Safety
    /// `v` must be < [`AllocationTag::COUNT`].
    pub const unsafe fn from_u8(v: u8) -> Self {
        // SAFETY: caller guarantees 0..4
        match v {
            0 => AllocationTag::Weights,
            1 => AllocationTag::KVCache,
            2 => AllocationTag::Activation,
            _ => AllocationTag::Other,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            AllocationTag::Weights => "Weights",
            AllocationTag::KVCache => "KVCache",
            AllocationTag::Activation => "Activation",
            AllocationTag::Other => "Other",
        }
    }
}

// ---------------------------------------------------------------------------
// Trace entry
// ---------------------------------------------------------------------------

/// A single allocation / deallocation event.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct TraceEntry {
    /// Monotonic timestamp (μs or arbitrary tick).
    pub timestamp: u64,
    /// Allocation tag.
    pub tag: AllocationTag,
    /// Requested size in bytes.
    pub size: usize,
    /// Address returned by `alloc` (or passed to `dealloc`).
    pub address: usize,
    /// `true` if this is a free event.
    pub is_free: bool,
}

// ---------------------------------------------------------------------------
// Per-tag statistics
// ---------------------------------------------------------------------------

/// Running statistics for a single allocation tag.
#[derive(Debug, Clone, Copy)]
pub struct TagStats {
    /// Total bytes ever allocated under this tag.
    pub total_allocated: usize,
    /// Total bytes freed under this tag.
    pub total_freed: usize,
    /// Current live usage (allocated - freed).
    pub current_usage: usize,
    /// Peak live usage recorded.
    pub peak_usage: usize,
    /// Number of allocation calls.
    pub allocation_count: usize,
    /// Number of free calls.
    pub free_count: usize,
}

impl TagStats {
    const fn zero() -> Self {
        TagStats {
            total_allocated: 0,
            total_freed: 0,
            current_usage: 0,
            peak_usage: 0,
            allocation_count: 0,
            free_count: 0,
        }
    }

    fn record_alloc(&mut self, size: usize) {
        self.total_allocated = self.total_allocated.wrapping_add(size);
        // Saturating: prevents current_usage from *wrapping* past usize::MAX
        // back to a small value, which would permanently break peak_usage
        // tracking (peak_usage > wrapped-current_usage would be false).
        self.current_usage = self.current_usage.saturating_add(size);
        if self.current_usage > self.peak_usage {
            self.peak_usage = self.current_usage;
        }
        self.allocation_count = self.allocation_count.wrapping_add(1);
    }

    fn record_free(&mut self, size: usize) {
        self.total_freed = self.total_freed.wrapping_add(size);
        // Saturating: prevents underflow when tag-mismatched frees (or
        // eviction from the tag-map) subtract from the wrong counter.
        self.current_usage = self.current_usage.saturating_sub(size);
        self.free_count = self.free_count.wrapping_add(1);
    }
}

// ---------------------------------------------------------------------------
// Profiler statistics
// ---------------------------------------------------------------------------

/// Summary statistics across all allocation tags.
#[derive(Debug, Clone)]
pub struct ProfilerStats {
    /// Per-tag breakdown.
    pub per_tag: [TagStats; 4],
    /// Total bytes ever allocated (sum of all tags).
    pub total_allocated: usize,
    /// Peak live bytes across all tags.
    pub peak_used: usize,
    /// Total number of allocation calls.
    pub total_allocation_count: usize,
    /// Total number of entries currently in the trace log.
    pub trace_count: usize,
}

// ---------------------------------------------------------------------------
// Ring-buffer trace log
// ---------------------------------------------------------------------------

/// Capacity of the internal trace ring buffer.
const TRACE_CAPACITY: usize = 4096;

/// Ring buffer of trace entries.
struct TraceLog {
    entries: [TraceEntry; TRACE_CAPACITY],
    head: usize, // next write position
    count: usize, // number of valid entries
}

impl TraceLog {
    const fn new() -> Self {
        // SAFETY: zero-initialized memory is valid for TraceEntry (all integer fields).
        unsafe {
            TraceLog {
                entries: core::mem::zeroed(),
                head: 0,
                count: 0,
            }
        }
    }

    fn push(&mut self, entry: TraceEntry) {
        self.entries[self.head % TRACE_CAPACITY] = entry;
        self.head = (self.head + 1) % TRACE_CAPACITY;
        if self.count < TRACE_CAPACITY {
            self.count += 1;
        }
    }

    fn entries(&self) -> &[TraceEntry] {
        if self.count < TRACE_CAPACITY {
            &self.entries[..self.count]
        } else {
            // Full ring – return in order head .. end, then 0 .. head
            // (static lifetime for the slice is fine – we leak for simplicity)
            &self.entries[..]
        }
    }
}

// ---------------------------------------------------------------------------
// Allocation-to-tag tracking
// ---------------------------------------------------------------------------

/// Maximum number of outstanding allocations tracked for tag attribution.
///
/// When the table fills, the oldest entry is evicted (ring-buffer replacement).
/// Freed allocations whose tag has been evicted default to [`AllocationTag::Other`].
const TAG_MAP_CAPACITY: usize = 512;

/// Fixed-size mapping from allocation address → original [`AllocationTag`].
///
/// Enables [`record_free`] to determine the tag that was active *when the
/// allocation was made*, rather than reading the (potentially stale) currently-
/// active tag.
struct AllocationTagMap {
    /// Addresses of live (unfreed) allocations. `0` is reserved as "empty"
    /// since no kernel allocation returns the null page.
    addrs: [usize; TAG_MAP_CAPACITY],
    /// Tag discriminants corresponding to each address.
    tags: [u8; TAG_MAP_CAPACITY],
    /// Number of live entries currently stored.
    len: usize,
    /// Next insertion slot (overwrites oldest entry when `len == CAPACITY`).
    cursor: usize,
}

impl AllocationTagMap {
    const fn new() -> Self {
        // SAFETY: zero-initialized memory is valid for [usize; N] and [u8; N].
        unsafe {
            AllocationTagMap {
                addrs: core::mem::zeroed(),
                tags: core::mem::zeroed(),
                len: 0,
                cursor: 0,
            }
        }
    }

    /// Record that a new allocation at `addr` was created under `tag`.
    fn insert(&mut self, addr: usize, tag: u8) {
        if addr == 0 {
            return; // null pointer — nothing to track
        }
        if self.len < TAG_MAP_CAPACITY {
            self.len += 1;
        }
        self.addrs[self.cursor] = addr;
        self.tags[self.cursor] = tag;
        self.cursor = (self.cursor + 1) % TAG_MAP_CAPACITY;
    }

    /// Look up the tag for `addr`, remove the entry, and return the tag.
    ///
    /// Returns `None` if `addr` is not found (e.g. evicted or never tracked).
    ///
    /// # Correctness
    ///
    /// Uses tombstoning (sets `addrs[i] = 0`) instead of compact-on-remove.
    /// Compact-on-remove assumed entries are stored linearly at `0..len`, but
    /// after the ring buffer wraps (≥TAG_MAP_CAPACITY inserts), entries are
    /// scattered throughout the array — swapping with `addrs[len-1]` could
    /// overwrite a *live* entry, permanently losing its tag association.
    fn lookup_and_remove(&mut self, addr: usize) -> Option<u8> {
        if addr == 0 || self.len == 0 {
            return None;
        }
        // Scan the entire ring buffer (tombstone-safe).  Entries at indices
        // that were never written have `addrs[i] == 0` from zeroed init, so
        // they won't falsely match a real allocation address.
        for i in 0..TAG_MAP_CAPACITY {
            if self.addrs[i] == addr {
                let tag = self.tags[i];
                // Tombstone — do NOT compact (see doc comment above).
                self.addrs[i] = 0;
                if self.len > 0 {
                    self.len -= 1;
                }
                return Some(tag);
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------
// Global profiler state
// ---------------------------------------------------------------------------

/// Global profiler inner state.
///
/// Accessed exclusively through the public API functions below.
struct ProfilerInner {
    /// Currently active allocation tag.
    active_tag: AtomicU8,
    /// Whether tracing is enabled.
    enabled: AtomicBool,
    /// Monotonic tick counter (incremented on each traced event).
    tick: AtomicU64,
    /// Per-tag stats.
    stats: [TagStats; 4],
    /// Ring-buffer trace log.
    trace: TraceLog,
    /// Allocation-to-tag tracking for correct free attribution.
    tag_map: AllocationTagMap,
}

/// This is the global singleton – safe because the kernel is single-CPU and
/// interrupts are disabled during allocation.
static mut PROFILER: ProfilerInner = ProfilerInner {
    active_tag: AtomicU8::new(AllocationTag::Other as u8),
    enabled: AtomicBool::new(false),
    tick: AtomicU64::new(0),
    stats: [TagStats::zero(); 4],
    trace: TraceLog::new(),
    tag_map: AllocationTagMap::new(),
};

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Enable profiling (trace recording starts).
pub fn enable() {
    let p = unsafe { &*core::ptr::addr_of!(PROFILER) };
    p.enabled.store(true, Ordering::Release);
}

/// Disable profiling (trace recording stops, stats preserved).
pub fn disable() {
    let p = unsafe { &*core::ptr::addr_of!(PROFILER) };
    p.enabled.store(false, Ordering::Release);
}

/// Returns `true` if the profiler is currently enabled.
pub fn is_enabled() -> bool {
    let p = unsafe { &*core::ptr::addr_of!(PROFILER) };
    p.enabled.load(Ordering::Acquire)
}

/// Set the tag that will be attached to *all subsequent* allocations made
/// through the normal allocator while this tag is active.
///
/// This is typically called before entering a phase of the AI workload
/// (e.g. "now loading weights").
pub fn set_tag(tag: AllocationTag) {
    let p = unsafe { &*core::ptr::addr_of!(PROFILER) };
    p.active_tag.store(tag as u8, Ordering::Release);
}

/// Get the currently active allocation tag.
pub fn get_active_tag() -> AllocationTag {
    let p = unsafe { &*core::ptr::addr_of!(PROFILER) };
    let v = p.active_tag.load(Ordering::Acquire);
    // SAFETY: we only store valid discriminants.
    unsafe { AllocationTag::from_u8(v) }
}

/// Record an allocation manually.
///
/// This is called automatically by [`ProfilerAllocator::alloc`], but can also
/// be used directly when wrapping non-GlobalAlloc allocators.
pub fn record_alloc(size: usize, address: usize) {
    let inner = unsafe { &mut *core::ptr::addr_of_mut!(PROFILER) };
    if !inner.enabled.load(Ordering::Relaxed) {
        return;
    }
    let tick = inner.tick.fetch_add(1, Ordering::Relaxed);
    let tag_val = inner.active_tag.load(Ordering::Relaxed);
    let tag = unsafe { AllocationTag::from_u8(tag_val) };

    inner.stats[tag_val as usize].record_alloc(size);
    // Record the tag so that record_free can attribute the free to the
    // correct tag even if the active tag has changed by then.
    inner.tag_map.insert(address, tag_val);

    inner.trace.push(TraceEntry {
        timestamp: tick,
        tag,
        size,
        address,
        is_free: false,
    });
}

/// Record a deallocation manually.
pub fn record_free(size: usize, address: usize) {
    let inner = unsafe { &mut *core::ptr::addr_of_mut!(PROFILER) };
    if !inner.enabled.load(Ordering::Relaxed) {
        return;
    }
    let tick = inner.tick.fetch_add(1, Ordering::Relaxed);

    // Look up the tag that was active WHEN the allocation was made, so that
    // freeing after the active tag changes still attributes to the correct
    // category.  Fall back to the current active tag if the address wasn't
    // tracked (evicted from the ring buffer or never recorded).
    let tag_val = inner
        .tag_map
        .lookup_and_remove(address)
        .unwrap_or_else(|| inner.active_tag.load(Ordering::Relaxed));
    let tag = unsafe { AllocationTag::from_u8(tag_val) };

    inner.stats[tag_val as usize].record_free(size);

    inner.trace.push(TraceEntry {
        timestamp: tick,
        tag,
        size,
        address,
        is_free: true,
    });
}

/// Retrieve a snapshot of the current profiler statistics.
pub fn get_stats() -> ProfilerStats {
    let inner = unsafe { &*core::ptr::addr_of!(PROFILER) };
    let mut total_allocated: usize = 0;
    let mut peak_used: usize = 0;
    let mut total_allocation_count: usize = 0;
    let mut stats_copy: [TagStats; 4] = [TagStats::zero(); 4];

    // Copy stats atomically (relaxed is fine – this is a snapshot).
    for i in 0..4 {
        // We can't atomically read the whole struct, so read from the inner
        // under a "lock" (just a direct read, since kernel is single-threaded).
        let s = unsafe { &inner.stats[i] };
        stats_copy[i] = *s;
        total_allocated = total_allocated.wrapping_add(s.total_allocated);
        if s.peak_usage > peak_used {
            peak_used = s.peak_usage;
        }
        total_allocation_count = total_allocation_count.wrapping_add(s.allocation_count);
    }

    let trace_count = unsafe { inner.trace.count };

    ProfilerStats {
        per_tag: stats_copy,
        total_allocated,
        peak_used,
        total_allocation_count,
        trace_count,
    }
}

/// Clear all stats and trace entries.
pub fn clear_stats() {
    let inner = unsafe { &mut *core::ptr::addr_of_mut!(PROFILER) };
    inner.stats = [TagStats::zero(); 4];
    inner.trace = TraceLog::new();
}

/// Read the current trace entries (most recent first).
pub fn read_trace() -> &'static [TraceEntry] {
    let inner = unsafe { &*core::ptr::addr_of!(PROFILER) };
    inner.trace.entries()
}

// ---------------------------------------------------------------------------
// GlobalAlloc wrapper (profiler-aware allocator)
// ---------------------------------------------------------------------------

/// A `#[global_allocator]` wrapper that intercepts every allocation and
/// deallocation, records it in the profiler trace, and forwards to the
/// inner allocator.
///
/// # Type parameter
/// * `A` – the underlying allocator (e.g. `std::alloc::System`, or the kernel's
///   `BumpAllocator`).
///
/// # Example
/// ```ignore
/// use ankh::userspace::profiler::*;
///
/// #[global_allocator]
/// static ALLOC: ProfilerAllocator<std::alloc::System> =
///     ProfilerAllocator::new(std::alloc::System);
/// ```
pub struct ProfilerAllocator<A: GlobalAlloc + 'static> {
    inner: &'static A,
}

impl<A: GlobalAlloc + 'static> ProfilerAllocator<A> {
    /// Create a new profiler wrapper around `inner`.
    pub const fn new(inner: &'static A) -> Self {
        ProfilerAllocator { inner }
    }

    /// Borrow the inner allocator.
    pub fn inner(&self) -> &'static A {
        self.inner
    }
}

unsafe impl<A: GlobalAlloc + 'static> GlobalAlloc for ProfilerAllocator<A> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = self.inner.alloc(layout);
        if !ptr.is_null() {
            record_alloc(layout.size(), ptr as usize);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        record_free(layout.size(), ptr as usize);
        self.inner.dealloc(ptr, layout);
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = self.inner.alloc_zeroed(layout);
        if !ptr.is_null() {
            record_alloc(layout.size(), ptr as usize);
        }
        ptr
    }

    unsafe fn realloc(
        &self,
        ptr: *mut u8,
        layout: Layout,
        new_size: usize,
    ) -> *mut u8 {
        let old_size = layout.size();
        let new_ptr = self.inner.realloc(ptr, layout, new_size);
        if !new_ptr.is_null() {
            record_free(old_size, ptr as usize);
            record_alloc(new_size, new_ptr as usize);
        }
        new_ptr
    }
}

// ---------------------------------------------------------------------------
// Convenience print / display helpers (kernel-only)
// ---------------------------------------------------------------------------

/// Format a `ProfilerStats` snapshot into a human-readable string buffer.
///
/// Returns the number of bytes written (excluding NUL terminator).
pub fn format_stats_into(stats: &ProfilerStats, buf: &mut [u8]) -> usize {
    let mut pos = 0usize;

    pos = wr(pos, buf, "=== AI Memory Profiler Stats ===\n");
    for (i, tag_stats) in stats.per_tag.iter().enumerate() {
        let tag_name = match i {
            0 => "Weights  ",
            1 => "KVCache  ",
            2 => "Activation",
            _ => "Other    ",
        };
        pos = wr(pos, buf, tag_name);
        pos = wr(pos, buf, " | allocd: ");
        pos = wr_usize(pos, buf, tag_stats.total_allocated);
        pos = wr(pos, buf, "  freed: ");
        pos = wr_usize(pos, buf, tag_stats.total_freed);
        pos = wr(pos, buf, "  cur: ");
        pos = wr_usize(pos, buf, tag_stats.current_usage);
        pos = wr(pos, buf, "  peak: ");
        pos = wr_usize(pos, buf, tag_stats.peak_usage);
        pos = wr(pos, buf, "  #alloc: ");
        pos = wr_usize(pos, buf, tag_stats.allocation_count);
        pos = wr(pos, buf, "  #free: ");
        pos = wr_usize(pos, buf, tag_stats.free_count);
        pos = wr(pos, buf, "\n");
    }
    pos = wr(pos, buf, "--------------------------------\n");
    pos = wr(pos, buf, "Total allocated: ");
    pos = wr_usize(pos, buf, stats.total_allocated);
    pos = wr(pos, buf, "  Peak: ");
    pos = wr_usize(pos, buf, stats.peak_used);
    pos = wr(pos, buf, "  #allocs: ");
    pos = wr_usize(pos, buf, stats.total_allocation_count);
    pos = wr(pos, buf, "  #traces: ");
    pos = wr_usize(pos, buf, stats.trace_count);
    pos = wr(pos, buf, "\n");
    pos
}

/// Write a &str to buf at pos, returning new pos.
fn wr(mut pos: usize, buf: &mut [u8], s: &str) -> usize {
    for b in s.bytes() {
        if pos < buf.len() {
            buf[pos] = b;
            pos += 1;
        }
    }
    pos
}

/// Write a usize as a decimal string to buf at pos, returning new pos.
fn wr_usize(mut pos: usize, buf: &mut [u8], mut n: usize) -> usize {
    if n == 0 {
        if pos < buf.len() {
            buf[pos] = b'0';
            pos += 1;
        }
        return pos;
    }
    let mut digits = [0u8; 20];
    let mut i = 20;
    while n > 0 {
        i -= 1;
        digits[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    for &d in &digits[i..] {
        if pos < buf.len() {
            buf[pos] = d;
            pos += 1;
        }
    }
    pos
}
