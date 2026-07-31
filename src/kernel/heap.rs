//! Kernel Heap
//!
//! First-fit block allocator. Use `kmalloc` / `kfree` for general-purpose allocations.

use core::sync::atomic::{AtomicUsize, Ordering};

const CANARY_VALUE: u64 = 0xCAFE_BABE_CAFE_BABE;
const REDZONE_VALUE: u64 = 0xDEAD_BEEF_CAFE_BABE;

// Layout: [BlockHeader(24)][header-ptr(8)][user-data][redzone(8)]
// Minimum data for a viable block: header-ptr + min_user + redzone = 8+8+8
const MIN_BLOCK_DATA: usize = 24;

/// Maximum number of free blocks to consider for randomized allocation.
const MAX_CANDIDATES: usize = 4;

static mut HEAP_START: usize = 0;
static mut HEAP_END:   usize = 0;

/// LCG PRNG seed for freelist randomization.
static mut HEAP_SEED: usize = 0xABCD_EF01;

static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);
static ALLOC_TOTAL: AtomicUsize = AtomicUsize::new(0);
static HEAP_SIZE: AtomicUsize = AtomicUsize::new(0);

#[repr(C)]
struct BlockHeader {
    canary_before: u64,
    size: usize,
    used: bool,
}

/// Returns (used_bytes, total_bytes) for the heap.
pub fn heap_usage() -> (usize, usize) {
    (ALLOC_TOTAL.load(Ordering::Relaxed), HEAP_SIZE.load(Ordering::Relaxed))
}

pub fn init(start: usize, size: usize) {
    HEAP_SIZE.store(size, Ordering::Relaxed);
    unsafe {
        HEAP_START = start;
        HEAP_END   = start + size;
        let h = &mut *(HEAP_START as *mut BlockHeader);
        h.canary_before = CANARY_VALUE;
        h.size = size - core::mem::size_of::<BlockHeader>();
        h.used = false;
    }
    crate::kernel::io::early_print("[OK] Heap initialized\n");
}

pub fn kmalloc(size: usize) -> *mut u8 {
    if size == 0 {
        return core::ptr::null_mut();
    }
    let user_size = (size + 7) & !7;
    let need = user_size + 16;
    unsafe {
        let mut candidates: [usize; MAX_CANDIDATES] = [0; MAX_CANDIDATES];
        let mut count: usize = 0;
        let mut cur = HEAP_START;
        while cur < HEAP_END {
            let h = &*(cur as *const BlockHeader);
            if h.size > (HEAP_END - cur) {
                crate::kernel::io::early_print("[HEAP] CORRUPTION detected\n");
                return core::ptr::null_mut();
            }
            let block = cur + core::mem::size_of::<BlockHeader>();
            if !h.used && h.size >= need {
                if count < MAX_CANDIDATES {
                    candidates[count] = cur;
                    count += 1;
                }
            }
            cur = block + h.size;
        }
        if count == 0 {
            return core::ptr::null_mut();
        }
        let chosen = if count == 1 {
            candidates[0]
        } else {
            HEAP_SEED = HEAP_SEED
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            candidates[HEAP_SEED % count]
        };
        let h = &mut *(chosen as *mut BlockHeader);
        h.used = true;
        h.canary_before = CANARY_VALUE;
        let block = chosen + core::mem::size_of::<BlockHeader>();
        let remaining = h.size - need;
        if remaining >= core::mem::size_of::<BlockHeader>() + MIN_BLOCK_DATA {
            let split_addr = block + need;
            let split_h = &mut *(split_addr as *mut BlockHeader);
            split_h.canary_before = CANARY_VALUE;
            split_h.size = remaining - core::mem::size_of::<BlockHeader>();
            split_h.used = false;
            h.size = need;
        }
        *(block as *mut usize) = chosen;
        let returned_ptr = (block + 8) as *mut u8;
        let redzone_ptr = returned_ptr.add(user_size) as *mut u64;
        *redzone_ptr = REDZONE_VALUE;
        core::ptr::write_bytes(returned_ptr, 0, user_size);
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        ALLOC_TOTAL.fetch_add(user_size, Ordering::Relaxed);
        crate::kernel::perfcounters::PERF.inc_kalloc();
        returned_ptr
    }
}

