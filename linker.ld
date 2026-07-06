/* ANKH Kernel Linker Script */

OUTPUT_FORMAT("elf64-x86-64")
OUTPUT_ARCH(i386:x86-64)

ENTRY(_boot32)

PHYSICAL_BASE = 0x100000;
KERNEL_PHYS = 0x100000;
KERNEL_STACK_SIZE = 32768;

PHDRS {
    text PT_LOAD;
    note PT_NOTE;
}

SECTIONS {
    . = KERNEL_PHYS;

    /* 32-bit trampoline — must be first for GRUB entry point */
    .boot32 : {
        *(.boot32)
    } :text

    /* GDT data for trampoline */
    .boot32_data : {
        *(.boot32_data)
    } :text

    /* Multiboot2 header — must be within first 32KB of OS image */
    . = ALIGN(4);
    .mb2_header : {
        *(.multiboot2)
        *(.multiboot)
    } :text

    /* PVH note — for QEMU PVH boot */
    .pvh_note : { KEEP(*(.pvh_note)) } :note

    .text : { *(.text) *(.text.*) *(.boot) } :text

    .rodata : { *(.rodata) *(.rodata.*) } :text =0

    .data : { *(.data) *(.data.*) } :text =0

    .bss : {
        __bss_start = .;
        *(.bss) *(.bss.*) *(COMMON)
        __bss_end = .;
    } :text

    .stack : ALIGN(16) {
        __stack_start = .;
        . = . + KERNEL_STACK_SIZE;
        __stack_end = .;
    } :text =0

    /DISCARD/ : { *(.eh_frame) *(.note.gnu.property) *(.comment) }
}
