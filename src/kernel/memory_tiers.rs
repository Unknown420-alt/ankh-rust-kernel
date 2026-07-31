//! Tiered Physical Memory Allocator (AI-Native Memory Model)
//!
//! Implements three dedicated memory pools for AI/ML workload allocations:
//!
//! | Tier        | Alignment | Eviction  | Use case                       |
//! |-------------|-----------|-----------|--------------------------------|
//! | WeightsTier | 2 MB      | Never     | Large pinned model weights     |
//! | KVCacheTier | 4 KB      | LRU-2 appx| KV-cache blocks                |
//! | Activation  | 8 B       | Bulk reset| Short-lived layer activations  |
//!
//! Memory layout at init (configurable via `tier_init` / `init`):
//! ```text
//! [ Weights (50%) | KVCache (40%) | Activation (10%) ]
//! ```

use core::sync::atomic::AtomicU64;

// ---------------------------------------------------------------------------
// Public constants (backward-compatible names)
// ---------------------------------------------------------------------------

pub const MEMTIER_WEIGHTS: usize = 0;
pub const MEMTIER_KVCACHE: usize = 1;
pub const MEMTIER_ACTIVATION: usize = 2;
pub const MEMTIER_DEFAULT: usize = 3;

/// Default memory split ratios (parts per hundred).
const WEIGHTS_PCT: usize = 50;
const KV_CACHE_PCT: usize = 40;
const ACTIVATION_PCT: usize = 10;

/// Maximum number of tracked blocks in the Weights tier.
const MAX_WEIGHT_BLOCKS: usize = 32;
/// Maximum number of tracked blocks in the KVCache tier.
const MAX_KV_BLOCKS: usize = 2048;
/// Maximum number of tracked allocations in the Activation tier for individual free support.
const MAX_ACT_ALLOCS: usize = 128;

/// Default alignment requirements.
const WEIGHTS_ALIGN: usize = 2 * 1024 * 1024; // 2 MB
const KV_ALIGN: usize = 4096; // 4 KB
const ACT_ALIGN: usize = 8;

/// LRU-2 eviction threshold: start evicting when usage > this % of capacity.
const EVICT_THRESHOLD_PCT: usize = 80;

// ---------------------------------------------------------------------------
// Allocation tier enumeration (backward-compatible)
// ---------------------------------------------------------------------------

/// Identifies which memory pool an allocation should come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum AllocationTier {
    /// Long-lived model weight data (e.g., llama.cpp model loads).
    Weights = 0,
    /// KV-cache allocations (evictable, LRU-2).
    KVCache = 1,
    /// Activation tensor allocations (short-lived, bulk-free).
    Activation = 2,
    /// Falls through to the general-purpose kernel heap.
    Default = 3,
}

impl AllocationTier {
    /// Convert a raw `usize` (e.g. from a syscall argument) into an `AllocationTier`.
    pub const fn from_usize(v: usize) -> Self {
        match v {
            0 => AllocationTier::Weights,
            1 => AllocationTier::KVCache,
            2 => AllocationTier::Activation,
            _ => AllocationTier::Default,
        }
    }

    /// Human-readable tier name.
    pub const fn name(&self) -> &'static str {
        match self {
            AllocationTier::Weights => "Weights",
            AllocationTier::KVCache => "KVCache",
            AllocationTier::Activation => "Activation",
            AllocationTier::Default => "Default",
        }
    }
}

// ===================================================================
// Tier statistics
// ===================================================================

/// Snapshot of runtime statistics for a single memory tier.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct TierStats {
    /// Friendly name.
    pub name: &'static str,
    /// Total managed size in bytes.
    pub total_size: usize,
    /// Currently allocated bytes.
    pub used_size: usize,
    /// Free bytes.
    pub free_size: usize,
    /// Peak used bytes recorded.
    pub peak_used: usize,
    /// Number of successful allocation calls.
    pub allocation_count: usize,
    /// Number of free calls.
    pub free_count: usize,
    /// Number of evictions performed (KV tier only).
    pub eviction_count: usize,
    /// Current internal fragmentation estimate (0 = none, 100 = worst).
    pub fragmentation_pct: usize,
}

