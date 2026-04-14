# Minimal x86_64 user mode test program
# Runs in ring 3, prints message to serial port, halts
# Target: ELF64

.code64

.globl _start
.type _start, @function

_start:
    # Set up stack in user space (near top of 32-bit address space)
    mov $0x7FFF0000, %rsp
    
    # Save base pointer
    push %rbp
    mov %rsp, %rbp
    
    # Print message
    leaq message(%rip), %rsi
print_loop:
    movb (%rsi), %al
    test %al, %al
    jz halt
    call serial_putc
    inc %rsi
    jmp print_loop
    
halt:
    cli
    hlt
    jmp halt

# Serial port output (COM1: I/O port 0x3F8)
# Uses inline delay for simplicity in user mode
serial_putc:
    push %rcx
    push %rdx
    
    # Wait for transmit buffer empty (Line Status Register at 0x3FD)
    mov $0x3FD, %dx
wait_loop:
    in %dx, %al
    test $0x20, %al    # Bit 5: Transmit buffer empty
    jz wait_loop
    
    # Send character in %al
    mov $0x3F8, %dx
    out %al, %dx
    
    # Small delay (simple loop)
    mov $1000, %ecx
delay_loop:
    dec %ecx
    jnz delay_loop
    
    pop %rdx
    pop %rcx
    ret

# Data section
message:
    .ascii "Hello from user mode!\r\n\0"
    
# Pad to make a valid section
.align 16
