# ANKH Kernel Completion (Full) - Learnings

## Task 3: Heap Allocator Enhancement

### Files Modified
- `src/kernel/heap.rs` - Bidirectional coalescing in kfree + pre-existing slab fix

### Changes Made

1. **Bidirectional coalescing in `kfree()`** (line 324+):
   - Forward coalescing: merge freed block with next block if free (preserved existing logic)
   - Backward coalescing: walk block list from HEAP_START to find preceding block; if free, merge current block into it (O(n) scan, acceptable for bounded kernel heap)
   - Order matters: forward merge happens FIRST, then backward merge absorbs the possibly-expanded block
   - Updated doc comment from "coalesced with a following free block" to "coalesced with adjacent free blocks (both forward and backward)"

2. **OOM handling verification**:
   - `kmalloc()` already returns null on OOM (no changes needed)
   - `kzalloc()` already checks null and returns null on OOM (no changes needed)
   - `general_kmalloc()` already returns null_mut() when no free block found
   - Slab allocator `alloc()` returns null when page limit exhausted
   - File comment states: "On out-of-memory, kmalloc returns null instead of halting"

3. **Pre-existing slab borrow-check fix** (lines 158-177):
   - `add_page()` had E0503/E0506 errors: after `self.pages = Some(page)`, compiler disallows accessing `page.free_head`
   - Fix: take the first chunk from `page` BEFORE storing it into `self.pages`, then update via `self.pages`
   - Functionally equivalent, no algorithm change

### Build Verification
- `cargo build --release` passes with exit code 0
- No new warnings introduced

## Task 13: Shell Pipe Operator (Wave 3)

### Files Modified
- `src/userspace/shell.rs` - Enhanced pipe capture and input passthrough

### Changes Made

1. **Fixed `echo` capture** (`execute_and_capture`):
   - Before: used raw `self.buf` and `self.buf_pos` to find echo message boundary (fragile)
   - After: uses parsed `cmd` parameter directly (`&cmd[5..]`) for echo message content

2. **Fixed `pwd` capture** (`execute_and_capture`):
   - Before: hardcoded `"/"` as captured output
   - After: reads actual `self.cwd` via direct field copy to local buffer
   - Note: cannot use `get_cwd_str()` because it borrows `self` immutably, preventing write to `self.pipe_buf`

3. **Added capture support for additional commands** (`execute_and_capture`):
   - `version`/`ver`: captures "ANKH OS v0.1.0"
   - `cpu`: captures detected CPU feature flags (TSC, APIC, SSE, AVX)
   - `mem`: captures memory info string
   - `help`: captures command list string

4. **Enhanced `execute_with_input` for piped passthrough**:
   - `version`/`ver`: prints piped input then version (e.g., `echo foo | version` → "foo ANKH OS v0.1.0")
   - `cpu`: prints piped input then CPU features
   - `ls`/`help`: shows piped input before executing normally

### Architecture Notes
- Kernel IPC pipes exist in `kernel/ipc.rs` (4096-byte circular buffer with atomic read/write positions), but shell uses buffer-based approach since there's no process fork model
- Pipe buffer limited to 256 bytes (fits in stack/local buffers)
- Borrow checker pattern: when both reading a field and writing another field of `self`, use direct field access or copy to local buffer instead of helper methods that return references

### Build Verification
- `cargo build --release` passes with exit code 0
- No new warnings introduced (83 pre-existing warnings only)
