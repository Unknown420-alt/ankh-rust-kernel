.code64
.section .boot64, "ax"

.globl _start64
_start64:
    # Reload segment registers for 64-bit mode
    movw $0x10, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %fs
    movw %ax, %gs
    movw %ax, %ss

    # Set up stack
    movq $stack_top, %rsp
    movq %rsp, %rbp

    # Clear direction flag
    cld

    # Zero BSS
    leaq __bss_start(%rip), %rdi
    leaq __bss_end(%rip), %rcx
    subq %rdi, %rcx
    cmpq $0, %rcx
    je 2f
    xorq %rax, %rax
    rep stosb
2:
    # Enable SSE/SSE2 for floating point
    movq %cr0, %rax
    andb $0xFB, %al
    orw $0x02, %ax
    movq %rax, %cr0

    movq %cr4, %rax
    orq $0x600, %rax
    movq %rax, %cr4

    subq $4, %rsp
    movl $0x1F80, (%rsp)
    ldmxcsr (%rsp)
    addq $4, %rsp

    # Initialize serial port for early boot messages
    call init_serial

    # Print early boot message
    leaq boot_msg(%rip), %rdi
    call serial_puts

    # Call Rust kernel_main(magic, info, mode)
    movq multiboot_info_ptr, %rdi
    xorq %rsi, %rsi
    xorq %rdx, %rdx
    call kernel_main

    # If kernel_main returns, halt
    jmp halt_loop
