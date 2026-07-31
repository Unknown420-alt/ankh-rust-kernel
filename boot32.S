/*
 * boot32.S — 32-bit multiboot entry + trampoline
 * Compiled as native 64-bit object (no -m32, no objcopy).
 * Uses .code32 to emit 32-bit instructions. The .text section
 * is linked into the ELF64 binary.
 * entry64.S contains the 64-bit _start64 code.
 */

.code32

#define MB_MAGIC    0x1BADB002
#define MB_FLAGS    0x00010003
#define MB_CHECKSUM (-(MB_MAGIC + MB_FLAGS))

#if ((MB_MAGIC + MB_FLAGS + MB_CHECKSUM) & 0xFFFFFFFF) != 0
  #error "Multiboot header checksum wrong"
#endif

.section .multiboot, "a", @progbits
.align 4
.globl multiboot_header
multiboot_header:
    .long MB_MAGIC
    .long MB_FLAGS
    .long MB_CHECKSUM
    .long multiboot_header
    .long 0x00100000
    .long 0
    .long 0
    .long _start32

.section .text, "ax", @progbits
.code32
.globl _start32
.type _start32, @function
_start32:
    /* Debug: 'A' = entered _start32 */
    movw    $0x3F8, %dx
    movb    $0x41, %al
    outb    %al, %dx

    movl    %eax, (multiboot_magic)
    movl    %ebx, (multiboot_info_ptr)
    movl    $stack_top, %esp
    movl    $0, %ebp

    /* Debug: 'B' = stack set up */
    movw    $0x3F8, %dx
    movb    $0x42, %al
    outb    %al, %dx

    leal    __bss_start, %edi
    leal    __bss_end, %ecx
    subl    %edi, %ecx
    shrl    $2, %ecx
    xorl    %eax, %eax
    cld
    rep stosl

    /* Debug: 'C' = BSS cleared */
    movw    $0x3F8, %dx
    movb    $0x43, %al
    outb    %al, %dx

    leal    pdpt_table, %eax
    orl     $0x03, %eax
    movl    %eax, (pml4_table)
    leal    pd_table, %eax
    orl     $0x03, %eax
    movl    %eax, (pdpt_table)
    movl    $0x00000083, %eax
    movl    %eax, (pd_table)
    movl    $0x00200083, %eax
    movl    %eax, (pd_table + 8)
    movl    $0x00400083, %eax
    movl    %eax, (pd_table + 16)
    movl    $0x00600083, %eax
    movl    %eax, (pd_table + 24)
    movl    $0x00800083, %eax
    movl    %eax, (pd_table + 32)
    movl    $0x00A00083, %eax
    movl    %eax, (pd_table + 40)
    movl    $0x00C00083, %eax
    movl    %eax, (pd_table + 48)
    movl    $0x00E00083, %eax
    movl    %eax, (pd_table + 56)
    movl    $0x01000083, %eax
    movl    %eax, (pd_table + 64)
    movl    $0x01200083, %eax
    movl    %eax, (pd_table + 72)
    movl    $0x01400083, %eax
    movl    %eax, (pd_table + 80)
    movl    $0x01600083, %eax
    movl    %eax, (pd_table + 88)
    movl    $0x01800083, %eax
    movl    %eax, (pd_table + 96)
    movl    $0x01A00083, %eax
    movl    %eax, (pd_table + 104)
    movl    $0x01C00083, %eax
    movl    %eax, (pd_table + 112)
    movl    $0x01E00083, %eax
    movl    %eax, (pd_table + 120)

    /*
     * Map ACPI table region (~2GB / 0x7FE00000) and MMIO.
     *
     * PDPT[0] covers 0-1GB.  We need PDPT[1] to access addresses
     * between 1GB and 2GB where QEMU places ACPI tables.
     * Reuse the same pd_table — only entry 511 will be populated;
     * the rest stay Not-Present (zeroed by BSS clear).
     */
    leal    pd_table, %eax
    orl     $0x03, %eax
    movl    %eax, (pdpt_table + 8)   /* PDPT[1] → pd_table */

    /* PD[511] = 2MB page at 0x7FE00000 (covers QEMU ACPI tables) */
    movl    $0x7FE00083, %eax
    movl    %eax, (pd_table + 0xFF8)   /* 511 * 8 = 0xFF8 */

    leal    pml4_table, %eax
    movl    %eax, %cr3

    /* Debug: 'D' = page tables loaded */
    movw    $0x3F8, %dx
    movb    $0x44, %al
    outb    %al, %dx

    movl    %cr4, %eax
    orl     $0x20, %eax
    movl    %eax, %cr4

    movl    $0xC0000080, %ecx
    rdmsr
    orl     $0x100, %eax
    wrmsr

    /* Debug: 'E' = LME set */
    movw    $0x3F8, %dx
    movb    $0x45, %al
    outb    %al, %dx

    movl    %cr0, %eax
    orl     $0x80000000, %eax
    movl    %eax, %cr0

    /* Debug: 'F' = paging enabled */
    movw    $0x3F8, %dx
    movb    $0x46, %al
    outb    %al, %dx

    lgdt    gdtptr32
    movl    $0x10, %eax
    movl    %eax, %ds
    movl    %eax, %es
    movl    %eax, %fs
    movl    %eax, %gs
    movl    %eax, %ss

    /* Debug: 'G' = segments loaded, about to far jump */
    movw    $0x3F8, %dx
    movb    $0x47, %al
    outb    %al, %dx

    ljmp    $0x08, $_start64

/* 32-bit GDT — in .data to avoid overlap with instruction stream */
.section .data, "aw", @progbits
.align 4
gdtptr32:
    .word gdt32_end - gdt32 - 1
    .long gdt32
    .long 0
gdt32:
    .quad 0
    .quad 0x00AF9A000000FFFF
    .quad 0x00CF92000000FFFF
gdt32_end:

/* BSS */
.section .bss, "aw", @nobits
.align 16
.globl stack
stack:
    .skip 262144
.globl stack_top
stack_top:
.globl __stack_end
__stack_end = stack_top

.globl multiboot_magic
multiboot_magic:
    .long 0
.globl multiboot_info_ptr
multiboot_info_ptr:
    .quad 0

.section .bss, "aw", @nobits
.align 4096
.globl pml4_table
pml4_table:
    .skip 4096
.globl pdpt_table
pdpt_table:
    .skip 4096
.globl pd_table
pd_table:
    .skip 4096
