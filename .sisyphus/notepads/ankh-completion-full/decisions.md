# ANKH Kernel Completion (Full) - Decisions

## Task 3: Heap Allocator Enhancement

### Decision: Forward-then-Backward Coalescing Order
- **Choice**: Perform forward coalescing first, then backward coalescing
- **Rationale**: If both adjacent blocks are free, forward merge expands the current block, then backward merge absorbs the entire expanded block into the previous block. This creates one contiguous free block from three adjacent blocks. The reverse order would require retracing from the previous block's new position.
- **Tradeoff**: O(n) scan per free (walking from HEAP_START) is accepted because the kernel heap is bounded to a few MB.

### Decision: Slab Borrow Issue Fix
- **Choice**: Reorder operations in `add_page()` to read `free_head` before storing into `self.pages`
- **Rationale**: Minimal change that preserves existing slab allocator logic
- **Alternative considered**: Using raw pointer access through `self.pages` after storage (more complex, same result)
