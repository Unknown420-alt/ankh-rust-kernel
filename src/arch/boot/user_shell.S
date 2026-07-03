/* User-mode shell for ANKH Kernel (ring 3)
 * VGA marker before syscall (W) and after syscall (K) to trace execution.
 * Uses only SYSCALL instruction for I/O.
 * All code + data in .text for single-section binary blob.
 */
.intel_syntax noprefix
.section .text, "ax"
.globl _user_start
_user_start:
    /* VGA: 'R3' = code started */
    mov rax, 0xB8000
    mov word ptr [rax], 0x0F52
    mov word ptr [rax+2], 0x0F33
.Lloop:
    /* VGA: 'W' = about to syscall */
    mov word ptr [rax+4], 0x0F57
    /* Print prompt "/ $ " */
    lea rsi, [rip + prompt_str]
    mov rdx, 4
    mov rdi, 1
    mov rax, 1            /* SYS_WRITE */
    syscall
    /* VGA: 'K' = syscall returned */
    mov word ptr [rax+4], 0x0F4B

    /* Read line from stdin */
    lea rsi, [rip + line_buf]
    mov rdx, 128
    mov rdi, 0
    mov rax, 0            /* SYS_READ */
    syscall
    /* VGA: 'D' = read returned */
    mov word ptr [rax+6], 0x0F44
    test rax, rax
    jle .Lloop
    mov rbx, rax

    /* Trim trailing newline */
    lea rsi, [rip + line_buf]
    lea rcx, [rsi + rbx - 1]
    cmp byte ptr [rcx], 10
    jne .Lno_trim
    dec rbx
.Lno_trim:
    test rbx, rbx
    jz .Lloop

    /* Check "help" */
    cmp rbx, 4
    jne .Lnot_help
    cmp dword ptr [rip + line_buf], 0x706C6568
    jne .Lnot_help
    lea rsi, [rip + help_text]
    mov rdx, 46
    mov rdi, 1
    mov rax, 1
    syscall
    jmp .Lloop

.Lnot_help:
    /* Check "exit" */
    cmp rbx, 4
    jne .Lnot_exit
    cmp dword ptr [rip + line_buf], 0x74697865
    jne .Lnot_exit
    mov rdi, 0
    mov rax, 60
    syscall

.Lnot_exit:
    /* Check "fork" */
    cmp rbx, 4
    jne .Lnot_fork
    cmp dword ptr [rip + line_buf], 0x6B726F66
    jne .Lnot_fork
    /* invoke SYS_FORK (57) */
    mov rax, 57
    syscall
    /* rax = 0 for child, pid for parent */
    test rax, rax
    jnz .Lfork_parent
    /* child */
    lea rsi, [rip + child_msg]
    mov rdx, 16
    mov rdi, 1
    mov rax, 1
    syscall
    jmp .Lloop
.Lfork_parent:
    /* parent: print "parent pid: <pid>\n" */
    lea rsi, [rip + parent_msg]
    mov rdx, 16
    mov rdi, 1
    mov rax, 1
    syscall
    jmp .Lloop
.Lnot_fork:
    /* Check "echo " prefix */
    cmp rbx, 5
    jl .Lnot_echo
    cmp dword ptr [rip + line_buf], 0x206F6865
    jne .Lnot_echo
    cmp byte ptr [rip + line_buf + 4], ' '
    jne .Lnot_echo
    lea rsi, [rip + line_buf + 5]
    mov rdx, rbx
    sub rdx, 5
    mov rdi, 1
    mov rax, 1
    syscall
    lea rsi, [rip + newline]
    mov rdx, 1
    mov rdi, 1
    mov rax, 1
    syscall
    jmp .Lloop

.Lnot_echo:
    /* Default: Unknown command */
    lea rsi, [rip + unknown_cmd]
    mov rdx, 18
    mov rdi, 1
    mov rax, 1
    syscall
    jmp .Lloop

/* All data in .text section */
prompt_str:     .asciz "/ $ "
help_text:      .asciz "ring3: help, echo, fork, ps, clear, exit\n"
newline:        .byte 10
unknown_cmd:    .asciz "Unknown command\n"
child_msg:      .asciz "child running\n"
parent_msg:     .asciz "parent pid: OK\n"
line_buf:       .space 128

.globl _user_end
_user_end:
