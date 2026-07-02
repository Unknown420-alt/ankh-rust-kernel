//! Kernel Heap
//!
//! First-fit block allocator.
//! Use `kmalloc` / `kfree` for general-purpose allocations.

static mut HEAP_START: usize = 0;
static mut HEAP_END:   usize = 0;

#[repr(C)]
struct BlockHeader {
    size: usize,
    used: bool,
}

pub fn init(start: usize, size: usize) {
    unsafe {
        HEAP_START = start;
        HEAP_END   = start + size;
        let h = &mut *(HEAP_START as *mut BlockHeader);
        h.size = size - core::mem::size_of::<BlockHeader>();
        h.used = false;
    }
    crate::kernel::io::early_print("[OK] Heap initialized\n");
}

pub fn kmalloc(size: usize) -> *mut u8 {
    if size == 0 {
        return core::ptr::null_mut();
    }
    let align_size = (size + 7) & !7;
    unsafe {
        let mut cur = HEAP_START;
        while cur < HEAP_END {
            let h = &mut *(cur as *mut BlockHeader);
            let block = cur + core::mem::size_of::<BlockHeader>();
            if !h.used && h.size >= align_size {
                h.used = true;
                // Split: if remaining space can hold a header + min allocation, split
                let remaining = h.size - align_size;
                if remaining >= core::mem::size_of::<BlockHeader>() + 8 {
                    let split_addr = block + align_size;
                    let split_h = &mut *(split_addr as *mut BlockHeader);
                    split_h.size = remaining - core::mem::size_of::<BlockHeader>();
                    split_h.used = false;
                    h.size = align_size;
                }
                return block as *mut u8;
            }
            cur = block + h.size;
        }
    }
    // Return null on OOM instead of halting
    return core::ptr::null_mut();
}

pub fn kfree(ptr: *mut u8) {
    if ptr.is_null() {
        return;
    }

    unsafe {
        let h = &mut *((ptr as usize - core::mem::size_of::<BlockHeader>()) as *mut BlockHeader);

        // Double-free guard: skip if block is already free
        if !h.used {
            return;
        }
        h.used = false;

        let freed_addr = ptr as usize - core::mem::size_of::<BlockHeader>();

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
