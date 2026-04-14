; ANKH Kernel Bootloader
; 16-bit real mode boot sector

[BITS 16]
[ORG 0x7C00]

start:
    ; Save drive number
    mov [drive_num], dl
    
    ; Set up stack
    mov ax, 0x0000
    mov ss, ax
    mov sp, 0x7C00
    
    ; Set up data segments
    mov ax, 0x0000
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax
    
    ; Print loading message
    mov si, loading_msg
    call print_string
    
    ; Enable A20 line
    in al, 0x92
    or al, 2
    out 0x92, al
    
    ; Disable interrupts
    cli
    
    ; Switch to protected mode
    lgdt [gdt_descriptor]
    mov eax, cr0
    or eax, 1
    mov cr0, eax
    
    ; Far jump to set CS and enter 32-bit mode
    jmp 0x08:protected_mode

print_string:
    lodsb
    or al, al
    jz .done
    mov ah, 0x0E
    int 0x10
    jmp print_string
.done:
    ret

drive_num: db 0
loading_msg: db "ANKH Bootloader v0.1.0", 13, 10, "Loading kernel...", 13, 10, 0

; GDT Table
gdt_start:
    ; Null descriptor
    dq 0
    
    ; Code segment descriptor
    dw 0xFFFF       ; Limit
    dw 0x0000       ; Base (low)
    db 0x00         ; Base (middle)
    db 10011010b    ; Access byte
    db 11001111b    ; Flags + Limit (high)
    db 0x00         ; Base (high)
    
    ; Data segment descriptor
    dw 0xFFFF
    dw 0x0000
    db 0x00
    db 10010010b
    db 11001111b
    db 0x00

gdt_end:

gdt_descriptor:
    dw gdt_end - gdt_start - 1
    dd gdt_start

[BITS 32]
protected_mode:
    ; Set up segment registers
    mov ax, 0x10    ; Data segment selector
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax
    mov ss, ax
    
    ; Set up stack
    mov esp, 0x90000
    
    ; Enable PAE
    mov eax, cr4
    or eax, 1 << 5
    mov cr4, eax
    
    ; Load page table
    mov eax, 0x11000
    mov cr3, eax
    
    ; Enable long mode
    mov ecx, 0xC0000080
    rdmsr
    or eax, 1 << 8
    wrmsr
    
    ; Enable paging
    mov eax, cr0
    or eax, 1 << 31
    or eax, 1 << 0
    mov cr0, eax
    
    ; Jump to 64-bit mode
    jmp 0x08:start_long_mode

hang:
    jmp hang

[BITS 64]
start_long_mode:
    ; Set up final segment registers
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax
    mov ss, ax
    
    ; Jump to kernel main (higher half)
    mov rax, 0xFFFFFFFF80000000
    add rax, kernel_offset
    jmp rax

kernel_offset: dq 0x100000

; Fill rest of boot sector
times 510-($-$$) db 0
dw 0xAA55