impl TierStats {
    const fn zero(name: &'static str) -> Self {
        TierStats {
            name,
            total_size: 0,
            used_size: 0,
            free_size: 0,
            peak_used: 0,
            allocation_count: 0,
            free_count: 0,
            eviction_count: 0,
            fragmentation_pct: 0,
        }
    }
}

/// Combined statistics for all three tiers.
#[derive(Debug, Clone)]
pub struct AllTierStats {
    pub weights: TierStats,
    pub kvcache: TierStats,
    pub activation: TierStats,
}

// ===================================================================
// Block descriptor (for Weights & KVCache tiers)
// ===================================================================

#[derive(Clone, Copy)]
struct BlockDesc {
    /// Base physical/virtual address.
    base: usize,
    /// Size in bytes.
    size: usize,
    /// Access frequency counter (KV tier only).
    access_count: u64,
    /// Whether this block is currently allocated.
    allocated: bool,
}

impl BlockDesc {
    const fn free() -> Self {
        BlockDesc {
            base: 0,
            size: 0,
            access_count: 0,
            allocated: false,
        }
    }
}

// ===================================================================
// Weights tier – large 2 MB aligned blocks, pinned, never evicted
// ===================================================================

struct WeightsTier {
    base: usize,
    size: usize,
    free_list: [BlockDesc; MAX_WEIGHT_BLOCKS],
    free_count: usize,
    stats: TierStats,
}

impl WeightsTier {
    const fn new() -> Self {
        WeightsTier {
            base: 0,
            size: 0,
            free_list: [BlockDesc::free(); MAX_WEIGHT_BLOCKS],
            free_count: 0,
            stats: TierStats::zero("Weights"),
        }
    }

    fn init(&mut self, base: usize, size: usize) {
        self.base = base;
        self.size = size;
        self.free_count = 1;
        self.free_list[0] = BlockDesc {
            base,
            size,
            access_count: 0,
            allocated: false,
        };
        self.stats = TierStats {
            name: "Weights",
            total_size: size,
            used_size: 0,
            free_size: size,
            peak_used: 0,
            allocation_count: 0,
            free_count: 0,
            eviction_count: 0,
            fragmentation_pct: 0,
        };
    }

    fn alloc(&mut self, size: usize, alignment: usize) -> Option<(usize, usize)> {
        for i in 0..self.free_count {
            let block = self.free_list[i];
            if block.allocated || block.size < size {
                continue;
            }
            let align_offset = if block.base % alignment == 0 {
                0
            } else {
                alignment - (block.base % alignment)
            };
            let alloc_base = block.base + align_offset;
            let required = size + align_offset;
            if block.size < required {
                continue;
            }
            let remaining = block.size - required;
            if remaining < WEIGHTS_ALIGN {
                // Use entire block (waste small remainder).
                self.free_list[i].allocated = true;
            } else {
                // Split: allocate from the start, keep remainder free.
                self.free_list[i].base = alloc_base + size;
                self.free_list[i].size = remaining;
                if self.free_count < MAX_WEIGHT_BLOCKS {
                    self.free_list[self.free_count] = BlockDesc {
                        base: alloc_base,
                        size,
                        access_count: 0,
                        allocated: true,
                    };
                    self.free_count += 1;
                }
            }
            self.stats.used_size += size;
            self.stats.free_size = self.size - self.stats.used_size;
            self.stats.allocation_count += 1;
            if self.stats.used_size > self.stats.peak_used {
                self.stats.peak_used = self.stats.used_size;
            }
            return Some((alloc_base, size));
        }
        None
    }

    fn free(&mut self, base: usize) -> bool {
        for i in 0..MAX_WEIGHT_BLOCKS {
            let block = &mut self.free_list[i];
            if block.allocated && block.base == base {
                block.allocated = false;
                self.stats.used_size = self.stats.used_size.wrapping_sub(block.size);
                self.stats.free_size = self.size - self.stats.used_size;
                self.stats.free_count += 1;
                self.coalesce();
                return true;
            }
        }
        false
    }

    fn contains(&self, addr: usize) -> bool {
        self.size > 0 && addr >= self.base && addr < self.base + self.size
    }

    fn coalesce(&mut self) {
        let mut i = 0;
        while i < self.free_count {
            if self.free_list[i].allocated { i += 1; continue; }
            let mut j = i + 1;
            while j < self.free_count {
                if self.free_list[j].allocated { j += 1; continue; }
                let i_end = self.free_list[i].base + self.free_list[i].size;
                if self.free_list[j].base == i_end {
                    self.free_list[i].size += self.free_list[j].size;
                    self.free_list[j] = self.free_list[self.free_count - 1];
                    self.free_count -= 1;
                    continue;
                }
                let j_end = self.free_list[j].base + self.free_list[j].size;
                if self.free_list[i].base == j_end {
                    self.free_list[j].size += self.free_list[i].size;
                    self.free_list[i] = self.free_list[self.free_count - 1];
                    self.free_count -= 1;
                    i = j.wrapping_sub(1);
                    break;
                }
                j += 1;
            }
            i += 1;
        }
    }

    fn stats(&self) -> TierStats {
        let mut s = self.stats;
        s.fragmentation_pct = if s.free_size == 0 {
            0
        } else {
            let mut max_free = 0usize;
            for i in 0..self.free_count {
                if !self.free_list[i].allocated && self.free_list[i].size > max_free {
                    max_free = self.free_list[i].size;
                }
            }
            if max_free == 0 { 0 } else { 100 - (max_free * 100 / s.free_size) }
        };
        s
    }
}

// ===================================================================
// KVCache tier – 4 KB aligned, LRU-2 eviction
// ===================================================================

struct KVCacheTier {
    base: usize,
    size: usize,
    blocks: [BlockDesc; MAX_KV_BLOCKS],
    block_count: usize,
    stats: TierStats,
    global_clock: AtomicU64,
}

impl KVCacheTier {
    const fn new() -> Self {
        KVCacheTier {
            base: 0,
            size: 0,
            blocks: [BlockDesc::free(); MAX_KV_BLOCKS],
            block_count: 0,
            stats: TierStats::zero("KVCache"),
            global_clock: AtomicU64::new(1),
        }
    }

    fn init(&mut self, base: usize, size: usize) {
        self.base = base;
        self.size = size;
        self.block_count = 1;
        self.blocks[0] = BlockDesc {
            base,
            size,
            access_count: 1,
            allocated: false,
        };
        self.stats = TierStats {
            name: "KVCache",
            total_size: size,
            used_size: 0,
            free_size: size,
            peak_used: 0,
            allocation_count: 0,
            free_count: 0,
            eviction_count: 0,
            fragmentation_pct: 0,
        };
        self.global_clock = AtomicU64::new(1);
    }

    fn alloc(&mut self, size: usize, alignment: usize) -> Option<(usize, usize)> {
        // 1. Try to find a free block that fits.
        if let Some(result) = self.alloc_free(size, alignment) {
            return Some(result);
        }
        // 2. Check if we need to evict (usage > threshold).
        let usage_pct = if self.size > 0 {
            self.stats.used_size * 100 / self.size
        } else {
            0
        };
        if usage_pct < EVICT_THRESHOLD_PCT {
            return None; // not full enough to bother evicting
        }
        // 3. Evict least-frequently-accessed blocks until we have space.
        const MAX_EVICT_ITERATIONS: usize = 1000;
        let mut evicted = 0usize;
        let mut iterations = 0usize;
        while evicted < size && iterations < MAX_EVICT_ITERATIONS {
            iterations += 1;
            let victim = self.find_eviction_victim();
            match victim {
                Some(idx) => {
                    let freed_size = self.blocks[idx].size;
                    self.blocks[idx].allocated = false;
                    self.stats.used_size = self.stats.used_size.wrapping_sub(freed_size);
                    self.stats.eviction_count += 1;
                    evicted += freed_size;
                    self.coalesce();
                }
                None => break,
            }
        }
        // 4. Retry after eviction.
        if let Some(result) = self.alloc_free(size, alignment) {
            return Some(result);
        }
        None
    }

    fn alloc_free(&mut self, size: usize, alignment: usize) -> Option<(usize, usize)> {
        for i in 0..self.block_count {
            if self.blocks[i].allocated || self.blocks[i].size < size {
                continue;
            }
            let base = self.blocks[i].base;
            let align_offset = if base % alignment == 0 {
                0
            } else {
                alignment - (base % alignment)
            };
            let alloc_base = base + align_offset;
            let required = size + align_offset;
            if self.blocks[i].size < required {
                continue;
            }
            let remaining = self.blocks[i].size - required;
            if remaining < KV_ALIGN {
                self.blocks[i].allocated = true;
                self.blocks[i].access_count = 1;
            } else {
                self.blocks[i].base = alloc_base + size;
                self.blocks[i].size = remaining;
                let new_idx = self.block_count;
                if new_idx >= MAX_KV_BLOCKS {
                    self.blocks[i].allocated = true;
                    self.blocks[i].access_count = 1;
                } else {
                    self.blocks[new_idx] = BlockDesc {
                        base: alloc_base,
                        size,
                        access_count: 1,
                        allocated: true,
                    };
                    self.block_count = new_idx + 1;
                }
            }
            self.stats.used_size += size;
            self.stats.free_size = self.size - self.stats.used_size;
            self.stats.allocation_count += 1;
            if self.stats.used_size > self.stats.peak_used {
                self.stats.peak_used = self.stats.used_size;
            }
            return Some((alloc_base, size));
        }
        None
    }

    fn find_eviction_victim(&self) -> Option<usize> {
        let mut victim_idx = None;
        let mut min_access = u64::MAX;
        for i in 0..self.block_count {
            if self.blocks[i].allocated && self.blocks[i].access_count < min_access {
                min_access = self.blocks[i].access_count;
                victim_idx = Some(i);
            }
        }
        victim_idx
    }

    fn free(&mut self, base: usize) -> bool {
        for i in 0..self.block_count {
            if self.blocks[i].allocated && self.blocks[i].base == base {
                self.blocks[i].allocated = false;
                self.stats.used_size = self.stats.used_size.wrapping_sub(self.blocks[i].size);
                self.stats.free_size = self.size - self.stats.used_size;
                self.stats.free_count += 1;
                self.coalesce();
                return true;
            }
        }
        false
    }

    fn contains(&self, addr: usize) -> bool {
        self.size > 0 && addr >= self.base && addr < self.base + self.size
    }

    fn access(&mut self, base: usize) {
        for i in 0..self.block_count {
            if self.blocks[i].allocated && self.blocks[i].base == base {
                self.blocks[i].access_count = self.blocks[i].access_count.wrapping_add(1);
                return;
            }
        }
    }

    fn reclaim(&mut self, target_bytes: usize) -> usize {
        let mut reclaimed = 0usize;
        while reclaimed < target_bytes {
            let victim = self.find_eviction_victim();
            match victim {
                Some(idx) if self.blocks[idx].allocated => {
                    let freed = self.blocks[idx].size;
                    self.blocks[idx].allocated = false;
                    self.stats.used_size = self.stats.used_size.wrapping_sub(freed);
                    self.stats.eviction_count += 1;
                    reclaimed += freed;
                    self.coalesce();
                }
                _ => break,
            }
        }
        reclaimed
    }

    fn coalesce(&mut self) {
        let mut i = 0;
        while i < self.block_count {
            if self.blocks[i].allocated { i += 1; continue; }
            let mut j = i + 1;
            while j < self.block_count {
                if self.blocks[j].allocated { j += 1; continue; }
                let i_end = self.blocks[i].base + self.blocks[i].size;
                if self.blocks[j].base == i_end {
                    self.blocks[i].size += self.blocks[j].size;
                    self.blocks[j] = self.blocks[self.block_count - 1];
                    self.block_count -= 1;
                    continue;
                }
                let j_end = self.blocks[j].base + self.blocks[j].size;
                if self.blocks[i].base == j_end {
                    self.blocks[j].size += self.blocks[i].size;
                    self.blocks[i] = self.blocks[self.block_count - 1];
                    self.block_count -= 1;
                    i = j.wrapping_sub(1);
                    break;
                }
                j += 1;
            }
            i += 1;
        }
    }

    fn stats(&self) -> TierStats {
        let mut s = self.stats;
        s.fragmentation_pct = if s.free_size == 0 {
            0
        } else {
            let mut max_free = 0usize;
            for i in 0..self.block_count {
                if !self.blocks[i].allocated && self.blocks[i].size > max_free {
                    max_free = self.blocks[i].size;
                }
            }
            if max_free == 0 { 0 } else { 100 - (max_free * 100 / s.free_size) }
        };
        s
    }
}

// ===================================================================
// Activation tier – small, fast bump allocator, bulk-reset
// ===================================================================

struct ActivationTier {
    base: usize,
    size: usize,
    bump: usize,
    end: usize,
    stats: TierStats,
    snapshot: usize,
    /// Tracks active allocations (base, size) for individual free support.
    allocs: [(usize, usize); MAX_ACT_ALLOCS],
    alloc_count: usize,
    /// Bytes freed via individual free() calls (not yet reclaimed by bump reset).
    freed_bytes: usize,
}

impl ActivationTier {
    const fn new() -> Self {
        ActivationTier {
            base: 0,
            size: 0,
            bump: 0,
            end: 0,
            stats: TierStats::zero("Activation"),
            snapshot: 0,
            allocs: [(0, 0); MAX_ACT_ALLOCS],
            alloc_count: 0,
            freed_bytes: 0,
        }
    }

    fn init(&mut self, base: usize, size: usize) {
        self.base = base;
        self.size = size;
        self.bump = base;
        self.end = base + size;
        self.snapshot = base;
        self.alloc_count = 0;
        self.freed_bytes = 0;
        self.stats = TierStats {
            name: "Activation",
            total_size: size,
            used_size: 0,
            free_size: size,
            peak_used: 0,
            allocation_count: 0,
            free_count: 0,
            eviction_count: 0,
            fragmentation_pct: 0,
        };
    }

    fn alloc(&mut self, size: usize, alignment: usize) -> Option<(usize, usize)> {
        let align_offset = if self.bump % alignment == 0 {
            0
        } else {
            alignment - (self.bump % alignment)
        };
        let alloc_base = self.bump + align_offset;
        if alloc_base + size > self.end {
            return None;
        }
        self.bump = alloc_base + size;
        self.stats.used_size = self.bump - self.base;
        self.stats.free_size = self.size - self.stats.used_size;
        self.stats.allocation_count += 1;
        if self.stats.used_size > self.stats.peak_used {
            self.stats.peak_used = self.stats.used_size;
        }
        // Record allocation for individual free support
        if self.alloc_count < MAX_ACT_ALLOCS {
            self.allocs[self.alloc_count] = (alloc_base, size);
            self.alloc_count += 1;
        }
        Some((alloc_base, size))
    }

    fn free(&mut self, base: usize) -> bool {
        // Look up the allocation to get its size
        let mut found_size = None;
        for i in 0..self.alloc_count {
            if self.allocs[i].0 == base {
                found_size = Some(self.allocs[i].1);
                // Remove from tracking by swapping with last
                self.allocs[i] = self.allocs[self.alloc_count - 1];
                self.alloc_count -= 1;
                break;
            }
        }
        if let Some(sz) = found_size {
            self.stats.used_size = self.stats.used_size.saturating_sub(sz);
            self.stats.free_size = self.size - self.stats.used_size;
            self.stats.free_count += 1;
            self.freed_bytes += sz;
            true
        } else {
            self.stats.free_count += 1;
            true
        }
    }

    fn reset(&mut self) {
        self.bump = self.base;
        self.stats.used_size = 0;
        self.stats.free_size = self.size;
        self.alloc_count = 0;
        self.freed_bytes = 0;
    }

    fn take_snapshot(&mut self) {
        self.snapshot = self.bump;
    }

    fn rollback(&mut self) {
        self.bump = self.snapshot;
        self.stats.used_size = self.bump - self.base;
        self.stats.free_size = self.size - self.stats.used_size;
    }

    fn contains(&self, addr: usize) -> bool {
        self.size > 0 && addr >= self.base && addr < self.base + self.size
    }

