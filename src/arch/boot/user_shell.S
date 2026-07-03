.intel_syntax noprefix
.code64
.section .text, "ax"
.globl _user_start
_user_start:
.Lloop:
    /* Print prompt */
    lea rsi, [rip + prompt]
    mov rdx, 4
    mov rdi, 1
    mov rax, 1
    syscall
    /* Read input */
    lea rsi, [rip + line_buf]
    mov rdx, 128
    mov rdi, 0
    mov rax, 0
    syscall
    test rax, rax
    jle .Lloop
    mov rbx, rax
    /* Trim \r and \n */
    lea rsi, [rip + line_buf]
    lea rcx, [rsi + rbx - 1]
    cmp byte ptr [rcx], 10
    jne .Lcr
    dec rbx
    test rbx, rbx
    jz .Lloop
    dec rcx
.Lcr:
    cmp byte ptr [rcx], 13
    jne .Ltrimmed
    dec rbx
.Ltrimmed:
    test rbx, rbx
    jz .Lloop

    /* help check */
    cmp rbx, 4
    jne .Lno_help
    cmp dword ptr [rip + line_buf], 0x706C6568
    jne .Lno_help
    lea rsi, [rip + help_txt]
    mov rdx, 46
    mov rdi, 1
    mov rax, 1
    syscall
    jmp .Lloop

.Lno_help:
    /* fork check */
    cmp rbx, 4
    jne .Lno_fork
    cmp dword ptr [rip + line_buf], 0x6B726F66
    jne .Lno_fork
    mov rax, 57
    syscall
    test rax, rax
    jnz .Lparent
    lea rsi, [rip + child_txt]
    mov rdx, 14
    mov rdi, 1
    mov rax, 1
    syscall
    jmp .Lloop
.Lparent:
    lea rsi, [rip + parent_txt]
    mov rdx, 14
    mov rdi, 1
    mov rax, 1
    syscall
    jmp .Lloop

.Lno_fork:
    lea rsi, [rip + unk_txt]
    mov rdx, 18
    mov rdi, 1
    mov rax, 1
    syscall
    jmp .Lloop

prompt:     .asciz "/ $ "
help_txt:   .asciz "ring3: help, echo, fork, ps, clear, exit\n"
child_txt:  .asciz "child running\n"
parent_txt: .asciz "parent forked\n"
unk_txt:    .asciz "Unknown command\n"
line_buf:   .space 128
.globl _user_end
_user_end:
