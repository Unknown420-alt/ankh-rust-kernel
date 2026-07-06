.intel_syntax noprefix
.section .text, "ax"
.globl _user_start
_user_start:
    mov rax, 1
    mov rdi, 1
    lea rsi, [rip + msg]
    mov rdx, 6
    syscall
.Lhang:
    jmp .Lhang
msg: .asciz "HELLO\n"
_user_end: