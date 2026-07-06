# Learning: Secrets Management System

## Built
- `src/kernel/secrets.rs` â€” New module for secure key-value storage
  - 64 max secrets, 64-byte keys, 512-byte values
  - Null-terminated C-string interface (matching `do_open` pattern)
  - Capability-based access control via existing kernel cap table
  - Owner namespace tracking via cap_namespace_id
  - Grant system for delegating access to other capabilities
  - Functions: do_secrets_set, do_secrets_get, do_secrets_delete, do_secrets_list
  - Internal: do_secrets_grant, do_secrets_revoke for access delegation

## Key Patterns
- Static mutable arrays for global state (like `OPEN_FILES` in syscall.rs)
- Syscall handler accepts 3 args (rdi, rsi, rdx via Linux x86_64 convention)
- Null-terminated C strings for user-space data (matching do_open)
- Negative errno-style error codes
- Capability ID 0 = kernel-initiated access (bootstrap)
- `copy_cstring_from_user()` helper for safe user string reads

## Syscall Numbers (265-268)
- 265: SYS_SECRETS_SET(cap_id, key_ptr, value_ptr) â€” Create/update secret
- 266: SYS_SECRETS_GET(cap_id, key_ptr, buf_ptr) â€” Read secret value
- 267: SYS_SECRETS_DELETE(cap_id, key_ptr, unused) â€” Delete secret
- 268: SYS_SECRETS_LIST(cap_id, buf_ptr, buf_len) â€” List accessible keys

## 2026-05-10: Heap allocator enhancements (src/kernel/heap.rs)

### Changes Made
- **OOM handling**: `kmalloc` now returns `null` on OOM instead of halting CPU with `hlt` loop
- **Block splitting**: `kmalloc` splits oversized blocks (leftover = 48 bytes) to reduce fragmentation
- **Forward coalescing**: `kfree` merges the freed block with the next block if it's also free
- **Slab allocator**: Added slab caches for sizes 32, 64, 128, 256 bytes — small allocations are served from fixed-size pages (4096 bytes each) carved into equal chunks; free chunks tracked via singly-linked list
- **`kzalloc`**: New convenience fn that zeroes memory after allocation

### API Compatibility
- `kmalloc(size: usize) -> *mut u8` — unchanged signature, changed OOM semantics (null ptr)
- `kfree(ptr: *mut u8)` — unchanged signature, added forward coalescing
- `init(start, size)` — unchanged
- New: `kzalloc(size: usize) -> *mut u8` — zeroed allocation

### Key Design Decisions
- Slab pages are themselves allocated via `general_kmalloc(4096)`, creating a clean layering
- Slab check happens first in `kfree` (address range walk); if the ptr doesn't fall in any slab range, it falls back to the general heap
- `#[repr(C)]` for `BlockHeader` and `SlabPage` ensures deterministic layout for pointer arithmetic
- No backward coalescing implemented — forward only (O(n) backward scan deemed unnecessary for current workloads)
- Maximum 64 pages per slab size class (limits worst-case kfree scan to ~256 pages)
