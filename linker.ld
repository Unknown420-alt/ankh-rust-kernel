/* ANKH Kernel Linker Script */

OUTPUT_FORMAT("elf64-x86-64")
OUTPUT_ARCH(i386:x86-64)

ENTRY(kernel_main)

PHYSICAL_BASE = 0x100000;
KERNEL_PHYS = 0x100000;
KERNEL_STACK_SIZE = 32768;  /* 32 KB kernel stack */
KERNEL_STACK_TOP = KERNEL_PHYS + KERNEL_STACK_SIZE;

PHDRS {
    text PT_LOAD;
    note PT_NOTE;
}

SECTIONS {
    . = KERNEL_PHYS;

    /* PVH note at start. Placed in its own PT_NOTE phdr for PVH boot.
       fix_pvh_boot() in build.rs patches the entry in the note body. */
    .pvh_note : ALIGN(4) { KEEP(*(.pvh_note)) } :text :note

    .text : ALIGN(4096) { *(.text) *(.text.*) *(.boot) } :text =0

    .rodata : ALIGN(4096) { *(.rodata) *(.rodata.*) } :text =0

    .data : ALIGN(4096) { *(.data) *(.data.*) } :text =0

    .bss : ALIGN(4096) {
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