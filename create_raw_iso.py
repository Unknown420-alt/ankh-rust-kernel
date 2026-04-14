#!/usr/bin/env python3
"""Create a minimal bootable disk image for ANKH kernel"""

import struct
import sys

def create_minimal_iso(kernel_file, output_file):
    """Create a minimal ISO with the kernel as a raw binary"""
    
    # Read kernel
    with open(kernel_file, 'rb') as f:
        kernel = f.read()
    
    print(f"Kernel size: {len(kernel)} bytes")
    
    # For a minimal bootable image, we need:
    # 1. A boot sector (512 bytes)
    # 2. Kernel loaded at 0x100000
    
    # Simple 16-bit boot sector that jumps to kernel
    boot_sector = bytearray(512)
    
    # Boot code: jump to 0x100000 where kernel loads
    boot_sector[0:2] = b'\xeb\xfe'  # jmp $
    boot_sector[510:512] = struct.pack('<H', 0xAA55)  # Boot signature
    
    # Write output
    with open(output_file, 'wb') as f:
        f.write(boot_sector)
        # Pad to at least 1440KB (floppy size)
        f.write(b'\x00' * (1474560 - 512))
        # Then write kernel at offset 0x100000 (1MB)
        f.write(b'\x00' * (0x100000 - 1474560))
        f.write(kernel)
    
    print(f"Created {output_file}")

if __name__ == '__main__':
    if len(sys.argv) < 3:
        print("Usage: create_raw_iso.py <kernel> <output.img>")
        sys.exit(1)
    
    create_minimal_iso(sys.argv[1], sys.argv[2])
