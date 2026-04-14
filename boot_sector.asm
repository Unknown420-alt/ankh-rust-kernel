; Simple Boot Sector for ANKH Kernel
; This boot sector loads the kernel from disk and jumps to it

ORG 0x7C00
BITS 16

start:
    ; Set up segments
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7C00
    
    ; Load kernel from disk
    ; For now, just print a message and halt
    mov si, msg
    call print_string
    jmp $

print_string:
    lodsb
    or al, al
    jz done
    mov ah, 0x0E
    int 0x10
    jmp print_string
done:
    ret

msg db 'ANKH Boot Sector - Loading...', 0

; Fill to 510 bytes and add boot signature
times 510-($-$$) db 0
dw 0xAA55

; Kernel loading code would go here
; For now, this is just a placeholder
