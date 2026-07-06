## Architecture/Design Decisions

### Fix Strategy
1. Fix critical bugs first (boot crashes, memory corruption, security holes)
2. Fix major bugs (incorrect behavior that doesn't crash immediately)
3. Fix moderate bugs (code quality, edge cases, missing features)
4. Re-audit after all fixes

### Parallel Execution
Tasks touching different files can run in parallel:
- entry.S (assembly) — independent
- idt.rs / isr.rs — related, sequential within
- tss.rs — independent
- context.rs — independent
- gdt.rs — independent
- syscall.rs — independent from arch issues
- paging.rs — independent
- scheduler.rs — independent
