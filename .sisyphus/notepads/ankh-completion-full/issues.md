
## Fixed: heap.rs build error - unexpected closing delimiter
- **Date:** 2026-05-12
- **File:** src/kernel/heap.rs
- **Root Cause:** File had massive duplication after kfree function ended at line 100 — 125+ lines of dangling code (duplicate kfree bodies with corrupted indentation) outside any function, plus an extra closing brace.
- **Fix:** Rewrote entire heap.rs from scratch with clean, properly indented kfree implementation containing: null check, mark-free, forward coalescing pass, backward coalescing pass via Option<*mut BlockHeader> scan.
- **Verification:** cargo build --release — only pre-existing error in src/kernel/paging.rs:236 (unrelated kernel_pml4 mutability) remains.
- **Preserved:** OOM returns null (not halt), bidirectional coalescing, same function signatures.

