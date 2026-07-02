/* User-mode shell for ANKH Kernel (ring 3)
 * Uses only SYSCALL instruction for I/O.
 * All code + data in .text for single-section binary blob.
 */
.intel_syntax noprefix
.section .text, "ax"
.globl _user_start
_user_start:
    /* VGA marker: 'R3' = code started */
    mov rax, 0xB8000
    mov word ptr [rax], 0x0F52      /* 'R' */
    mov word ptr [rax+2], 0x0F33    /* '3' */
.Lloop:
    /* VGA: write 'W' before syscall = about to write */
    mov word ptr [rax+4], 0x0F57    /* 'W' */
    /* Print prompt "/ $ " */
    lea rsi, [rip + prompt_str]
    mov rdx, 4
    mov rdi, 1
    mov rax, 1            /* SYS_WRITE */
    syscall
    /* VGA: write 'K' after syscall = syscall completed */
    mov word ptr [rax+4], 0x0F4B    /* 'K' */

    /* Read line from stdin */
    lea rsi, [rip + line_buf]
    mov rdx, 128
    mov rdi, 0
    mov rax, 0            /* SYS_READ */
    syscall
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
    mov rdx, 47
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
    /* Check "clear" */
    cmp rbx, 5
    jne .Lnot_clear
    cmp dword ptr [rip + line_buf], 0x7261656C
    jne .Lnot_clear
    cmp byte ptr [rip + line_buf + 4], 'r'
    jne .Lnot_clear
    lea rsi, [rip + clear_esc]
    mov rdx, 7
    mov rdi, 1
    mov rax, 1
    syscall
    jmp .Lloop

.Lnot_clear:
    /* Check "echo " prefix */
    cmp rbx, 5
    jl .Lnot_echo
    cmp dword ptr [rip + line_buf], 0x206F6865  /* "echo" */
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
    /* Check "ps" */
    cmp rbx, 2
    jne .Lnot_ps
    cmp word ptr [rip + line_buf], 0x7073
    jne .Lnot_ps
    lea rsi, [rip + ps_text]
    mov rdx, 37
    mov rdi, 1
    mov rax, 1
    syscall
    jmp .Lloop

.Lnot_ps:
    /* Default: Unknown command */
    lea rsi, [rip + unknown_cmd]
    mov rdx, 18
    mov rdi, 1
    mov rax, 1
    syscall
    jmp .Lloop

/* All data in .text section for single blob */
prompt_str:     .asciz "/ $ "
help_text:      .asciz "ring3: help, echo, ps, clear, exit\n"
clear_esc:      .byte 27, '[', '2', 'J', 27, '[', 'H'
newline:        .byte 10
ps_text:        .asciz "PID  STATE     NAME\n  1  RUNNING  ring3\n"
unknown_cmd:    .asciz "Unknown command\n"
line_buf:       .space 128

.globl _user_end
_user_end:
