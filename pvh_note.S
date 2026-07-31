# PVH Note section for QEMU
# ELF Note format for PVH boot

.section .note.pvh,"a",@note

.p2align 3
.globl pvh_start
pvh_start:
    .long 6           # namesize (length of "Linux\0" = 5 + 1 null = 6, but aligned to 4)
    .long 16          # descsz (entry 8 + flags 8 = 16)
    .long 0x200       # type (NT_X86_X86_84)
    .asciz "Linux"    # name
    .p2align 3
    .quad _start      # entry point
    .quad 0           # flags
pvh_end:
    .size pvh_start, pvh_end - pvh_start
