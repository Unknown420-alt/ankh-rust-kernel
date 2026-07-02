# ISR Stubs for ANKH Kernel — x86_64 AT&T syntax
# Each stub: set vector in %rsi, push dummy error code if needed, save regs,
# call isr_dispatch(frame_ptr, vector), restore, iretq.

.section .text

# ── Common register save/restore path ──────────────────────────────────────
# Expects: %rdi = frame pointer (set by caller), %rsi = vector (set by caller)
# Stack on entry to isr_save: [dummy/errcode, RIP, CS, RFLAGS, ...]

isr_save:
    pushq %rax
    pushq %rbx
    pushq %rcx
    pushq %rdx
    pushq %rsi
    pushq %rdi
    pushq %rbp
    pushq %r8
    pushq %r9
    pushq %r10
    pushq %r11
    pushq %r12
    pushq %r13
    pushq %r14
    pushq %r15

    movq %rsp, %rdi       # arg0 = frame pointer
    call isr_dispatch

    popq %r15
    popq %r14
    popq %r13
    popq %r12
    popq %r11
    popq %r10
    popq %r9
    popq %r8
    popq %rbp
    popq %rdi
    popq %rsi
    popq %rdx
    popq %rcx
    popq %rbx
    popq %rax
    addq $8, %rsp        # pop error code (dummy or real)
    iretq

# ── Exceptions WITHOUT CPU error code: push dummy 0, set vector, jump to save ──

.globl isr_divide_error_stub
isr_divide_error_stub:
    pushq $0
    movq $0, %rsi
    jmp isr_save

.globl isr_debug_stub
isr_debug_stub:
    pushq $0
    movq $1, %rsi
    jmp isr_save

.globl isr_nmi_stub
isr_nmi_stub:
    pushq $0
    movq $2, %rsi
    jmp isr_save

.globl isr_breakpoint_stub
isr_breakpoint_stub:
    pushq $0
    movq $3, %rsi
    jmp isr_save

.globl isr_overflow_stub
isr_overflow_stub:
    pushq $0
    movq $4, %rsi
    jmp isr_save

.globl isr_bound_stub
isr_bound_stub:
    pushq $0
    movq $5, %rsi
    jmp isr_save

.globl isr_invalid_op_stub
isr_invalid_op_stub:
    pushq $0
    movq $6, %rsi
    jmp isr_save

.globl isr_device_na_stub
isr_device_na_stub:
    pushq $0
    movq $7, %rsi
    jmp isr_save

.globl isr_float_point_stub
isr_float_point_stub:
    pushq $0
    movq $16, %rsi
    jmp isr_save

.globl isr_machine_check_stub
isr_machine_check_stub:
    pushq $0
    movq $18, %rsi
    jmp isr_save

.globl isr_simd_stub
isr_simd_stub:
    pushq $0
    movq $19, %rsi
    jmp isr_save

# ── Exceptions WITH CPU error code: just set vector, jump to save ──────────

.globl isr_double_fault_stub
isr_double_fault_stub:
    movq $8, %rsi
    jmp isr_save

.globl isr_invalid_tss_stub
isr_invalid_tss_stub:
    movq $10, %rsi
    jmp isr_save

.globl isr_seg_np_stub
isr_seg_np_stub:
    movq $11, %rsi
    jmp isr_save

.globl isr_stack_fault_stub
isr_stack_fault_stub:
    movq $12, %rsi
    jmp isr_save

.globl isr_gp_fault_stub
isr_gp_fault_stub:
    movq $13, %rsi
    jmp isr_save

.globl isr_page_fault_stub
isr_page_fault_stub:
    movq $14, %rsi
    jmp isr_save

.globl isr_alignment_check_stub
isr_alignment_check_stub:
    movq $17, %rsi
    jmp isr_save

# ── Hardware IRQs: push dummy 0, set vector 0x20+N, jump to save ──────────

.globl isr_irq0_stub
isr_irq0_stub:
    pushq $0
    movq $0x20, %rsi
    jmp isr_save

.globl isr_irq1_stub
isr_irq1_stub:
    pushq $0
    movq $0x21, %rsi
    jmp isr_save

.globl isr_irq2_stub
isr_irq2_stub:
    pushq $0
    movq $0x22, %rsi
    jmp isr_save

.globl isr_irq3_stub
isr_irq3_stub:
    pushq $0
    movq $0x23, %rsi
    jmp isr_save

.globl isr_irq4_stub
isr_irq4_stub:
    pushq $0
    movq $0x24, %rsi
    jmp isr_save

.globl isr_irq5_stub
isr_irq5_stub:
    pushq $0
    movq $0x25, %rsi
    jmp isr_save

.globl isr_irq6_stub
isr_irq6_stub:
    pushq $0
    movq $0x26, %rsi
    jmp isr_save

.globl isr_irq7_stub
isr_irq7_stub:
    pushq $0
    movq $0x27, %rsi
    jmp isr_save

.globl isr_irq8_stub
isr_irq8_stub:
    pushq $0
    movq $0x28, %rsi
    jmp isr_save

.globl isr_irq9_stub
isr_irq9_stub:
    pushq $0
    movq $0x29, %rsi
    jmp isr_save

.globl isr_irq10_stub
isr_irq10_stub:
    pushq $0
    movq $0x2A, %rsi
    jmp isr_save

.globl isr_irq11_stub
isr_irq11_stub:
    pushq $0
    movq $0x2B, %rsi
    jmp isr_save

.globl isr_irq12_stub
isr_irq12_stub:
    pushq $0
    movq $0x2C, %rsi
    jmp isr_save

.globl isr_irq13_stub
isr_irq13_stub:
    pushq $0
    movq $0x2D, %rsi
    jmp isr_save

.globl isr_irq14_stub
isr_irq14_stub:
    pushq $0
    movq $0x2E, %rsi
    jmp isr_save

.globl isr_irq15_stub
isr_irq15_stub:
    pushq $0
    movq $0x2F, %rsi
    jmp isr_save