    fn stats(&self) -> TierStats {
        let mut s = self.stats;
        s.fragmentation_pct = 0;
        s
    }
}

// ===================================================================
// Global tier manager
// ===================================================================

static mut TIERS: TierManager = TierManager::new();

struct TierManager {
    weights: WeightsTier,
    kvcache: KVCacheTier,
    activation: ActivationTier,
    initialized: bool,
}

impl TierManager {
    const fn new() -> Self {
        TierManager {
            weights: WeightsTier::new(),
            kvcache: KVCacheTier::new(),
            activation: ActivationTier::new(),
            initialized: false,
        }
    }

    fn init(&mut self, base: usize, total_size: usize) {
        let w_size = total_size * WEIGHTS_PCT / 100;
        let k_size = total_size * KV_CACHE_PCT / 100;
        let a_size = total_size - w_size - k_size;
        let w_base = base;
        let k_base = w_base + w_size;
        let a_base = k_base + k_size;
        self.weights.init(w_base, w_size);
        self.kvcache.init(k_base, k_size);
        self.activation.init(a_base, a_size);
        self.initialized = true;
    }
}

// ===================================================================
// New-style public API
// ===================================================================

/// Initialize the tiered memory allocator.
///
/// Carves `total_size` bytes starting at `base` into three pools:
/// - Weights:  ~50% (large, pinned)
/// - KVCache:  ~40% (medium, LRU-2 evictable)
/// - Activation: ~10% (small, bump)
///
/// # Safety
/// Must be called exactly once, before any tier allocation.
pub unsafe fn init(base: usize, total_size: usize) {
    TIERS.init(base, total_size);
}

/// Allocate from the Weights tier. Returns a pointer, or null on failure.
pub fn alloc_weights(size: usize) -> Option<*mut u8> {
    let tiers = unsafe { &mut TIERS };
    if !tiers.initialized { return None; }
    tiers.weights.alloc(size, WEIGHTS_ALIGN).map(|(addr, _)| addr as *mut u8)
}

/// Allocate from the KVCache tier. May evict existing entries (LRU-2).
pub fn alloc_kvcache(size: usize) -> Option<*mut u8> {
    let tiers = unsafe { &mut TIERS };
    if !tiers.initialized { return None; }
    tiers.kvcache.alloc(size, KV_ALIGN).map(|(addr, _)| addr as *mut u8)
}

/// Allocate from the Activation tier (fast bump-pointer).
pub fn alloc_activation(size: usize) -> Option<*mut u8> {
    let tiers = unsafe { &mut TIERS };
    if !tiers.initialized { return None; }
    tiers.activation.alloc(size, ACT_ALIGN).map(|(addr, _)| addr as *mut u8)
}

/// Free a Weights-tier allocation.
pub fn free_weights(ptr: *mut u8) {
    if ptr.is_null() { return; }
    let tiers = unsafe { &mut TIERS };
    tiers.weights.free(ptr as usize);
}

/// Free a KVCache-tier allocation.
pub fn free_kvcache(ptr: *mut u8) {
    if ptr.is_null() { return; }
    let tiers = unsafe { &mut TIERS };
    tiers.kvcache.free(ptr as usize);
}

/// Free an Activation-tier allocation (no-op; use `reset_activation` for bulk-free).
pub fn free_activation(ptr: *mut u8) {
    if ptr.is_null() { return; }
    let tiers = unsafe { &mut TIERS };
    tiers.activation.free(ptr as usize);
}

/// Reset the entire activation tier (frees all activation memory at once).
pub fn reset_activation() {
    let tiers = unsafe { &mut TIERS };
    tiers.activation.reset();
}

/// Mark a KVCache block as accessed (increments its LRU-2 counter).
pub fn access_kvcache(ptr: *mut u8) {
    if ptr.is_null() { return; }
    let tiers = unsafe { &mut TIERS };
    tiers.kvcache.access(ptr as usize);
}

/// Evict KVCache entries until `target_bytes` have been reclaimed.
pub fn reclaim_kvcache(target_bytes: usize) -> usize {
    let tiers = unsafe { &mut TIERS };
    tiers.kvcache.reclaim(target_bytes)
}

