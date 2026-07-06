/*
 * entry64.S — 64-bit kernel entry point, GDT, serial I/O, boot message.
 * Compiled as 64-bit (no -m32). Linked after boot32.S trampoline.
 *
 * boot32.S far-jumps here via: ljmp $0x08, $_start64
 * At that point: CPU is in IA-32e compatibility mode (LME+PAE+PG active).
 * The far jump to a 64-bit code segment (CS=0x08) switches to long mode.
 */

.section .text64, "ax", @progbits
.code64

.globl _start64
.type _start64, @function
_start64:
    /* Debug: write "64" to serial — RBX holds multiboot_info_ptr from boot32.S */
    movw    $0x3F8, %dx
    movb    $0x36, %al
    outb    %al, %dx
    movb    $0x34, %al
    outb    %al, %dx

    /* RBX survives cli/lgdt/segment-reloads/lretq — no need to push to stack */

    cli
    lgdt    gdt64_ptr

    movw    $0x10, %ax
    movw    %ax, %ds
    movw    %ax, %es
    movw    %ax, %fs
    movw    %ax, %gs
    movw    %ax, %ss

    pushq   $0x08
    leaq    1f(%rip), %rax
    pushq   %rax
    lretq
1:
    movq    $stack_top, %rsp
    movq    %rsp, %rbp

    /* Do NOT clear BSS here — boot32.S already did it before enabling paging.
     * Clearing BSS here would destroy the active page tables (pml4_table etc.)
     * which live in .bss at 0x21C000 and are currently in use by the CPU. */

    /* FPU/SSE setup */
    movq    %cr0, %rax
    andb    $0xFB, %al
    orw     $0x02, %ax
    movq    %rax, %cr0
    movq    %cr4, %rax
    orq     $0x600, %rax
    movq    %rax, %cr4
    subq    $4, %rsp
    movl    $0x1F80, (%rsp)
    ldmxcsr (%rsp)
    addq    $4, %rsp

    /* Debug: write "K" to serial */
    movw    $0x3F8, %dx
    movb    $0x4B, %al
    outb    %al, %dx

    /* RBX still holds multiboot_info_ptr — save to memory */
    movq    %rbx, multiboot_info_ptr(%rip)

    /* Write boot message using raw outb (bypass serial_putchar LSR poll) */
    leaq    boot_msg(%rip), %rsi
    movw    $0x3F8, %dx
1:  lodsb
    testb   %al, %al
    jz      1f
    outb    %al, %dx
    jmp     1b
1:
    movq    multiboot_magic, %rdi
    movq    multiboot_info_ptr, %rsi
    xorq    %rdx, %rdx

    /* Clear TF (Trap Flag) in RFLAGS — prevents debug exceptions during init */
    pushfq
    popq    %rax
    andq    $0xFFFFFFFFFFFFFEFF, %rax
    pushq   %rax
    popfq

    /* Disable ALL debug features FIRST (clear GD bit before accessing DR0-3) */
    xorq    %rax, %rax
    movq    %rax, %dr7
    /* Now safe to clear individual debug registers */
    movq    %rax, %dr0
    movq    %rax, %dr1
    movq    %rax, %dr2
    movq    %rax, %dr3

    call    kernel_main
    hlt
    jmp     .-1

/* ── 64-bit GDT ────────────────────────────────────────────────── */
.section .text64, "ax", @progbits
.align 8
gdt64_start:
    .quad 0
    .word 0xFFFF
    .word 0x0000
    .byte 0x00
    .byte 0x9A
    .byte 0xAF
    .byte 0x00
    .word 0xFFFF
    .word 0x0000
    .byte 0x00
    .byte 0x92
    .byte 0xCF
    .byte 0x00
gdt64_end:

gdt64_ptr:
    .word gdt64_end - gdt64_start - 1
    .quad gdt64_start

/* ── Serial I/O ─────────────────────────────────────────────────── */
init_serial:
    movw    $0x3F9, %dx
    movb    $0x00, %al
    outb    %al, %dx
    movw    $0x3FB, %dx
    movb    $0x80, %al
    outb    %al, %dx
    movw    $0x3F8, %dx
    movb    $0x01, %al
    outb    %al, %dx
    movw    $0x3F9, %dx
    movb    $0x00, %al
    outb    %al, %dx
    movw    $0x3FB, %dx
    movb    $0x03, %al
    outb    %al, %dx
    movw    $0x3FA, %dx
    movb    $0x07, %al
    outb    %al, %dx
    movw    $0x3FB, %dx
    movb    $0x03, %al
    outb    %al, %dx
    ret

serial_putchar:
    movw    $0x3FD, %dx
1:  inb     %dx, %al
    testb   $0x20, %al
    jz      1b
    movw    $0x3F8, %dx
    movb    %dil, %al
    outb    %al, %dx
    ret

serial_puts:
    pushq   %rbx
    movq    %rdi, %rbx
    xorq    %rax, %rax
2:  movb    (%rbx,%rax,1), %cl
    testb   %cl, %cl
    jz      3f
    movb    %cl, %dil
    call    serial_putchar
    incq    %rax
    jmp     2b
3:  popq    %rbx
    ret

boot_msg:
    .asciz "[BOOT] Starting Ankh kernel...\r\n"
