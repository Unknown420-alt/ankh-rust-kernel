# ISR Stubs for ANKH Kernel — x86_64 AT&T syntax
# Each stub: push vector number onto stack, handle error code, save regs,
# load vector from stack into %rsi, call isr_dispatch(frame_ptr, vector),
# restore, iretq.
#
# Stack layout (after isr_save pushes registers):
#
#   RSP → r15          (offset 0)
#          r14         (offset 8)
#          r13         (offset 16)
#          r12         (offset 24)
#          r11         (offset 32)
#          r10         (offset 40)
#          r9          (offset 48)
#          r8          (offset 56)
#          rbp         (offset 64)
#          rdi         (offset 72)
#          rsi         (offset 80) ← INTERRUPTED %rsi (NOT the vector!)
#          rdx         (offset 88)
#          rcx         (offset 96)
#          rbx         (offset 104)
#          rax         (offset 112)
#          vector      (offset 120) ← pushed by stub
#          error_code  (offset 128) ← pushed by CPU or stub
#          RIP         (offset 136)
#          CS
#          RFLAGS
#          RSP
#          SS

.section .text

# ── Common register save/restore path ──────────────────────────────────────
# Stack on entry: [vector, error_code, RIP, CS, RFLAGS, RSP, SS]

isr_save:
    pushq %rax
    pushq %rbx
    pushq %rcx
    pushq %rdx
    pushq %rsi          # ← SAVES THE INTERRUPTED %rsi (vector is on stack, not in %rsi)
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

    movq %rsp, %rdi       # arg0 = frame pointer (points to r15 at offset 0)
    movq 120(%rdi), %rsi  # arg1 = vector loaded from stack (offset 120)
    # Stack is already 16-byte aligned here:
    #   CPU-pushed frame (24 or 40 bytes) + stub (16 bytes) + 15 regs (120 bytes)
    #   = 160 or 176 bytes = 16 * 10 or 16 * 11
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
    popq %rsi             # ← RESTORES THE INTERRUPTED %rsi
    popq %rdx
    popq %rcx
    popq %rbx
    popq %rax
    addq $16, %rsp        # pop vector + error code (16 bytes total)
    iretq

# ── Exceptions WITHOUT CPU error code: push dummy errcode, push vector ─────

.globl isr_divide_error_stub
isr_divide_error_stub:
    pushq $0          # dummy error code
    pushq $0          # vector 0
    jmp isr_save

.globl isr_debug_stub
isr_debug_stub:
    pushq $0          # dummy error code
    pushq $1          # vector 1
    jmp isr_save

.globl isr_nmi_stub
isr_nmi_stub:
    pushq $0          # dummy error code
    pushq $2          # vector 2
    jmp isr_save

.globl isr_breakpoint_stub
isr_breakpoint_stub:
    pushq $0          # dummy error code
    pushq $3          # vector 3
    jmp isr_save

.globl isr_overflow_stub
isr_overflow_stub:
    pushq $0          # dummy error code
    pushq $4          # vector 4
    jmp isr_save

.globl isr_bound_stub
isr_bound_stub:
    pushq $0          # dummy error code
    pushq $5          # vector 5
    jmp isr_save

.globl isr_invalid_op_stub
isr_invalid_op_stub:
    pushq $0          # dummy error code
    pushq $6          # vector 6
    jmp isr_save

.globl isr_device_na_stub
isr_device_na_stub:
    pushq $0          # dummy error code
    pushq $7          # vector 7
    jmp isr_save

.globl isr_float_point_stub
isr_float_point_stub:
    pushq $0          # dummy error code
    pushq $16         # vector 16
    jmp isr_save

.globl isr_machine_check_stub
isr_machine_check_stub:
    pushq $0          # dummy error code
    pushq $18         # vector 18
    jmp isr_save

.globl isr_simd_stub
isr_simd_stub:
    pushq $0          # dummy error code
    pushq $19         # vector 19
    jmp isr_save

# ── Newly added exception stubs ─────────────────────────────────────────────

.globl isr_coproc_stub
isr_coproc_stub:
    pushq $0          # dummy error code (vector 9 does NOT push error code)
    pushq $9          # vector 9 (Coprocessor Segment Overrun)
    jmp isr_save

.globl isr_reserved_15_stub
isr_reserved_15_stub:
    pushq $0          # dummy error code
    pushq $15         # vector 15 (Reserved)
    jmp isr_save

.globl isr_reserved_20_stub
isr_reserved_20_stub:
    pushq $0          # dummy error code
    pushq $20         # vector 20 (Reserved)
    jmp isr_save

.globl isr_reserved_21_stub
isr_reserved_21_stub:
    pushq $0
    pushq $21
    jmp isr_save

.globl isr_reserved_22_stub
isr_reserved_22_stub:
    pushq $0
    pushq $22
    jmp isr_save