/// Save an activation-tier snapshot (for partial rollback).
pub fn snapshot_activation() {
    let tiers = unsafe { &mut TIERS };
    tiers.activation.take_snapshot();
}

/// Roll activation tier back to the last snapshot.
pub fn rollback_activation() {
    let tiers = unsafe { &mut TIERS };
    tiers.activation.rollback();
}

/// Get statistics for all three tiers.
pub fn get_tier_stats() -> AllTierStats {
    let tiers = unsafe { &TIERS };
    AllTierStats {
        weights: tiers.weights.stats(),
        kvcache: tiers.kvcache.stats(),
        activation: tiers.activation.stats(),
    }
}

// ===================================================================
// Backward-compatible API (used by heap.rs, syscall.rs, mod.rs)
// ===================================================================

/// Initialise the three tier pools from a contiguous memory region. (old API)
pub fn tier_init(base: usize, total_size: usize) {
    unsafe { TIERS.init(base, total_size); }
}

/// Allocate from a tier by `AllocationTier` enum. (old API)
pub fn tier_alloc(size: usize, tier: AllocationTier) -> *mut u8 {
    if size == 0 { return core::ptr::null_mut(); }
    match tier {
        AllocationTier::Weights => {
            alloc_weights(size).unwrap_or(core::ptr::null_mut())
        }
        AllocationTier::KVCache => {
            alloc_kvcache(size).unwrap_or(core::ptr::null_mut())
        }
        AllocationTier::Activation => {
            alloc_activation(size).unwrap_or(core::ptr::null_mut())
        }
        AllocationTier::Default => core::ptr::null_mut(),
    }
}

/// Returns `true` when `addr` falls inside **any** tier pool. (old API)
pub fn tier_contains(addr: usize) -> bool {
    let tiers = unsafe { &TIERS };
    tiers.weights.contains(addr)
        || tiers.kvcache.contains(addr)
        || tiers.activation.contains(addr)
}

/// Free a pointer previously returned by `tier_alloc`. (old API)
/// Automatically determines which tier the pointer belongs to.
pub fn tier_free(addr: usize) {
    if addr == 0 { return; }
    let tiers = unsafe { &mut TIERS };
    if tiers.weights.contains(addr) {
        tiers.weights.free(addr);
    } else if tiers.kvcache.contains(addr) {
        tiers.kvcache.free(addr);
    } else if tiers.activation.contains(addr) {
        tiers.activation.free(addr);
    }
    // else: not a tier address – ignore.
}

/// Print tier info to the serial port. (old API)
pub fn print_tier_info() {
    let stats = get_tier_stats();
    let mut buf = [0u8; 512];
    let len = format_tier_stats_into(&stats, &mut buf);
    let s = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
    // Try to write to COM1 serial.
    unsafe {
        if let Some(port) = crate::kernel::io::SerialPort::new(crate::kernel::io::COM1_PORT) {
            port.write_string(s);
        }
    }
}

/// Return the per-tier allocation limits used by tier_init. (convenience)
pub fn tier_split(total_size: usize) -> (usize, usize, usize) {
    let w = total_size * WEIGHTS_PCT / 100;
    let k = total_size * KV_CACHE_PCT / 100;
    let a = total_size - w - k;
    (w, k, a)
}

// ===================================================================
// Formatting helper
// ===================================================================

/// Format tier stats into a human-readable byte buffer.
/// Returns the number of bytes written.
pub fn format_tier_stats_into(stats: &AllTierStats, buf: &mut [u8]) -> usize {
    let mut pos = 0usize;
    pos = write_str(pos, buf, "=== Tiered Memory Allocator Stats ===\n");
    pos = write_tier_line(pos, buf, &stats.weights, "Weights");
    pos = write_tier_line(pos, buf, &stats.kvcache, "KVCache");
    pos = write_tier_line(pos, buf, &stats.activation, "Activation");
    pos = write_str(pos, buf, "------------------------------------\n");
    pos
}

fn write_str(mut pos: usize, buf: &mut [u8], s: &str) -> usize {
    for b in s.bytes() {
        if pos < buf.len().saturating_sub(1) { buf[pos] = b; pos += 1; }
    }
    pos
}

