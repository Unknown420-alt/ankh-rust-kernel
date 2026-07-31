# AP Trampoline — 16-bit real mode → 64-bit long mode
#
# Loaded at physical 0x1000 by the BSP. After STARTUP IPI (SIPI),
# the AP starts executing at 0x1000:0000 in real mode.
#
# The BSP patches the following values before SIPI:
#   trampoline_pml4    (offset 0x1000 + ~14 words into the code)
#   trampoline_percpu  (offset ...)
#   trampoline_stack   (offset ...)
#   trampoline_entry   (offset ...) == smp_ap_main
#
# Total size < 512 bytes (fits in first sector of the 4K page).

.code16
.section .text, "ax"
.globl _ap_trampoline_start
.globl _ap_trampoline_end

_ap_trampoline_start:
    cli
    cld
    xorw %ax, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %ss
    lgdtl trampoline_gdt_desc - _ap_trampoline_start + 0x1000

    # Enable protected mode (CR0.PE = 1)
    movl %cr0, %eax
    orl  $1, %eax
    movl %eax, %cr0

    # Far jump into 32-bit protected mode
    # Use the code segment index 1 (offset 0x08)
    ljmp $0x08, $_ap_trampoline_32 - _ap_trampoline_start + 0x1000

.code32
_ap_trampoline_32:
    movw $0x10, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %ss

    # Enable PAE (CR4.PAE = bit 5)
    movl %cr4, %eax
    orl  $0x20, %eax
    movl %eax, %cr4

    # Load CR3 with PML4 physical address (patched by BSP)
    movl trampoline_pml4 - _ap_trampoline_start + 0x1000, %eax
    movl %eax, %cr3

    # Set IA32_EFER.LME = 1 (long mode enable)
    movl $0xC0000080, %ecx
    rdmsr
    orl  $0x100, %eax       # EFER.LME = bit 8
    wrmsr

    # Enable paging (CR0.PG = bit 31) — this also activates long mode
    movl %cr0, %eax
    orl  $0x80000000, %eax
    movl %eax, %cr0

    # Far jump into 64-bit mode (code segment index 1 = 0x08)
    ljmp $0x08, $_ap_trampoline_64 - _ap_trampoline_start + 0x1000

.code64
_ap_trampoline_64:
    # Reload segment registers
    movw $0x10, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %ss

    # Load per-CPU pointer (patched by BSP)
    movq trampoline_percpu - _ap_trampoline_start + 0x1000, %rax

    # Store pointer in this PerCpu.self_ptr
    movq %rax, (%rax)

    # Set GS base = per-CPU pointer
    movq %rax, %rdx
    shrq $32, %rdx
    movl $0xC0000101, %ecx   # IA32_GS_BASE
    wrmsr

    # Load stack pointer (patched by BSP)
    movq trampoline_stack - _ap_trampoline_start + 0x1000, %rsp
    xorq %rbp, %rbp

    # Set up kernel data segments
    movw $0x10, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %fs
    movw %ax, %gs
    movw %ax, %ss

    # Enable FPU/SSE (CR0.MP=1, CR0.EM=0, CR4.OSFXSR=1, CR4.OSXMMEXCPT=1)
    movq %cr0, %rax
    andq $~0x04, %rax       # Clear EM (bit 2)
    orq  $0x02, %rax         # Set MP (bit 1)
    movq %rax, %cr0
    movq %cr4, %rax
    orq  $0x600, %rax        # OSFXSR (bit 9) + OSXMMEXCPT (bit 10)
    movq %rax, %cr4

    # Initialize MXCSR
    pushq $0x1F80
    ldmxcsr (%rsp)
    addq $8, %rsp

    # Initialize FPU
    fninit

    # Set up GDT again from kernel (in case gdt_kernel was 0)
    # The 64-bit lgdt already loaded it above

    # Jump to Rust entry (patched by BSP)
    movq trampoline_entry - _ap_trampoline_start + 0x1000, %rax
    xorq %rdi, %rdi         # arg0 = 0 (unused)
    call *%rax

    # Fallback: halt if smp_ap_main returns
2:
    hlt
    jmp 2b

# ─── Patched fields (must be at known offsets) ──────────────────────────────
# Each is a 64-bit absolute value
.align 8
.globl trampoline_pml4
trampoline_pml4:
    .quad 0                  # PML4 physical address
.globl trampoline_percpu
trampoline_percpu:
    .quad 0                  # Per-CPU struct pointer
.globl trampoline_stack
trampoline_stack:
    .quad 0                  # Stack pointer (top of allocated stack)
.globl trampoline_entry
trampoline_entry:
    .quad 0                  # Entry point (smp_ap_main)

# ─── Temporary GDT for real→prot→long mode transition ──────────────────────
# The 64-bit CS descriptor (index 1, selector 0x08) has L=1 so the far jump
# after enabling paging enters 64-bit long mode, not compatibility mode.
.align 16
trampoline_gdt:
    .quad 0x0000000000000000 # 0x00: null descriptor
    .quad 0x00A09A000000FFFF # 0x08: 64-bit code seg (base=0, limit=0, DPL=0, RX, L=1, G=1)
    .quad 0x00CF92000000FFFF # 0x10: 64-bit data seg (base=0, limit=4G, DPL=0, RW)
trampoline_gdt_end:

.align 4
trampoline_gdt_desc:
    .word trampoline_gdt_end - trampoline_gdt - 1
    .long trampoline_gdt - _ap_trampoline_start + 0x1000

_ap_trampoline_end:
