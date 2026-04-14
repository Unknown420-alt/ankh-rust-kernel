/* ANKH Kernel - Flat linker script for QEMU direct boot */
/* Creates a kernel that can be loaded at 0x100000 and runs in 64-bit mode */

ENTRY(_start)

PHYSICAL_BASE = 0x100000;

SECTIONS {
    . = PHYSICAL_BASE;

    .text : {
        *(.text)
        *(.text.*)
    } =0x9090

    .rodata : {
        *(.rodata)
        *(.rodata.*)
    } =0

    .data : {
        *(.data)
        *(.data.*)
    } =0

    .bss : {
        *(.bss)
        *(.bss.*)
        *(COMMON)
    } =0
}