fn write_tier_line(mut pos: usize, buf: &mut [u8], ts: &TierStats, label: &str) -> usize {
    pos = write_str(pos, buf, label);
    pos = write_str(pos, buf, " | total:");
    pos = push_usize(pos, buf, ts.total_size);
    pos = write_str(pos, buf, " used:");
    pos = push_usize(pos, buf, ts.used_size);
    pos = write_str(pos, buf, " free:");
    pos = push_usize(pos, buf, ts.free_size);
    pos = write_str(pos, buf, " peak:");
    pos = push_usize(pos, buf, ts.peak_used);
    pos = write_str(pos, buf, " allocs:");
    pos = push_usize(pos, buf, ts.allocation_count);
    if ts.eviction_count > 0 {
        pos = write_str(pos, buf, " evict:");
        pos = push_usize(pos, buf, ts.eviction_count);
    }
    pos = write_str(pos, buf, " frag:");
    pos = push_usize(pos, buf, ts.fragmentation_pct);
    pos = write_str(pos, buf, "%\n");
    pos
}

fn push_usize(mut pos: usize, buf: &mut [u8], n: usize) -> usize {
    if n == 0 {
        if pos < buf.len() - 1 { buf[pos] = b'0'; pos += 1; }
        return pos;
    }
    let mut digits = [0u8; 20];
    let mut i = 20;
    let mut v = n;
    while v > 0 {
        i -= 1;
        digits[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    for &d in &digits[i..] {
        if pos < buf.len() - 1 { buf[pos] = d; pos += 1; }
    }
    pos
}

// ===================================================================
// Tests
// ===================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_weights_alloc_free() {
        unsafe { init(0x100_0000_0000, 64 * 1024 * 1024) }
        let ptr = alloc_weights(2 * 1024 * 1024);
        assert!(ptr.is_some());
        free_weights(ptr.unwrap());
    }

    #[test]
    fn test_kvcache_alloc_free() {
        unsafe { init(0x200_0000_0000, 64 * 1024 * 1024) }
        let ptr = alloc_kvcache(4096);
        assert!(ptr.is_some());
        free_kvcache(ptr.unwrap());
    }

    #[test]
    fn test_activation_alloc_and_reset() {
        unsafe { init(0x300_0000_0000, 64 * 1024 * 1024) }
        let a = alloc_activation(128).unwrap();
        let b = alloc_activation(64).unwrap();
        assert_ne!(a, b);
        reset_activation();
        let c = alloc_activation(128).unwrap();
        assert_eq!(c, a); // same start after reset
    }

    #[test]
    fn test_kvcache_eviction() {
        unsafe { init(0x400_0000_0000, 16 * 1024 * 1024) }
        let mut allocs: [Option<*mut u8>; 100] = [None; 100];
        for i in 0..100 { allocs[i] = alloc_kvcache(4096); }
        let ok = allocs.iter().filter(|p| p.is_some()).count();
        assert!(ok > 0);
        for p in allocs.iter().flatten() { free_kvcache(*p); }
    }

    #[test]
    fn test_reclaim() {
        unsafe { init(0x500_0000_0000, 16 * 1024 * 1024) }
        let ptr = alloc_kvcache(4096).unwrap();
        assert!(reclaim_kvcache(4096) >= 4096);
        free_kvcache(ptr);
    }

    #[test]
    fn test_tier_stats() {
        unsafe { init(0x600_0000_0000, 64 * 1024 * 1024) }
        let _w = alloc_weights(2 * 1024 * 1024);
        let _k = alloc_kvcache(4096);
        let _a = alloc_activation(256);
        let stats = get_tier_stats();
        assert!(stats.weights.total_size > 0);
        assert!(stats.kvcache.allocation_count >= 1);
    }

    #[test]
    fn test_old_api_compat() {
        tier_init(0x700_0000_0000, 64 * 1024 * 1024);
        let ptr = tier_alloc(4096, AllocationTier::KVCache);
        assert!(!ptr.is_null());
        assert!(tier_contains(ptr as usize));
        tier_free(ptr as usize);
    }
}
