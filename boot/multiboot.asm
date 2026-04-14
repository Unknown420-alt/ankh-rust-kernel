; ANKH Kernel - Multiboot Header
; This header tells GRUB how to boot the kernel

[BITS 32]

section .multiboot
align 4

multiboot_header:
    dd 0xE85250D6              ; Magic number
    dd 0                        ; Architecture (0 = i386)
    dd multiboot_header_end - multiboot_header  ; Header length
    dd 0x100000 - (multiboot_header_end - multiboot_header) ; Checksum
    
    ; Optional tags would go here
    dw 0
    dw 0
    dd 8

multiboot_header_end:

; Kernel entry point
global _start
_start:
    ; Multiboot compliant kernel starts here
    ; Set up stack
    mov esp, 0x90000
    
    ; Set up segment registers
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax
    mov ss, ax
    
    ; Call kernel main (C code will be linked)
    extern kernel_main
    call kernel_main
    
    ; If kernel returns, halt
    jmp hang

hang:
    hlt
    jmp hang
