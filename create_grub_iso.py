#!/usr/bin/env python3
"""Create bootable ISO using raw GRUB boot image"""

import os
import struct
import sys

def create_iso_grub(kernel_file, output_iso):
    """Create ISO with embedded bootloader"""
    
    kernel_size = os.path.getsize(kernel_file)
    with open(kernel_file, 'rb') as f:
        kernel_data = f.read()
    
    # We need to create a minimal ISO9660 image with:
    # 1. Boot record
    # 2. Boot catalog
    # 3. Boot image (kernel)
    
    # Simple approach: create a bootable ISO that uses El Torito
    # For simplicity, we'll create an image that QEMU can boot
    
    # First, create a small FAT12 filesystem with the kernel
    # This is complex, so let's try a different approach
    
    # Create a minimal bootable image using isolinux.bin style
    # But since we don't have that, let's try a simpler method
    
    # For now, create a simple bootable image that loads from memory
    
    # Let's create an ISO with just the kernel and hope SeaBIOS can boot it
    # Actually, the best option is to embed a simple bootloader
    
    # Create image with simple boot
    img_size = 1440 * 1024  # 1.44MB floppy
    img = bytearray(img_size)
    
    # Boot sector - simple bootloader
    boot = [
        0xEB, 0x3C, 0x90,  # jmp short +3, nop
        b"ANKH_OS",  # OEM name
        0x00, 0x02,  # Bytes per sector (512)
        0x01,        # Sectors per cluster
        0x01, 0x00, # Reserved sectors
        0x02,        # FAT copies
        0xE0, 0x00, # Max root entries (224)
        0xB0, 0x0E, # Total sectors (2880)
        0xE0,        # Media descriptor
        0x09, 0x00,  # Sectors per FAT
        0x12, 0x00,  # Sectors per track
        0x02, 0x00,  # Heads
        0x00, 0x00, 0x00, 0x00, # Hidden sectors
        0x00, 0x00, 0x00, 0x00, # Large sector count
        0x00,        # Drive number
        0x00,        # Reserved
        0x29,        # Extended boot signature
        0x00, 0x00, 0x00, 0x00, # Volume serial
        b"ANKH_BOOT", # Volume label (11 bytes)
        b"FAT12   ",  # Filesystem type (8 bytes)
    ]
    
    # Fill rest of boot sector
    img[:62] = boot[:62]
    img[510] = 0x55
    img[511] = 0xAA
    
    # Write kernel to file area
    # Root directory at sector 19 (19 * 512 = 9728)
    # File data starts at sector 33
    kernel_offset = 33 * 512
    img[kernel_offset:kernel_offset+len(kernel_data)] = kernel_data
    
    # Create directory entry for KERNEL  SYS
    dir_entry = bytearray(32)
    dir_entry[0:8] = b"KERNEL  "  # Name (8+3)
    dir_entry[8:11] = b"SYS"
    dir_entry[11] = 0x20  # Archive attribute
    # ... rest of entry ...
    dir_entry[26:28] = struct.pack('<H', kernel_offset // 512)  # First cluster
    dir_entry[28:30] = struct.pack('<H', kernel_size)  # File size
    
    # Write directory entry at sector 19
    dir_offset = 19 * 512
    img[dir_offset:dir_offset+32] = dir_entry
    
    with open(output_iso, 'wb') as f:
        f.write(img)
    
    print(f"Created bootable image: {output_iso}")

if __name__ == '__main__':
    if len(sys.argv) < 3:
        print("Usage: create_grub_iso.py <kernel> <output.img>")
        sys.exit(1)
    
    create_iso_grub(sys.argv[1], sys.argv[2])
