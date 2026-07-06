.section .text
.globl _start
_start:
    # Initialize COM1 serial port at 115200 baud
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

    # Write "HELLO\n" to serial
    lea msg(%rip), %rsi
    movq $6, %rcx
1:
    movw $0x3FD, %dx
2:
    inb %dx, %al
    testb $0x20, %al
    jz 2b
    movb (%rsi), %al
    movw $0x3F8, %dx
    outb %al, %dx
    incq %rsi
    decq %rcx
    jnz 1b

    # Halt
3:
    hlt
    jmp 3b

msg:
    .asciz "HELLO\n"