.globl isr_reserved_23_stub
isr_reserved_23_stub:
    pushq $0
    pushq $23
    jmp isr_save

.globl isr_reserved_24_stub
isr_reserved_24_stub:
    pushq $0
    pushq $24
    jmp isr_save

.globl isr_reserved_25_stub
isr_reserved_25_stub:
    pushq $0
    pushq $25
    jmp isr_save

.globl isr_reserved_26_stub
isr_reserved_26_stub:
    pushq $0
    pushq $26
    jmp isr_save

.globl isr_reserved_27_stub
isr_reserved_27_stub:
    pushq $0
    pushq $27
    jmp isr_save

.globl isr_reserved_28_stub
isr_reserved_28_stub:
    pushq $0
    pushq $28
    jmp isr_save

.globl isr_reserved_29_stub
isr_reserved_29_stub:
    pushq $0
    pushq $29
    jmp isr_save

.globl isr_reserved_30_stub
isr_reserved_30_stub:
    pushq $0
    pushq $30
    jmp isr_save

.globl isr_reserved_31_stub
isr_reserved_31_stub:
    pushq $0
    pushq $31
    jmp isr_save

# ── Exceptions WITH CPU error code: push vector (CPU errcode already below) ─

.globl isr_double_fault_stub
isr_double_fault_stub:
    pushq $8          # vector 8 (CPU pushed error code below)
    jmp isr_save

.globl isr_invalid_tss_stub
isr_invalid_tss_stub:
    pushq $10         # vector 10
    jmp isr_save

.globl isr_seg_np_stub
isr_seg_np_stub:
    pushq $11         # vector 11
    jmp isr_save

.globl isr_stack_fault_stub
isr_stack_fault_stub:
    pushq $12         # vector 12
    jmp isr_save

.globl isr_gp_fault_stub
isr_gp_fault_stub:
    pushq $13         # vector 13
    jmp isr_save

.globl isr_page_fault_stub
isr_page_fault_stub:
    pushq $14         # vector 14
    jmp isr_save

.globl isr_alignment_check_stub
isr_alignment_check_stub:
    pushq $17         # vector 17
    jmp isr_save

# ── Hardware IRQs: push dummy errcode, push vector 0x20+N ────────────────

.globl isr_irq0_stub
isr_irq0_stub:
    pushq $0          # dummy error code
    pushq $0x20       # vector 0x20 (IRQ0 timer)
    jmp isr_save

.globl isr_irq1_stub
isr_irq1_stub:
    pushq $0          # dummy error code
    pushq $0x21       # vector 0x21 (IRQ1 keyboard)
    jmp isr_save

.globl isr_irq2_stub
isr_irq2_stub:
    pushq $0
    pushq $0x22
    jmp isr_save

.globl isr_irq3_stub
isr_irq3_stub:
    pushq $0
    pushq $0x23
    jmp isr_save

.globl isr_irq4_stub
isr_irq4_stub:
    pushq $0
    pushq $0x24       # vector 0x24 (IRQ4 COM1)
    jmp isr_save

.globl isr_irq5_stub
isr_irq5_stub:
    pushq $0
    pushq $0x25
    jmp isr_save

.globl isr_irq6_stub
isr_irq6_stub:
    pushq $0
    pushq $0x26
    jmp isr_save

.globl isr_irq7_stub
isr_irq7_stub:
    pushq $0
    pushq $0x27
    jmp isr_save

.globl isr_irq8_stub
isr_irq8_stub:
    pushq $0
    pushq $0x28
    jmp isr_save

.globl isr_irq9_stub
isr_irq9_stub:
    pushq $0
    pushq $0x29
    jmp isr_save

.globl isr_irq10_stub
isr_irq10_stub:
    pushq $0
    pushq $0x2A
    jmp isr_save

.globl isr_irq11_stub
isr_irq11_stub:
    pushq $0
    pushq $0x2B
    jmp isr_save

.globl isr_irq12_stub
isr_irq12_stub:
    pushq $0
    pushq $0x2C
    jmp isr_save

.globl isr_irq13_stub
isr_irq13_stub:
    pushq $0
    pushq $0x2D
    jmp isr_save

.globl isr_irq14_stub
isr_irq14_stub:
    pushq $0
    pushq $0x2E
    jmp isr_save

.globl isr_irq15_stub
isr_irq15_stub:
    pushq $0
    pushq $0x2F
    jmp isr_save

# ── Software IPI stubs ────────────────────────────────────────────────────

.globl isr_tlb_shootdown_stub
isr_tlb_shootdown_stub:
    pushq $0          # dummy error code
    pushq $0xE0       # vector 0xE0 (TLB shootdown IPI)
    jmp isr_save

.globl isr_ap_wake_stub
isr_ap_wake_stub:
    pushq $0          # dummy error code
    pushq $0xE1       # vector 0xE1 (AP wake IPI)
    jmp isr_save
