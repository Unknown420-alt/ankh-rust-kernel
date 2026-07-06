# hello_user.asm — Simple user-mode program for ANKH kernel
# Prints a message using SYS_WRITE syscall, then exits via SYS_EXIT
# Assembled as ELF64, runs in ring 3

.code64
.section .text
.globl _start

_start:
    # SYS_WRITE(1, message, 27) — write to stdout
    movq $1, %rax          # syscall: SYS_WRITE
    movq $1, %rdi          # fd: stdout
    lea message(%rip), %rsi # buf: message pointer
    movq $27, %rdx         # count: message length
    syscall

    # SYS_EXIT(0)
    movq $60, %rax         # syscall: SYS_EXIT
    xorq %rdi, %rdi        # status: 0
    syscall

    # Should never reach here
    hlt

.section .rodata
message:
    .ascii "Hello from userspace!\r\n"
    .byte 0                 # null terminator (not counted in length above)
