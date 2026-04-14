; ANKH Kernel Bootloader - Stage 1
; This is a minimal bootloader that loads the kernel from disk
; and jumps to it in protected mode

ORG 0x7C00
BITS 16

KERNEL_LOAD_ADDR   EQU 0x100000    ; Where to load kernel
KERNEL_SECTOR      EQU 10          ; Kernel starts at sector 10
KERNEL_SECTORS     EQU 1500        ; Approx 750KB max

start:
    ; Set up segments
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7C00
    
    ; Enable A20 line
    in al, 0x92
    or al, 2
    out 0x92, al
    
    ; Load kernel from disk
    ; We'll load it to 0x1000 first, then copy to 0x100000
    
    mov bx, 0x1000        ; Buffer address
    mov ah, 0x02          ; BIOS read sector
    mov al, 20            ; Sectors to read
    mov ch, 0             ; Cylinder 0
    mov cl, 2             ; Start from sector 2
    mov dh, 0             ; Head 0
    mov dl, 0x80          ; First hard disk
    int 0x13
    
    jc disk_error
    
    ; Copy kernel from 0x1000 to 0x100000
    mov si, 0x1000
    mov di, KERNEL_LOAD_ADDR
    mov cx, 20 * 512
    rep movsb
    
    ; Print success message
    mov si, msg_ok
    call print
    
    ; Jump to kernel (in protected mode would be better)
    ; For now, just halt
    jmp $

disk_error:
    mov si, msg_err
    call print
    jmp $

print:
    lodsb
    or al, al
    jz .done
    mov ah, 0x0E
    int 0x10
    jmp print
.done:
    ret

msg_err db 'Disk error!', 0
msg_ok  db 'Loaded OK', 0

; Boot signature
times 510-($-$$) db 0
dw 0xAA55
