.section .text
.globl _start
_start:
    # Write "TEST" to serial port 0x3F8
    movw $0x3F8, %dx
    movb $'T', %al
    outb %al, %dx
    movb $'E', %al
    outb %al, %dx
    movb $'S', %al
    outb %al, %dx
    movb $'T', %al
    outb %al, %dx
    movb $'\n', %al
    outb %al, %dx

    # Halt
    hlt
    jmp .-1

# Multiboot2 header
.section .multiboot2
.align 8
multiboot2_header:
    .long 0xe85250d6    # magic
    .long 0             # arch (i386)
    .long multiboot2_end - multiboot2_header  # header length
    .long 0x17ADAf0e    # checksum
    # End tag
    .word 0
    .word 0
    .long 8
multiboot2_end:
