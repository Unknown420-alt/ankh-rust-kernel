# ANKH Kernel Boot Entry Point
# This is the first code that executes when the kernel starts
# Supports both Multiboot2 and PVH ELF boot

.section .text

# PVH ELF Note for QEMU - MUST be in .note section at low file offset
# ELF note section for QEMU - tells it is a bootable x86_64 kernel
.section .note, "a"
.align 4
.globl pvh_start
pvh_start:
    .long 5           # namesize (length of "Linux\0")
    .long 16          # descsz (8 bytes entry + 8 bytes flags = 16)
    .long 0x200       # type (NT_X86_64)
    .asciz "Linux"    # name
    .align 4
    .quad _start      # entry point
    .quad 0           # flags
pvh_end:

.section .boot, "ax"

# Multiboot2 header (must be aligned)
.align 8
multiboot_header:
    .long 0xe85250d6              # Magic number
    .long 0                        # Architecture (0 = i386)
    .long multiboot_header_end - multiboot_header  # Header length
    .long 0x100000000 - (0xe85250d6 + 0 + (multiboot_header_end - multiboot_header))  # Checksum

    # Tag: Boot command line
    .word 2
    .word 0
    .long 8
    .long 0

    # Tag: Boot loader
    .word 3
    .word 0
    .long 8
    .long 0

    # Tag: Module alignment
    .word 6
    .word 0
    .long 8
    .long 0

    # Tag: Memory information
    .word 4
    .word 0
    .long 20
    .long 0         # Usable memory lower
    .long 0         # Usable memory upper

    # Tag: Framebuffer
    .word 5
    .word 0
    .long 24
    .long 0         # Width
    .long 0         # Height
    .long 0         # BPP
    .long 0         # Type (linear)

    # Tag: END
    .word 0
    .word 0
    .long 8
multiboot_header_end:

# Entry point
.globl _start
.type _start, @function
_start:
    # Disable interrupts
    cli
    
    # Load GDT
    lgdt gdt_descriptor
    
    # Load segment selectors
    movw $0x10, %ax    # Kernel data segment
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %fs
    movw %ax, %gs
    movw %ax, %ss
    
    # Load CS
    ljmp $0x08, $1f
    
1:
    # Set up stack
    movq $stack_top, %rsp
    
    # Set up stack for Rust main
    movq %rsp, %rbp
    
    # Zero BSS (if bootloader didn't)
    leaq _bss_start(%rip), %rsi
    leaq _bss_end(%rip), %rdi
    cmpq %rsi, %rdi
    je 2f
    xorq %rax, %rax
    movq $(_bss_end - _bss_start), %rcx
    rep stosb
2:
    # Enable SSE/SSE2 for floating point
    movq %cr0, %rax
    andb $0xFB, %al    # Clear EM (Emulation)
    orw $0x02, %ax     # Set MP
    movq %rax, %cr0
    
    movq %cr4, %rax
    orq $0x600, %rax   # Set OSXMMEXCPT, OSXSAVE
    movq %rax, %cr4
    
    # Enable x87 and SSE/SSE2/SSE3/SSSE3
    movq $0x1F80, %rax
    ldmxcsr (%rax)
    
    # Initialize page tables and enable PAE
    call initialize_paging
    
    # Enable long mode
    movq $0xC0000080, %rcx   # EFER MSR
    rdmsr
    orq $0x100, %rax         # LME (Long Mode Enable)
    wrmsr
    
    # Enable paging
    movq %cr0, %rax
    orq $0x80000000, %rax    # PG (Paging)
    movq %rax, %cr0
    
    # Load long mode GDT
    lgdt gdt64_descriptor
    
    # Reload CS
    ljmp $0x08, $3f

3:
    # Set up segment registers
    movw $0x10, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %fs
    movw %ax, %gs
    movw %ax, %ss
    
    # Set up FS/GS base for per-CPU data
    movq $0, %rax
    movq $0xC0000100, %rcx   # FS.base MSR
    wrmsr
    
    # Set up kernel GS base for per-CPU
    movq $per_cpu_area, %rax
    movq $0xC0000101, %rcx   # GS.base MSR
    wrmsr
    
    # Set up stack for kernel_main
    movq $stack_top, %rsp
    movq %rsp, %rbp
    
    # Initialize serial port for early boot messages
    call init_serial
    
    # Print early boot message
    leaq boot_msg(%rip), %rdi
    call serial_puts
    
    # Enable interrupts
    sti
    
    # Call Rust kernel_main
    call kernel_main
    
    # If kernel_main returns, halt
