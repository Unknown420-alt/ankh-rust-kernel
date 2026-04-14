#!/usr/bin/env python3
"""Create a bootable floppy disk image for ANKH kernel"""

import struct

def create_floppy():
    # 1.44MB floppy
    floppy_size = 1474560
    floppy = bytearray(floppy_size)
    
    # Boot sector code
    boot = bytearray(512)
    
    # Simple boot code that loads kernel and runs it
    code = [
        # 0x00:cli
        0xFA,
        
        # Set segments
        0xB8, 0x00, 0x00,  # mov ax, 0
        0x8E, 0xD0,         # mov ss, ax
        0xBC, 0x00, 0x7C,   # mov sp, 0x7C00
        0x8E, 0xD8,         # mov ds, ax
        0x8E, 0xC0,         # mov es, ax
        
        # Enable A20
        0xE4, 0x92,
        0x0C, 0x02,
        0xE6, 0x92,
        
        # Print "B" for Boot
        0xB4, 0x0E,
        0xB0, 0x42,
        0xCD, 0x10,
        
        # Load GDT
        0x66, 0x0F, 0x01, 0x16, 0x40, 0x7C,
        
        # Enable PE
        0x0F, 0x20, 0xC0,
        0x0C, 0x01,
        0x0F, 0x22, 0xC0,
        
        # Jump to 32-bit
        0xEA, 0x34, 0x7C, 0x08, 0x00,
        
        # GDT at 0x7C40 (after boot code ends)
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0xFF, 0xFF, 0x00, 0x00, 0x00, 0x9A, 0xCF, 0x00,
        0xFF, 0xFF, 0x00, 0x00, 0x00, 0x92, 0xCF, 0x00,
        
        # GDT descriptor
        0x17, 0x00, 0x40, 0x7C, 0x00, 0x00,
        
        # 32-bit code at 0x7C54
        # Set segment regs
        0x66, 0xB8, 0x10, 0x00,
        0x66, 0x8E, 0xD8,
        0x66, 0x8E, 0xC0,
        0x66, 0x8E, 0xE0,
        0x66, 0x8E, 0xE8,
        0x66, 0x8E, 0xD0,
        
        # Stack
        0x66, 0xBC, 0x00, 0x00, 0x00, 0x10,
        
        # Jump to kernel (physical address 0x100000)
        0x66, 0xB8, 0x00, 0x00, 0x00, 0x10,
        0x66, 0xFF, 0xE0,
    ]
    
    for i, b in enumerate(code):
        if i < 510:
            boot[i] = b
    
    boot[510] = 0x55
    boot[511] = 0xAA
    
    floppy[0:512] = boot
    
    # Load kernel after boot sector
    try:
        with open('E:/kerneltest1/kernel.bin', 'rb') as f:
            kernel = f.read()
        
        # Load kernel starting at sector 2 (after boot sector)
        # Copy to 0x100000 in floppy image
        kernel_offset = 512 * 20  # Start at sector 20
        floppy[kernel_offset:kernel_offset + len(kernel)] = kernel
        
        print(f"Kernel ({len(kernel)} bytes) loaded at sector 20")
    except Exception as e:
        print(f"Warning: {e}")
    
    with open('E:/kerneltest1/target/ankh_floppy.img', 'wb') as f:
        f.write(floppy)
    
    print("Created: target/ankh_floppy.img")

if __name__ == '__main__':
    create_floppy()
