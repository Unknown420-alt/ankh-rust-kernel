//! PVH ELF Note for QEMU boot
//! This provides the PVH boot information that QEMU's -kernel option requires

// Use global_asm to emit the PVH note into .note section
core::arch::global_asm!(
    r#"
    .section .note, "a", @note
    .p2align 3
    .global pvh_note
pvh_note:
    .long 5           # namesize (length of "Linux\0" = 6, but spec says 5 without null)
    .long 16          # descsz (8 bytes entry + 8 bytes flags = 16)
    .long 0x200       # type (NT_X86_X86_84)
    .asciz "Linux"    # name
    .p2align 3
    .quad 0x100000     # entry point (PVH load address)
    .quad 0            # flags
    .size pvh_note, . - pvh_note
    .previous
"#
);
