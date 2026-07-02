//! Boot assembly — MINIMAL 64-bit boot (for PVH direct boot)
//!
//! NOTE: entry.S (full boot entry), multiboot.S, and switch.S are NOT included here.
//! They are included directly from main.rs to avoid duplicate-symbol linkage errors
//! between the lib and bin crate roots. See main.rs for those includes.
use core::arch::global_asm;

// Minimal PVH-only entry point that assumes 64-bit mode
global_asm!(
    r#"
/* Multiboot2 header — for GRUB */
.section .multiboot2, "a"
.align 8
mb2_header:
    .long 0xe85250d6
    .long 0
    .long mb2_end - mb2_header
    .long -(0xe85250d6 + 0 + (mb2_end - mb2_header))
    .word 0; .word 0; .long 8
mb2_end:

.section .text.boot, "ax", @progbits

.globl xen_start32
.type xen_start32, @function
xen_start32:
    cli
    leaq boot_stack_top(%rip), %rsp

    /* Debug: print boot message via port 0xE9 */
    leaq msg1(%rip), %rdi; call debug_puts
    leaq msg2(%rip), %rdi; call debug_puts

    sti
    call kernel_main

    leaq msg_err(%rip), %rdi; call debug_puts
halt_loop:
    hlt; jmp halt_loop

debug_puts:
    pushq %rbx; pushq %r12
    movq %rdi, %r12; xorq %rbx, %rbx
1:  movb (%r12,%rbx,1), %cl
    testb %cl, %cl; jz 2f
    movw $0xE9, %dx; movb %cl, %al; out %al, %dx
    incq %rbx; jmp 1b
2:  popq %r12; popq %rbx; ret

msg1: .asciz "\r\n=== ANKH AI Kernel v0.2.0 ===\r\n"
msg2: .asciz "[BOOT] xen_start32 entered\r\n"
msg_err: .asciz "\r\n[ERR] kernel_main returned!\r\n"

.section .text.boot, "ax", @progbits
.align 16
boot_stack:
    .skip 32768
boot_stack_top:
"#,
    options(att_syntax)
);
