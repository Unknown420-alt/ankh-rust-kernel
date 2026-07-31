# ANKH Kernel Boot Entry Point
# GRUB enters in 32-bit protected mode — boot32.S trampoline handles 32→64 transition
# This file contains only the 64-bit entry point (entered after trampoline)

.section .text, "ax"

.globl _start64
.type _start64, @function
_start64:
    # Debug: write "64" to serial to confirm 64-bit entry
    movw $0x3F8, %dx
    movb $0x36, %al    # '6'
    outb %al, %dx
    movb $0x34, %al    # '4'
    outb %al, %dx

    movq %rbx, multiboot_info_ptr(%rip)
    cli
    lgdt gdt_descriptor
    movw $0x10, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %fs
    movw %ax, %gs
    movw %ax, %ss
    pushq $0x08
    leaq 1f(%rip), %rax
    pushq %rax
    lretq
1:
    movq $stack_top, %rsp
    movq %rsp, %rbp
    leaq __bss_start(%rip), %rdi
    leaq __bss_end(%rip), %rcx
    subq %rdi, %rcx
    cmpq $0, %rcx
    je 2f
    xorq %rax, %rax
    cld
    rep stosb
2:
    movq %cr0, %rax
    andb $0xFB, %al
    orw $0x02, %ax
    movq %rax, %cr0
    movq %cr4, %rax
    orq $0x600, %rax         # bits 9(OSFXSR)+10(OSXMMEXCPT) - unconditional

    # Check SMEP (bit 20) and SMAP (bit 21) via CPUID
    # CPUID.01H gives max standard leaf in EAX
    movl $0x01, %eax
    cpuid
    cmpl $7, %eax
    jl 1f                    # skip SMEP/SMAP if CPUID leaf 7 not supported

    movl $7, %eax
    xorl %ecx, %ecx          # CPUID.07H, ECX=0 → EBX=feature flags
    cpuid
    testl $0x80, %ebx        # bit 7 = SMEP
    jz 2f
    orq $0x100000, %rax      # set SMEP (bit 20)
2:  testl $0x100000, %ebx      # bit 20 = SMAP
    jz 1f
    orq $0x200000, %rax      # set SMAP (bit 21)
1:  movq %rax, %cr4
    subq $4, %rsp
    movl $0x1F80, (%rsp)
    ldmxcsr (%rsp)
    addq $4, %rsp
    call init_serial
    leaq boot_msg(%rip), %rdi
    call serial_puts
    movq multiboot_info_ptr, %rdi
    xorq %rsi, %rsi
    xorq %rdx, %rdx
    call kernel_main
    hlt
    jmp .-1

# GDT
.align 8
gdt_start:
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
gdt_end:

gdt_descriptor:
    .word gdt_end - gdt_start - 1
    .quad gdt_start

# Serial port
init_serial:
    movw $0x3F9, %dx
    movb $0x00, %al
    outb %al, %dx
    movw $0x3FB, %dx
    movb $0x80, %al
    outb %al, %dx
    movw $0x3F8, %dx
    movb $0x01, %al
    outb %al, %dx
    movw $0x3F9, %dx
    movb $0x00, %al
    outb %al, %dx
    movw $0x3FB, %dx
    movb $0x03, %al
    outb %al, %dx
    movw $0x3FA, %dx
    movb $0x07, %al
    outb %al, %dx
    movw $0x3FB, %dx
    movb $0x03, %al
    outb %al, %dx
    ret

serial_putchar:
    movw $0x3FD, %dx
1:  inb %dx, %al
    testb $0x20, %al
    jz 1b
    movw $0x3F8, %dx
    movb %dil, %al
    outb %al, %dx
    ret

serial_puts:
    pushq %rbx
    movq %rdi, %rbx
    xorq %rax, %rax
2:
    movb (%rbx,%rax,1), %cl
    testb %cl, %cl
    jz 3f
    movb %cl, %dil
    call serial_putchar
    incq %rax
    jmp 2b
3:
    popq %rbx
    ret

boot_msg:
    .asciz "[BOOT] Starting Ankh kernel...\r\n"

# Per-CPU area
.align 16
per_cpu_area:
    .skip 4096

# Boot stack (64KB — must be large enough for deep call chains + ISR frames)
.align 16
stack:
    .skip 65536
stack_top:

# Page table storage
.section .bss
.align 4096
.globl pml4_table
pml4_table:
    .skip 4096
.globl pdpt_table
pdpt_table:
    .skip 4096
.globl pd_table
pd_table:
    .skip 4096

# Multiboot info pointer
.section .data
.align 8
.globl multiboot_info_ptr
multiboot_info_ptr:
    .quad 0
