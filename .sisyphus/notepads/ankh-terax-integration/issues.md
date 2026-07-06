# Issues: Secrets Management Implementation

## Open Issues
1. **No current PID tracking** — The kernel has no reliable way to get the calling process's PID from syscall context. Using cap_namespace_id as a proxy, but this depends on the capability table being set up for the calling process.

2. **Shared mutable static warnings** — `KERNEL_CAP_TABLE.lookup()` triggers `static_mut_refs` warnings (same as existing codebase). Not critical but should be addressed project-wide.

3. **Init call not wired** — `secrets::init()` needs to be called from `kernel_main()` in a separate task. The module works without init (defaults to all-None), but stats won't print.

4. **Value stored with null bytes** — Since we use C strings, values are stored WITH null terminators embedded. Values containing null bytes mid-string wouldn't work correctly. This is by design for the text-based API key use case.

## Resolved Issues
- **Parameter count mismatch**: Initially designed with 5-6 parameters for set/get, but syscall handler only provides 3 args. Resolved by switching to C-string interface.
- **u64_to_str dependency**: Initial version referenced private `syscall::u64_to_str`. Resolved with local `usize_to_str` helper.

## 2026-05-10: Heap allocator � known limitations

### Backward coalescing not implemented
`kfree` only performs forward coalescing (merges freed block with the next block if free). Backward coalescing (merging with the previous block) requires scanning the entire heap. This means freed blocks adjacent to a preceding free block won't be merged, increasing fragmentation over time. Fix: either add a doubly linked list (prev_size before header), or accept the limitation for now.

### `heap::init` must be called before any allocation
The heap starts with HEAP_START = HEAP_END = 0. If `kmalloc` is called before `init`, it silently returns null. `ipc::init()` calls `kmalloc` without null-check � this is safe only if init runs early enough. Ensure kernel_main or boot code calls `heap::init` early.

### Slab alignment
Slab pages are allocated via `general_kmalloc(4096)` which provides 8-byte alignment, not true 4KB page alignment. For most slab use cases this is fine, but if hardware DMA or page-table operations need page-aligned memory, a separate allocation path would be needed.

### No slab page recycling
When all chunks in a slab page are freed, the page is not returned to the general allocator. A future improvement would be to check `free_count == total_chunks` after a slab free and deallocate/return the page.
