# ANKH Kernel — Fix All Audit Bugs

Fix all ~150+ bugs identified in comprehensive audit across 4 subsystems. Organized by criticality in parallel-friendly batches with verification gates.

## TODOs

1. [x] entry.S boot bugs — fix BSS symbols, rep stosb bounds, ldmxcsr from address, sti before IDT loaded
2. [x] IDT/ISR fixes — map vectors 16-19, fix timer handler vector 15, timer ISR yield before EOI, ret→iretq for breakpoint, consume error-code
3. [x] TSS double-fault stack — fix RSP0 unmapped 0xFFFF_FF00, increase IST stack 4KB→8KB
4. [x] Context switch struct — fix UserContext field order, context_switch RSP offset 0xF8→0x80, syscall entry user stack, r13/r14 overwritten
5. [x] GDT/segment fixes — remove L=1 from 32-bit code, fix wrmsr GS_BASE low 32 bits, reload segment registers after lgdt
6. [x] entry.S moderate — add CLD, reload SS, CPUID long mode check, fix PIT divisor overflow
7. [x] ISR/dead code — atomic TIMER_TICKS, fix switch.S offsets, remove dead page_fault_handler, fix hex64 reversed, accessed/dirty setters
8. [x] Boot init order — fix keyboard init late, fix sti position, save multiboot info pointer
9. [x] do_execve ELF to correct PML4 — write ELF into new process page tables not kernel identity-mapped
10. [x] setup_user_page_tables USER bit — add USER flag to all user-space page table entries
11. [x] PML4 address resolution — PML4[0] points to user PD not kernel higher-half
12. [x] do_clone PID fix — eliminate NEXT_PID double-increment, copy registers/page tables/FDs/signals
13. [x] Signal handling PID hardcode — fix PID=1 in do_sigaction, do_sigprocmask, do_sigreturn, signal_check_frame
14. [x] do_execve kernel stack leak — fix enter_user_mode() never returning
15. [x] do_brk allocation — implement actual heap extension instead of identity function
16. [x] Syscall dispatch — route 20+ unimplemented syscalls to proper handlers or ENOSYS
17. [x] Task stack leak — separate kernel_stack from user_stack (both = stack_top)
18. [x] Cooperative scheduling — PIT timer handler calls schedule() for round-robin
19. [x] yield_now() panic path — fix unwrap() after checking for None
20. [x] Process state transitions — ProcessState::Created transitions to Running
21. [x] destroy_process_pml4() — per-process page table cleanup on exit
22. [x] Minor kernel fixes — fix duplicate SYS_YIELD, VFS not RAMFS, signal frame slot indices, signal bounds, remove dead scheduler code
23. [x] ATA PIO — replace mov with in/out instructions for real hardware
24. [x] ATA IDENTIFY — read 256 words from DATA register only, not control regs
25. [x] ATA LBA48 — fix hybrid LBA28/LBA48, missing high-register writes
26. [x] ATA PIO write — fix high byte to Error instead of DATA word
27. [x] Pipe write/read buffer overflow — fix never decrementing writable/readable in loop
28. [x] Pipe wrap-around — add % PIPE_SIZE to write_pos/read_pos
29. [x] TCP doff_flags — change u8 to u16, fix 8-bit field shifts
30. [x] Device I/O — handle_request actually performs I/O, not just validation
31. [x] Memory tiers — call tier_init() so allocators return real memory not None
32. [x] Memory tiers allocated flag — fix block marked allocated: false
33. [x] Time subsystem — fix UPTIME_MS 10x off, sleep unit mismatch 10x too long
34. [x] ATA robustness — model string, hardcoded LBA48, PIO 16-bit words, spin-loop timeouts, secondary channel
35. [x] Pipe integration — add SIGPIPE, pipe() syscall dispatch
36. [x] PIPES initialization — fix MaybeUninit never initialized
37. [x] Network stack — fix loopback MTU vs buffer, NIC driver, ARP, TCP state machine
38. [x] VFS abstraction — not thin RAMFS wrapper, FileSystem trait, mount() path resolution
39. [x] Device naming — fix 64/server claim, /dev/sda at root
40. [x] Syscall number sync — fix 6/11 userspace numbers mismatching kernel (read/write/open/close/exit/getpid)
41. [x] AI syscall sync — fix 0/9 AI numbers matching kernel, model_load vs batch_start
42. [x] BumpAllocator init — call init() so bump_end != 0, allocations return non-null
43. [x] build.rs PVH fix — work for debug builds too, not just release
44. [x] Uncompiled source files — integrate 14 files (1000+ lines) into build
45. [x] Profiler fixes — record_free() active tag, wrapping_add corruption
46. [x] Shell syscall bypass — remove 16+ direct kernel calls, route through syscall layer
47. [x] no_std compat — fix to_string() requiring alloc crate
48. [x] Missing syscall wrappers — add read/write/open/close, fix negative fd/offset as usize
49. [x] Userspace minor fixes — ai_inference null-ptr, error fallthrough, bump align, serial divisor, VGA scroll, shell char read
50. [x] Build/config fixes — opt-level, ENTRY symbol, stack segment, 3-arg kernel handler
51. [x] Build verification — cargo build succeeds, lsp_diagnostics clean
52. [x] Full re-audit — parallel audit all 4 subsystems for regressions
53. [ ] Fix any regressions found in re-audit

## Final Verification Wave

F1. Architecture reviewer — verify all arch layer fixes
F2. Kernel core reviewer — verify all syscall/scheduler/process fixes
F3. FS/IPC/Drivers reviewer — verify all driver/network/pipe fixes
F4. Userspace/build reviewer — verify all userspace/build fixes