/// Allocate `size` bytes aligned to `align` (power of two).
pub fn kmalloc_aligned(size: usize, align: usize) -> *mut u8 {
    let raw = kmalloc(size + align);
    if raw.is_null() {
        return core::ptr::null_mut();
    }
    let raw_usize = raw as usize;
    let aligned = (raw_usize + align - 1) & !(align - 1);
    unsafe {
        let header_addr = *(raw_usize as *const usize).offset(-1);
        *((aligned - 8) as *mut usize) = header_addr;
    }
    aligned as *mut u8
}

pub fn kfree(ptr: *mut u8) {
    if ptr.is_null() {
        return;
    }

    unsafe {
        // Retrieve the block-header address stored at ptr-8 by kmalloc/kmalloc_aligned
        let stored = *(ptr as *const usize).offset(-1);
        let h = &mut *(stored as *mut BlockHeader);

        // Double-free guard: skip if block is already free
        if !h.used {
            return;
        }

        // Canary check before freeing — leak on corruption
        if h.canary_before != CANARY_VALUE {
            crate::kernel::io::early_print("[HEAP] CANARY FAILURE (before) at 0x");
            crate::kernel::io::early_print_hex(stored);
            crate::kernel::io::early_print(" — leaking block\n");
            return; // Leak deliberately — do not free corrupted block
        }

        let returned_ptr = (stored as *mut u8).add(core::mem::size_of::<BlockHeader>() + 8);
        let user_data_size = h.size.saturating_sub(16);
        let redzone_ptr = returned_ptr.add(user_data_size) as *mut u64;
        if *redzone_ptr != REDZONE_VALUE {
            crate::kernel::io::early_print("[HEAP] CANARY FAILURE (redzone) at 0x");
            crate::kernel::io::early_print_hex(stored);
            crate::kernel::io::early_print(" — leaking block\n");
            return; // Leak deliberately
        }

        h.used = false;

        // Freelist poisoning
        let block_start = (stored as *mut u8).add(core::mem::size_of::<BlockHeader>());
        core::ptr::write_bytes(block_start, 0xDE, h.size);

        ALLOC_COUNT.fetch_sub(1, Ordering::Relaxed);
        ALLOC_TOTAL.fetch_sub(h.size.saturating_sub(16), Ordering::Relaxed);

        let freed_addr = stored;

        // --- Coalesce with NEXT block ---
        let next_addr = freed_addr + core::mem::size_of::<BlockHeader>() + h.size;
        if next_addr < HEAP_END {
            let next_h = &mut *(next_addr as *mut BlockHeader);
            if !next_h.used {
                // Absorb the next free block into the freed block
                h.size += core::mem::size_of::<BlockHeader>() + next_h.size;
            }
        }

        // --- Coalesce with PREVIOUS block ---
        // Walk from HEAP_START to find the block that ends exactly at freed_addr
        let mut cur = HEAP_START;
        while cur < freed_addr {
            let prev_h = &mut *(cur as *mut BlockHeader);
            // Corruption guard
            if prev_h.size > (HEAP_END - cur) {
                crate::kernel::io::early_print("[HEAP] CORRUPTION in kfree coalesce\n");
                break;
            }
            let next_cur = cur + core::mem::size_of::<BlockHeader>() + prev_h.size;
            if next_cur == freed_addr && !prev_h.used {
                // Merge the freed block (and whatever it absorbed forward) into the previous block
                prev_h.size += core::mem::size_of::<BlockHeader>() + h.size;
                break;
            }
            cur = next_cur;
        }
    }
}