halt_loop:
    hlt
    jmp halt_loop

# 32-bit GDT
.align 8
gdt_start:
    # Null descriptor
    .quad 0
    
    # Kernel code segment (0x08)
    .word 0xFFFF       # Limit
    .word 0x0000       # Base (low)
    .byte 0x00         # Base (middle)
    .byte 0x9A         # Access: Present, Ring 0, Exec/Read
    .byte 0xCF         # Flags: 4K granularity, 64-bit
    .byte 0x00         # Base (high)
    
    # Kernel data segment (0x10)
    .word 0xFFFF
    .word 0x0000
    .byte 0x00
    .byte 0x92         # Access: Present, Ring 0, Read/Write
    .byte 0xCF
    .byte 0x00
    
gdt_end:

gdt_descriptor:
    .word gdt_end - gdt_start - 1
    .quad gdt_start

# 64-bit GDT
.align 8
gdt64_start:
    # Null descriptor
    .quad 0
    
    # Kernel code segment (0x08)
    .word 0xFFFF
    .word 0x0000
    .byte 0x00
    .byte 0x9A
    .byte 0xAF         # 64-bit flag set
    .byte 0x00
    
    # Kernel data segment (0x10)
    .word 0xFFFF
    .word 0x0000
    .byte 0x00
    .byte 0x92
    .byte 0xCF
    .byte 0x00
    
    # User code segment (0x1B) - with DPL=3 for user mode
    .word 0xFFFF
    .word 0x0000
    .byte 0x00
    .byte 0xFA         # Access: Present, Ring 3, Exec/Read
    .byte 0xAF         # 64-bit flag set
    .byte 0x00
    
    # User data segment (0x23) - with DPL=3 for user mode
    .word 0xFFFF
    .word 0x0000
    .byte 0x00
    .byte 0xF2         # Access: Present, Ring 3, Read/Write
    .byte 0xCF
    .byte 0x00
    
gdt64_end:

gdt64_descriptor:
    .word gdt64_end - gdt64_start - 1
    .quad gdt64_start

# Per-CPU area (temporary)
.align 16
per_cpu_area:
    .skip 4096
per_cpu_area_end:

# Boot stack
.align 16
stack:
    .skip 16384
stack_top:

# Serial port initialization and output functions

# Initialize COM1 serial port for 115200 8n1
init_serial:
    # Disable interrupts
    movb $0x00, %al
    outb %al, $0x3F9
    
    # Set DLAB to access divisor
    movb $0x80, %al
    outb %al, $0x3FB
    
    # Set divisor to 1 (115200 baud)
    movb $0x01, %al
    outb %al, $0x3F8
    movb $0x00, %al
    outb %al, $0x3F9
    
    # Set 8 bits, no parity, 1 stop bit (8n1)
    movb $0x03, %al
    outb %al, $0x3FB
    
    # Enable FIFO, clear TX/RX buffers
    movb $0x07, %al
    outb %al, $0x3FA
    
    # Disable DLAB again
    movb $0x03, %al
    outb %al, $0x3FB
    ret

# Write character to serial port
serial_putchar:
    # Wait for TX buffer to be empty (LSR bit 5)
1:  inb $0x3FD, %al
    testb $0x20, %al
    jz 1b
    # Write character from dil to serial
    movb %dil, %al
    outb %al, $0x3F8
    ret

# Write string to serial port
serial_puts:
    # Save callee-saved registers
    pushq %rbx
    # Load string pointer
    movq %rdi, %rbx
    xorq %rax, %rax
serial_puts_loop:
    # Load next character
    movb (%rbx,%rax,1), %cl
    # Check for null terminator
    testb %cl, %cl
    jz serial_puts_done
    # Call serial_putchar
    movb %cl, %dil
    call serial_putchar
    # Increment and continue
    incq %rax
    jmp serial_puts_loop
serial_puts_done:
    # Restore callee-saved registers
    popq %rbx
    ret

# Boot message
boot_msg:
    .asciz "[BOOT] Starting Ankh kernel...\r\n"

# External functions
.globl initialize_paging
.type initialize_paging, @function

# Make symbols visible to Rust
.globl halt
