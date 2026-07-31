/*
 * syscall_test.S — Ring-3 syscall interface test
 *
 * Tests: sys_write, sys_read, sys_exit via the actual `syscall` instruction.
 * This runs in user mode (ring 3) and exercises the full kernel path:
 *   user code → syscall instruction → LSTAR handler → syscall_entry →
 *   syscall_handler → kernel I/O → sysretq → user code
 *
 * Syscall ABI (Linux-compatible):
 *   RAX = syscall number
 *   RDI = arg1, RSI = arg2, RDX = arg3
 *   syscall instruction: saves RIP→RCX, RFLAGS→R11
 *   sysretq: restores RIP←RCX, RFLAGS←R11
 */

.code64

/* Syscall numbers */
#define SYS_WRITE   1
#define SYS_READ    0
#define SYS_EXIT    60
#define SYS_GETPID  39

/* VGA buffer for visual output */
#define VGA_BUF     0xB8000

.globl _test_start
_test_start:
    /* ── Test 1: sys_write to stdout (fd=1) ──────────────────────────
     * Write "SYSCALL_TEST: sys_write OK\n" to the serial/VGA via SYS_WRITE.
     * The syscall_handler for SYS_WRITE with fd=1 writes to both VGA and serial.
     */
    lea     rdi, [rel msg_write]
    mov     rsi, msg_write_len
    mov     rax, SYS_WRITE
    mov     rdx, 1              /* fd = 1 (stdout) */
    syscall

    /* ── Test 2: sys_getpid ─────────────────────────────────────────
     * Verify syscall dispatch works for a simple query syscall.
     */
    mov     rax, SYS_GETPID
    syscall
    /* RAX now contains the PID (should be > 0) */
    /* Write "PID=" prefix */
    lea     rdi, [rel msg_pid]
    mov     rsi, msg_pid_len
    mov     rax, SYS_WRITE
    mov     rdx, 1
    syscall

    /* Write the PID value as decimal */
    /* PID is in the return value from sys_getpid, but we clobbered RAX.
     * Let's re-do the getpid and print immediately. */
    mov     rax, SYS_GETPID
    syscall
    /* RAX = PID. Convert to ASCII and write. */
    mov     rcx, rax
    lea     rdi, [rel pid_buf + 10]  /* end of buffer */
    mov     byte [rdi], 0
    test    rcx, rcx
    jnz     .conv_loop
    dec     rdi
    mov     byte [rdi], '0'
    jmp     .print_pid

.conv_loop:
    test    rcx, rcx
    jz      .print_pid
    xor     rdx, rdx
    mov     rax, rcx
    mov     r8, 10
    div     r8
    add     dl, '0'
    dec     rdi
    mov     byte [rdi], dl
    mov     rcx, rax
    jmp     .conv_loop

.print_pid:
    /* rdi = pointer to PID string, compute length */
    lea     rsi, [rel pid_buf + 10]
    sub     rsi, rdi
    mov     rax, SYS_WRITE
    mov     rdx, 1
    syscall

    /* Write newline */
    lea     rdi, [rel msg_newline]
    mov     rsi, 1
    mov     rax, SYS_WRITE
    mov     rdx, 1
    syscall

    /* ── Test 3: sys_read from stdin (fd=0) ──────────────────────────
     * Read up to 32 bytes from serial (stdin). This will read whatever
     * is available in the serial buffer (may be empty → returns -1).
     */
    lea     rdi, [rel msg_read]
    mov     rsi, msg_read_len
    mov     rax, SYS_WRITE
    mov     rdx, 1
    syscall

    lea     rdi, [rel read_buf]     /* buffer */
    mov     rsi, 32                 /* count */
    mov     rax, SYS_READ
    mov     rdx, 0                  /* fd = 0 (stdin) */
    syscall
    /* RAX = bytes read (or -1 if none available) */
    mov     [rel read_result], rax

    /* Write what we read */
    cmp     rax, 0
    jle     .read_done
    /* rax = bytes read, write them */
    lea     rdi, [rel read_buf]
    mov     rsi, rax
    mov     rax, SYS_WRITE
    mov     rdx, 1
    syscall
    lea     rdi, [rel msg_newline]
    mov     rsi, 1
    mov     rax, SYS_WRITE
    mov     rdx, 1
    syscall

.read_done:
    /* ── Test 4: sys_write with invalid pointer (should fail safely) ─
     * Pass a kernel-space address as the buffer. The new validation
     * should reject it and return EINVAL (-22).
     */
    mov     rdi, 0x100000          /* kernel address — should be rejected */
    mov     rsi, 10
    mov     rax, SYS_WRITE
    mov     rdx, 1
    syscall
    /* RAX should be -22 (EINVAL) — the pointer validation rejected it */
    mov     [rel write_bad_result], rax

    /* Write the result of the bad-pointer test */
    lea     rdi, [rel msg_badptr]
    mov     rsi, msg_badptr_len
    mov     rax, SYS_WRITE
    mov     rdx, 1
    syscall

    /* Print return value of bad-pointer write */
    mov     rax, [rel write_bad_result]
    /* Check if it's -22 (0xFFFFFFFFFFFFFFEA) */
    cmp     rax, -22
    jne     .badptr_fail
    /* Success: validation caught it */
    lea     rdi, [rel msg_pass]
    mov     rsi, msg_pass_len
    jmp     .badptr_print
.badptr_fail:
    lea     rdi, [rel msg_fail]
    mov     rsi, msg_fail_len
.badptr_print:
    mov     rax, SYS_WRITE
    mov     rdx, 1
    syscall

    lea     rdi, [rel msg_newline]
    mov     rsi, 1
    mov     rax, SYS_WRITE
    mov     rdx, 1
    syscall

    /* ── All tests done ─────────────────────────────────────────────── */
    lea     rdi, [rel msg_done]
    mov     rsi, msg_done_len
    mov     rax, SYS_WRITE
    mov     rdx, 1
    syscall

    /* Exit cleanly via sys_exit */
    mov     rax, SYS_EXIT
    xor     rdi, rdi            /* exit code 0 */
    syscall
    /* Should never reach here */
    jmp     $

/* ── Data ──────────────────────────────────────────────────────────── */
msg_write:      .asciz "SYSCALL_TEST: sys_write OK\n"
msg_write_len = . - msg_write - 1

msg_pid:        .asciz "SYSCALL_TEST: sys_getpid PID="
msg_pid_len = . - msg_pid - 1

msg_read:       .asciz "SYSCALL_TEST: sys_read from stdin...\n"
msg_read_len = . - msg_read - 1

msg_badptr:     .asciz "SYSCALL_TEST: sys_write(bad_ptr) result: "
msg_badptr_len = . - msg_badptr - 1

msg_pass:       .asciz "PASS (EINVAL returned)"
msg_pass_len = . - msg_pass - 1

msg_fail:       .asciz "FAIL (no validation)"
msg_fail_len = . - msg_fail - 1

msg_done:       .asciz "SYSCALL_TEST: ALL TESTS COMPLETE\n"
msg_done_len = . - msg_done - 1

msg_newline:    .asciz "\n"

pid_buf:        .space 12
read_buf:       .space 32
read_result:    .quad 0
write_bad_result: .quad 0
