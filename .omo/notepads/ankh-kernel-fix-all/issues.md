## Known Issues Tracked in This Plan

### ARCH Critical (14 bugs)
1. entry.S: BSS symbol mismatch (_bss_start vs __bss_start)
2. entry.S: rep stosb writes past BSS end (corrupts memory)
3. entry.S: ldmxcsr loads from address 0x1F80 not value
4. entry.S: sti before IDT loaded
5. idt.rs: Vectors 16-19 not mapped (X87 FPU, AC, MC, XF)
6. idt.rs: Vector 15 = timer, wrong handler
7. isr.rs: Timer ISR yield before EOI
8. isr.rs: ret not iretq, error-code not consumed
9. tss.rs: RSP0 = unmapped 0xFFFF_FF00
10. tss.rs: Double fault IST stack = 4KB (overflow)
11. context.rs: Syscall entry pushes onto user stack
12. context.rs: r13/r14 overwritten
13. context.rs: UserContext struct layout reversed from push order
14. context.rs: context_switch RSP at offset 0xF8 (should be 0x80)
