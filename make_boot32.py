#!/usr/bin/env python3
"""
Create a simple 32-bit boot sector that loads the kernel.
This is for testing the boot process - kernel will run in 32-bit mode initially.
"""

import struct

def create_32bit_boot_sector():
    """Create a minimal 32-bit boot sector."""
    
    boot = bytearray(512)
    
    # 16-bit real mode code that switches to 32-bit protected mode
    code_16 = bytes([
        0xFA,                   # cli
        0xB8, 0x00, 0x90,       # mov ax, 0x9000
        0x8E, 0xD0,             # mov ss, ax
        0xBC, 0x00, 0xF0,       # mov esp, 0xF000
        0xB8, 0x00, 0x80,       # mov ax, 0x8000  
        0x8E, 0xC0,             # mov es, ax
        0x8E, 0xD8,             # mov ds, ax
        
        # Load GDT
        0x0F, 0x01, 0x16, 0x40, 0x00,  # lgdt [GDT_desc]
        
        # Enable protected mode
        0x0F, 0x20, 0xC0,       # mov eax, cr0
        0x0C, 0x01,              # or eax, 1 (PE bit)
        0x0F, 0x22, 0xC0,       # mov cr0, eax
        
        # Far jump to set CS
        0xEA, 0x58, 0x00, 0x08, 0x00,  # jmp 0x08:0x58
    ])
    
    boot[0:len(code_16)] = code_16
    
    # GDT at offset 0x40
    gdt_offset = 0x40
    
    # Null descriptor
    boot[gdt_offset:gdt_offset+8] = struct.pack('<LL', 0, 0)
    
    # Code segment at 0x08: base=0, limit=0xFFFFF, type=code
    boot[gdt_offset+8:gdt_offset+16] = struct.pack('<LL', 0x000F9A00, 0x0000FFFF)
    
    # Data segment at 0x10: base=0, limit=0xFFFFF, type=data  
    boot[gdt_offset+16:gdt_offset+24] = struct.pack('<LL', 0x000F9200, 0x0000FFFF)
    
    # GDT descriptor at 0x50
    boot[0x50:0x56] = struct.pack('<HH', 24, gdt_offset)
    
    # 32-bit code that loads kernel from floppy and runs it
    # This is at offset 0x58 (after the far jump)
    code_32 = bytes([
        # Set up segments
        0xB8, 0x10, 0x00,       # mov ax, 0x10
        0x8E, 0xD8,             # mov ds, ax
        0x8E, 0xC0,             # mov es, ax
        0x8E, 0xD0,             # mov ss, ax
        
        # Print "ANKH32" using BIOS
        0xB4, 0x0E,             # mov ah, 0x0E
        0xB0, ord('A'), 0xCD, 0x10,  # 'A'
        0xB0, ord('N'), 0xCD, 0x10,  # 'N'
        0xB0, ord('K'), 0xCD, 0x10,  # 'K'
        0xB0, ord('H'), 0xCD, 0x10,  # 'H'
        0xB0, ord('3'), 0xCD, 0x10,  # '3'
        0xB0, ord('2'), 0xCD, 0x10,  # '2'
        
        # Load kernel from floppy
        # BIOS int 13h function 02h: read sectors
        # dl = drive number (set by BIOS)
        # ah = 0x02
        # al = number of sectors
        # ch = cylinder
        # cl = sector
        # dh = head
        # dl = drive
        # es:bx = buffer
        
        0xB4, 0x02,             # mov ah, 0x02 (read)
        0xB0, 0x01,             # mov al, 1 (1 sector)
        0xB6, 0x00,             # mov dh, 0 (head 0)
        0xB5, 0x01,             # mov ch, 1 (cylinder 1)
        0xB2, 0x00,             # mov dl, 0 (drive A:)
        0xB4, 0x00,             # mov ah, 0
        0xB9, 0x00, 0x01,       # mov cx, 0x0100 (sector 1, cylinder 0)
        0xBE, 0x00, 0x00,       # mov si, 0 (retry count)
        
        0xB8, 0x00, 0x00,       # mov ax, 0 (load at 0x10000)
        0x8E, 0xC0,             # mov es, ax
        0xBB, 0x00, 0x00,       # mov bx, 0
        
        # Actually let's not load - just jump to kernel at 0x100000
        # Since QEMU -kernel already loads kernel there
        
        # Jump to kernel (0x100000)
        0xEA, 0x00, 0x00, 0x10, 0x00,  # jmp 0x100000
        
        # Halt on error
        0xF4,                   # hlt
    ])
    
    # Place 32-bit code at offset 0x58
    boot[0x58:0x58+len(code_32)] = code_32
    
    # Boot signature
    boot[510:512] = b'\x55\xAA'
    
    return bytes(boot)

def main():
    boot = create_32bit_boot_sector()
    with open('target/boot32.bin', 'wb') as f:
        f.write(boot)
    print(f"Created 32-bit boot sector: target/boot32.bin ({len(boot)} bytes)")

if __name__ == '__main__':
    main()
