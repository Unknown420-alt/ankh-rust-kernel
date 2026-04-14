/* ANKH Kernel Linker Script */

OUTPUT_FORMAT("elf64-x86-64")
OUTPUT_ARCH(i386:x86-64)

ENTRY(kernel_main)

PHYSICAL_BASE = 0x100000;
KERNEL_PHYS = 0x100000;
KERNEL_STACK_SIZE = 16384;
KERNEL_STACK_TOP = KERNEL_PHYS + KERNEL_STACK_SIZE;

PHDRS {
    note PT_NOTE;
    load PT_LOAD;
}

SECTIONS {
    /* Keep .note at 0x80 for PVH */
    .note 0x80 : { KEEP(*(.note)) } :note

    . = KERNEL_PHYS;
    .text : { *(.text) *(.text.*) } :load =0
    
    .rodata : { *(.rodata) *(.rodata.*) } :load =0
    
    .data : { *(.data) *(.data.*) } :load =0
    
    .bss : { *(.bss) *(.bss.*) *(COMMON) } :load =0
    
    .stack : { . = . + KERNEL_STACK_SIZE; } :load =0

    /DISCARD/ : { *(.eh_frame) }
}
