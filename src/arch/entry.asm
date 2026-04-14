#!/bin/bash
# ANKH Kernel Entry Point
# Sets up minimal environment and jumps to Rust kernel_main

.set ALIGN,    1<<0             # align loaded modules on page boundaries
.set MEMINFO,   1<<1             # provide memory map
.set FLAGS,     ALIGN | MEMINFO   # this is the Multiboot 'flag' field
.set MAGIC,     0x1BADB002       # 'magic number' lets bootloader find the header
.set CHECKSUM, -(MAGIC + FLAGS)  # checksum required

# Multiboot header - must be in first 8192 bytes
.section .multiboot
.align 4
    .long MAGIC
    .long FLAGS
    .long CHECKSUM

# Boot stack - 16KB stack
.section .bss
.align 16
stack_bottom:
.skip 16384
stack_top:

# Kernel code
.section .text
.global _start
.type _start, @function

_start:
    # Set up stack
    movq $stack_top, %rsp
    
    # Disable interrupts until we're ready
    cli
    
    # Load GDT
    lgdt gdt_descriptor(%rip)
    
    # Reload code segment
    movq $0x08, %rax
    pushq %rax
    lea .Lreload_gdt(%rip), %rax
    pushq %rax
    retfq
    
.Lreload_gdselect_t:
    movw $0x10, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %fs
    movw %ax, %gs
    movw %ax, %ss
    
    # Set up page tables (will be done in Rust)
    # For now, we'll identity map the first 4MB
    
    # Enable paging
    movq %cr3, %rax
    movq %rax, %cr3
    
    movq %cr0, %rax
    orq $0x80000000, %rax
    movq %rax, %cr0
    
    # Jump to Rust kernel
    call kernel_main
    
    # If kernel returns, halt
halt_loop:
    hlt
    jmp halt_loop

.size _start, . - _start

# GDT
.section .data
.align 16
gdt_start:
    # Null descriptor
    .quad 0
    
    # Code segment (base=0, limit=0xFFFFF, type=code)
    .word 0xFFFF       # limit
    .word 0x0000       # base (low)
    .byte 0x00         # base (middle)
    .byte 0x9A         # access (present, ring 0, code, read)
    .byte 0xCF         # granularity (4K, 32-bit)
    .byte 0x00         # base (high)
    
    # Data segment (base=0, limit=0xFFFFF, type=data)
    .word 0xFFFF
    .word 0x0000
    .byte 0x00
    .byte 0x92         # access (present, ring 0, data, write)
    .byte 0xCF
    .byte 0x00
    
gdt_end:

gdt_descriptor:
    .word gdt_end - gdt_start - 1
    .quad gdt_start
