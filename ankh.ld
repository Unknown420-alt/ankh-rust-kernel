/* ankh.ld — Linker script for ANKH kernel
 *
 * .multiboot is placed FIRST. GRUB scans raw file bytes from offset 0
 * for the multiboot1 magic. Any data before .multiboot shifts the header
 * and breaks the boot. The ASSERT below makes this a hard build failure. */

OUTPUT_FORMAT(elf64-x86-64)
OUTPUT_ARCH(i386:x86-64)
ENTRY(_start32)

KERNEL_BASE = 0x00100000;

PHDRS {
    load    PT_LOAD FLAGS(7);  /* RWX — single segment for multiboot compatibility */
    note    PT_NOTE;
}

SECTIONS
{
    . = KERNEL_BASE;

    /* ── .multiboot MUST be the very first section ── */
    .multiboot : {
        KEEP(*(.multiboot))
    } :load

    /* Hard check: if this trips, the header drifted past the scan window. */
    ASSERT(. - KERNEL_BASE < 0x2000,
           "FATAL: .multiboot beyond 8 KiB — GRUB/QEMU will not find the header")

    /* ── 32-bit boot stub ── */
    .text : ALIGN(16) {
        __kernel_start = .;
        *(.text)
        *(.text.*)
    } :load

    /* ── 64-bit entry, serial, GDT ── */
    .text64 : ALIGN(16) {
        *(.text64)
    } :load

    /* ── Read-only data ── */
    .rodata : ALIGN(4) {
        *(.rodata)
        *(.rodata.*)
    } :load

    /* ── GDT (must be writable for lgdt) ── */
    .gdt : ALIGN(4) {
        *(.gdt)
    } :load

    /* ── Mutable data ── */
    .data : ALIGN(8) {
        *(.data)
        *(.data.*)
    } :load

    /* ── Multiboot2 header (must precede .bss — bootloader reads ELF headers,  ── */
    /*     and .bss is zeroed, potentially corrupting header data)               */
    .multiboot2 : ALIGN(4) {
        *(.multiboot2)
    } :load

    /* ── BSS (zeroed by boot32.S before use) ── */
    .bss : ALIGN(8) {
        __bss_start = .;
        *(.bss)
        *(.bss.*)
        *(COMMON)
        __bss_end = .;
    } :load

    __kernel_end = .;

    /* ── PVH boot note (needed for QEMU PVH boot) ── */
    .pvh_note : ALIGN(4) {
        *(.pvh_note)
    } :note

    /* ── Strip everything that shifts layout ── */
    /DISCARD/ : {
        *(.note.GNU-stack)
        *(.eh_frame*)
        *(.comment)
        *(.GCC.command.line)
    }
}
