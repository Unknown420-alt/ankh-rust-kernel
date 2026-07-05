/* Fork test blob: runs in ring 3, forks, parent prints 'P', child prints 'C'
 * on VGA. Proves fork + context_switch + sysretq all work.
 *
 * Assembly:
 *   mov rax, 0xB8000          ; VGA base
 *   mov word [rax], 0x0F46    ; write 'F' (forking)
 *   mov rax, 57               ; SYS_FORK
 *   syscall
 *   test rax, rax
 *   jnz .parent
 *   ; child: write 'C' and loop
 *   mov rax, 0xB8000
 *   mov word [rax+2], 0x0F43  ; 'C'
 * .child_spin:
 *   nop
 *   jmp .child_spin
 * .parent:                    ; write 'P' and loop
 *   mov rax, 0xB8000
 *   mov word [rax+4], 0x0F50  ; 'P'
 * .parent_spin:
 *   nop
 *   jmp .parent_spin
 */
.intel_syntax noprefix
.code64
.globl _fork_test_start
_fork_test_start:
    mov rax, 0xB8000
    mov word ptr [rax], 0x0F46       /* 'F' = forking */
    mov rax, 57                       /* SYS_FORK */
    syscall
    test rax, rax
    jnz .parent
    /* child */
    mov rax, 0xB8000
    mov word ptr [rax+2], 0x0F43     /* 'C' */
.child_spin:
    nop
    jmp .child_spin
.parent:
    mov rax, 0xB8000
    mov word ptr [rax+4], 0x0F50     /* 'P' */
.parent_spin:
    nop
    jmp .parent_spin
.globl _fork_test_end
_fork_test_end:
