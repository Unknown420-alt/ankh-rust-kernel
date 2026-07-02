.section .multiboot2, "a"
.align 8
.globl mb2_magic
mb2_magic:
    .long 0xe85250d6
    .long 0
    .long mb2_end - mb2_magic
    .long -(0xe85250d6 + 0 + (mb2_end - mb2_magic))
    # End tag
    .word 0
    .word 0
    .long 8
mb2_end:
