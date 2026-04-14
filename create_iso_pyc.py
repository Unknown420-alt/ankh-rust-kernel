#!/usr/bin/env python3
"""
Create a proper bootable ISO using pycdlib.
"""

import pycdlib
import os
import struct

def create_iso():
    print("Creating bootable ISO with pycdlib...")
    
    # Read kernel
    with open('E:/kerneltest1/kernel.bin', 'rb') as f:
        kernel = f.read()
    print(f"Kernel: {len(kernel)} bytes")
    
    # Create ISO
    iso = pycdlib.PyCdlib()
    
    # Initialize new ISO
    iso.new(rock_ridge='1.09', joliet=3)
    
    # Create boot catalog entry
    # For "no emulation" mode, we provide the kernel as the boot image
    
    # Create a simple boot catalog (El Torito)
    boot_catalog = bytearray(2048)
    
    # Validation entry (32 bytes)
    boot_catalog[0] = 0x01  # Header ID
    boot_catalog[1] = 0x00  # Platform ID (x86)
    boot_catalog[2:4] = b'\x00\x00'  # Reserved
    
    # Calculate checksum for validation entry
    # Sum of all 16-bit words should be 0
    # For simplicity, we'll use a fixed checksum
    boot_catalog[30] = 0x55
    boot_catalog[31] = 0xAA
    
    # Initial/Default Entry (at offset 32)
    boot_catalog[32] = 0x88  # Boot indicator (bootable)
    boot_catalog[33] = 0x00  # Boot media type (no emulation)
    boot_catalog[34:36] = struct.pack('<H', 0)  # Load segment
    boot_catalog[36] = 0x00  # System type
    boot_catalog[37] = 0x00  # Reserved
    boot_sectors = (len(kernel) + 511) // 512
    boot_catalog[38:40] = struct.pack('<H', boot_sectors)  # Load count
    # Starting sector LBA (sector 4 = after boot catalog)
    boot_catalog[40:44] = struct.pack('<I', 4)
    boot_catalog[44:48] = struct.pack('>I', 4)
    
    # Add boot catalog
    iso.add_data(
        bytes(boot_catalog),
        '/boot.catalog;1',
        boot_cat=True
    )
    
    # Add kernel as boot image
    # For no emulation mode, this is the actual boot image
    iso.add_data(
        kernel,
        '/boot/ankh.bin;1'
    )
    
    # Write ISO
    output = 'E:/kerneltest1/target/ankh_pycd.iso'
    iso.write(output)
    iso.close()
    
    print(f"Created: {output}")
    return output

if __name__ == '__main__':
    create_iso()
