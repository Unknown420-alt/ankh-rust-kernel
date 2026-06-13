# ANKH Kernel Boot Entry Point
# This is the first code that executes when the kernel starts
# Supports both Multiboot2 and PVH ELF boot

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
    # Save multiboot info pointer (ebx/rbx from bootloader)
    movq %rbx, multiboot_info_ptr(%rip)
    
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
    leaq __bss_start(%rip), %rdi
    leaq __bss_end(%rip), %rcx
    subq %rdi, %rcx
    cmpq $0, %rcx
    je 2f
    xorq %rax, %rax
    cld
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
    subq $4, %rsp
    movl $0x1F80, (%rsp)
    ldmxcsr (%rsp)
    addq $4, %rsp
    
    # Initialize page tables and enable PAE
    call initialize_paging

    # Check CPU supports long mode via CPUID
    movl $0x80000000, %eax
    cpuid
    cmpl $0x80000001, %eax
    jb  no_long_mode
    movl $0x80000001, %eax
    cpuid
    testl $0x20000000, %edx   # Bit 29: LM (Long Mode)
    jz  no_long_mode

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
    xorl %edx, %edx          # Clear high 32 bits for wrmsr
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
    
    # Note: interrupts are NOT enabled here. IDT setup happens in
    # kernel_main → arch::boot::init() → idt::init(). The sti is done
    # in boot.rs AFTER idt::init() to prevent spurious interrupts
    # from triple-faulting before the IDT is loaded.
    
    # Call Rust kernel_main
    call kernel_main
    
    # If kernel_main returns, halt
no_long_mode:
    hlt
    jmp no_long_mode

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
    .byte 0x8F         # Flags: 4K granularity, 32-bit (no L bit)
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

.code32
initialize_paging:
    # Enable PAE (Physical Address Extension) in CR4 bit 5
    movl %cr4, %eax
    orl $0x20, %eax
    movl %eax, %cr4

    # PML4[0] -> PDPT (Present | Writable)
    movl $pdpt_table, %eax
    orl  $0x03, %eax
    movl %eax, pml4_table
    movl $0x0,  pml4_table + 4

    # PDPT[0] -> PD (Present | Writable)
    movl $pd_table, %eax
    orl  $0x03, %eax
    movl %eax, pdpt_table
    movl $0x0,  pdpt_table + 4

    # PD[0]: 2MB huge page at physical 0x0 (Present | Writable | HugePage)
    movl $0x00000083, pd_table
    movl $0x0,         pd_table + 4

    # PD[1]: 2MB huge page at physical 0x200000
    movl $0x00200083, pd_table + 8
    movl $0x0,         pd_table + 12

    # Load PML4 physical address into CR3
    movl $pml4_table, %eax
    movl %eax, %cr3

    ret
.code64

# Make symbols visible to Rust
.globl halt

# Page table storage (zeroed via BSS)
.section .bss
.align 4096
pml4_table:
    .skip 4096
pdpt_table:
    .skip 4096
pd_table:
    .skip 4096

# Multiboot info pointer saved from ebx at _start
.section .data
.align 8
.globl multiboot_info_ptr
multiboot_info_ptr:
    .quad 0
