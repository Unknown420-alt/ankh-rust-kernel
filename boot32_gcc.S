.section .text.boot32, "ax"
.code32
.globl _start32
_start32:
    movl %ebx, multiboot_info_ptr
    cli
    lgdt gdt_descriptor
    movw $0x10, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %fs
    movw %ax, %gs
    movw %ax, %ss
    movl $stack_top, %esp
    movl %esp, %ebp
    movl %cr4, %eax
    orl $0x20, %eax
    movl %eax, %cr4
    movl $pdpt_table, %eax
    orl $0x03, %eax
    movl %eax, pml4_table
    movl $0x0, pml4_table+4
    movl $pd_table, %eax
    orl $0x03, %eax
    movl %eax, pdpt_table
    movl $0x0, pdpt_table+4
    movl $0x00000083, pd_table
    movl $0x0, pd_table+4
    movl $0x00200083, pd_table+8
    movl $0x0, pd_table+12
    movl $pml4_table, %eax
    movl %eax, %cr3
    movl $0xC0000080, %ecx
    rdmsr
    orl $0x100, %eax
    wrmsr
    movl %cr0, %eax
    orl $0x80000000, %eax
    movl %eax, %cr0
    lgdt gdt64_descriptor
    pushl $0x08
    leal _start64, %eax
    pushl %eax
    lretl
