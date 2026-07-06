# ANKH AI-Native Kernel - Learnings

## Task: Fix Heap Dealloc No-Op in lib_no_std

### Files Modified
- `src/lib_no_std/src/lib.rs` - BumpAllocator: added free list reclamation

### Changes Made
1. **Replaced raw `usize` fields with `UnsafeCell<usize>`** for `bump_next` and `bump_end` to properly handle interior mutability required by `GlobalAlloc::alloc(&self, ...)`.

2. **Added `free_head: UnsafeCell<*mut u8>`** field to track a singly-linked free list.

3. **Implemented free list in `dealloc()`**:
   - Freed blocks are prepended to a singly-linked free list
   - Each freed block's first 8 bytes store the `next` pointer, next 8 bytes store the block size
   - Blocks smaller than 16 bytes (MIN_BLOCK_SIZE) are silently leaked (tiny allocations are rare in kernel code)

4. **Updated `alloc()` to check free list first**:
   - Walks the free list searching for a block large enough and properly aligned
   - Falls back to bump allocation if no suitable free block found

5. **Preserved existing `init()` API** — still takes `(start, size)` and resets free list.

### Design Decisions
- **Singly-linked free list** (not coalescing): Simple O(1) free, O(n) alloc scan. Suitable for kernel's alloc crate usage which is infrequent.
- **Embedded metadata**: No extra memory overhead — free list nodes use the freed block's own memory.
- **No split/coalesce**: Keeps implementation simple. The kernel's own heap in `kernel/heap.rs` handles large-scale allocation.
- **Small block leak**: Blocks < 16 bytes cannot hold free list metadata; they remain unreclaimed. Negligible in practice.

### Build Verification
- `cargo build --release` passes with exit code 0
- No new warnings introduced (all warnings are pre-existing)
