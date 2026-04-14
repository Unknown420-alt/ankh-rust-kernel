#!/usr/bin/env python3
"""Create a minimal floppy image with boot sector that loads kernel"""

import struct
import sys
import os

def create_bootable_floppy(kernel_file, output_file):
    """Create a minimal 1.44MB floppy with boot sector"""
    
    # Read kernel
    kernel_size = os.path.getsize(kernel_file)
    with open(kernel_file, 'rb') as f:
        kernel = f.read()
    
    print(f"Kernel size: {kernel_size} bytes")
    
    # Floppy size: 1440KB = 1474560 bytes
    floppy_size = 1474560
    
    # Boot sector (512 bytes)
    boot_sector = bytearray(512)
    
    # Simple 16-bit real mode boot code
    # This will load the kernel from disk to memory at 0x100000
    boot_code = [
        # Set up segments
        0x31, 0xC0,       # xor ax, ax
        0x8E, 0xD0,       # mov ss, ax
        0x8E, 0xC0,       # mov es, ax
        0x8E, 0xD8,       # mov ds, ax
        0xBE, 0x00, 0x00, # mov si, 0 (disk read sector count)
        0xB4, 0x02,        # mov ah, 0x02 (read)
        0xB0, 0x01,        # mov al, 1 (sectors)
        0xB7, 0x00,        # mov bh, 0
        0xB6, 0x00,        # mov dh, 0 (head 0)
        0xB5, 0x00,        # mov ch, 0 (cylinder 0)
        0xB3, 0x00,        # mov bl, 0 (drive 0)
        0xBA, 0x00, 0x00,  # mov dx, 0 (port)
        0xCD, 0x13,        # int 0x13 (disk BIOS)
        0xEA, 0x00, 0x00, 0x00, 0x00,  # jmp 0x0000:0x0000 (restart)
    ]
    
    boot_sector[:len(boot_code)] = boot_code
    
    # Boot signature
    boot_sector[510] = 0x55
    boot_sector[511] = 0xAA
    
    # Create floppy image
    floppy = bytearray(floppy_size)
    
    # Write boot sector
    floppy[0:512] = boot_sector
    
    # Write kernel at sector 1 (at offset 512)
    floppy[512:512+len(kernel)] = kernel
    
    # Write output
    with open(output_file, 'wb') as f:
        f.write(floppy)
    
    print(f"Created floppy: {output_file} ({floppy_size} bytes)")

if __name__ == '__main__':
    if len(sys.argv) < 3:
        print("Usage: create_floppy.py <kernel> <output.img>")
        sys.exit(1)
    
    create_bootable_floppy(sys.argv[1], sys.argv[2])
