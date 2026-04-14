//! Multiboot Header for ANKH Kernel
//! 
//! This header tells GRUB how to boot our kernel

.section .multiboot, "a"

.align 4

/// Multiboot magic number
.set MULTIBOOT_MAGIC, 0x1BADB002

/// Multiboot flags: 
/// - bit 0: align modules on page (4KB) boundaries
/// - bit 1: provide memory map
/// - bit 2: provide video info
.set MULTIBOOT_FLAGS, 0x00010003

/// Multiboot header
multiboot_header:
    .long MULTIBOOT_MAGIC
    .long MULTIBOOT_FLAGS
    .long -(MULTIBOOT_MAGIC + MULTIBOOT_FLAGS)
    .long 0x100000  // Header address
    .long 0x100000  // Load address
    .long 0x100000  // Load end address
    .long 0x100000  // BSS end address
    .long 0x100000  // Entry address
    .word 0         // Graphics mode
    .word 80        // Graphics width
    .word 25        // Graphics height
    .byte 0         // Graphics depth

/// Entry point for multiboot
.section .text
.global _start
.type _start, @function

_start:
    # Save multiboot info pointer (passed in ebx)
    movq %rbx, %r15
    
    # Set up stack
    movq $stack_top, %rsp
    
    # Clear direction flag
    cld
    
    # Zero out BSS
    movq $__bss_start, %rdi
    movq $__bss_end, %rcx
    subq %rdi, %rcx
    xorq %rax, %rax
    rep stosb
    
    # Pass multiboot info to kernel_main
    movq %r15, %rdi
    
    # Jump to Rust kernel
    call kernel_main
    
    # If kernel_main returns, halt
    jmp halt_loop

halt_loop:
    hlt
    jmp halt_loop

.size _start, . - _start

.section .bss
.align 16
stack:
    .skip 16384
stack_top:
