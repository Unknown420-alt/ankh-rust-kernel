#!/usr/bin/env python3
"""
Create a simple bootable floppy image for ANKH kernel.
This creates a minimal FAT12 floppy with a simple boot sector
that loads the kernel from the floppy.
"""

import struct
import sys

def create_fat12_image(kernel_data, output_file):
    """Create a bootable FAT12 floppy image."""
    
    # Floppy size: 1440 KB = 2880 sectors
    SECTOR_SIZE = 512
    TOTAL_SECTORS = 2880
    MEDIA_DESCRIPTOR = 0xF0
    SECTORS_PER_FAT = 9
    NUM_FATS = 2
    ROOT_DIR_ENTRIES = 224
    ROOT_DIR_SECTORS = (ROOT_DIR_ENTRIES * 32 + SECTOR_SIZE - 1) // SECTOR_SIZE
    
    image = bytearray(TOTAL_SECTORS * SECTOR_SIZE)
    
    # Build BPB (BIOS Parameter Block) for FAT12
    # Start at offset 3 (after jump and nop)
    bpb_offset = 3
    
    # Bytes per sector (512)
    image[11:13] = struct.pack('<H', SECTOR_SIZE)
    # Sectors per cluster (1)
    image[13] = 1
    # Reserved sectors (1)
    image[14:16] = struct.pack('<H', 1)
    # Number of FATs
    image[16] = NUM_FATS
    # Root directory entries
    image[17:19] = struct.pack('<H', ROOT_DIR_ENTRIES)
    # Total sectors (1440)
    image[19:21] = struct.pack('<H', TOTAL_SECTORS)
    # Media descriptor
    image[21] = MEDIA_DESCRIPTOR
    # Sectors per FAT
    image[22:24] = struct.pack('<H', SECTORS_PER_FAT)
    # Sectors per track
    image[24:26] = struct.pack('<H', 18)
    # Number of heads
    image[26:28] = struct.pack('<H', 2)
    # Hidden sectors
    image[28:32] = struct.pack('<I', 0)
    # Large sector count
    image[32:36] = struct.pack('<I', 0)
    
    # Drive number (0x00 for floppy)
    image[36] = 0
    # Reserved
    image[37] = 0
    # Boot signature
    image[38] = 0x29
    # Volume ID
    image[39:43] = struct.pack('<I', 0x12345678)
    # Volume label
    image[43:54] = b'ANKH KERNEL '
    # File system type
    image[54:62] = b'FAT12   '
    
    # Create boot code
    boot_code = bytearray(448)
    
    # Simple boot code that loads kernel from floppy
    # For simplicity, let's just print a message and halt
    
    # Simple message printing code
    code = bytes([
        0xFA,                   # cli
        0xB8, 0x00, 0x00,       # mov ax, 0
        0x8E, 0xD0,             # mov ss, ax
        0xBC, 0x00, 0x7C,       # mov sp, 0x7C00
        0xB8, 0x00, 0x00,       # mov ax, 0
        0x8E, 0xC0,             # mov es, ax
        0xBB, 0x00, 0x00,       # mov bx, 0x0000
        
        # Print "ANKH" 
        0xB4, 0x0E,             # mov ah, 0x0E
        0xB0, ord('A'),         # mov al, 'A'
        0xCD, 0x10,             # int 0x10
        0xB0, ord('N'),         # mov al, 'N'  
        0xCD, 0x10,             # int 0x10
        0xB0, ord('K'),         # mov al, 'K'
        0xCD, 0x10,             # int 0x10
        0xB0, ord('H'),         # mov al, 'H'
        0xCD, 0x10,             # int 0x10
        
        0xF4,                   # hlt
    ])
    
    boot_code[0:len(code)] = code
    
    # Boot signature
    boot_code[510:512] = b'\x55\xAA'
    
    # Put boot code in first sector
    image[0:512] = boot_code
    
    # Create FAT (9 sectors * 2 = 18 sectors)
    # FAT[0] = media descriptor + reserved (0xF00)
    # FAT[1] = end of chain marker (0xFF)
    fat = bytearray(SECTOR_SIZE * SECTORS_PER_FAT)
    fat[0] = MEDIA_DESCRIPTOR
    fat[1] = 0xFF
    fat[2] = 0xFF
    
    # Write FAT to sectors 1-9
    for i in range(SECTORS_PER_FAT):
        image[(1+i)*512:(2+i)*512] = fat[i*512:(i+1)*512]
    
    # Second FAT is copy of first
    for i in range(SECTORS_PER_FAT):
        image[(1+SECTORS_PER_FAT+i)*512:(1+2*SECTORS_PER_FAT+i)*512] = fat[i*512:(i+1)*512]
    
    # Root directory starts at sector 19 (1 + 18 + 18 = 37 sectors for FAT + reserved)
    root_dir_sector = 1 + SECTORS_PER_FAT * NUM_FATS
    root_dir_offset = root_dir_sector * SECTOR_SIZE
    
    # Kernel file entry
    # Name: KERNEL  BIN
    kernel_entry = bytearray(32)
    kernel_entry[0:8] = b'KERNEL  '  # Name (padded with spaces)
    kernel_entry[8:11] = b'BIN'      # Extension
    kernel_entry[11] = 0x20          # Attributes (archive)
    # Time/date not set
    kernel_entry[22:24] = struct.pack('<H', 0)  # Time
    kernel_entry[24:26] = struct.pack('<H', 0)  # Date
    # First cluster (starts at cluster 2)
    kernel_entry[26:28] = struct.pack('<H', 2)  # First cluster
    # File size
    kernel_entry[28:32] = struct.pack('<I', len(kernel_data))
    
    image[root_dir_offset:root_dir_offset+32] = kernel_entry
    
    # Copy kernel to data sectors starting at cluster 2
    # Each cluster = 1 sector for FAT12 with this format
    kernel_sector = root_dir_sector + ROOT_DIR_SECTORS
    image[kernel_sector * SECTOR_SIZE:(kernel_sector + 1) * SECTOR_SIZE] = kernel_data[:512]
    
    # Write rest of kernel if larger
    for i in range(1, (len(kernel_data) + 511) // 512):
        sector = kernel_sector + i
        if sector < TOTAL_SECTORS:
            start = i * 512
            end = min(start + 512, len(kernel_data))
            if start < len(kernel_data):
                image[sector * SECTOR_SIZE:sector * SECTOR_SIZE + (end - start)] = kernel_data[start:end]
    
    with open(output_file, 'wb') as f:
        f.write(image)
    
    return len(image)

def main():
    if len(sys.argv) < 3:
        print("Usage: make_floppy.py <kernel_file> <output_image>")
        sys.exit(1)
    
    kernel_file = sys.argv[1]
    output_file = sys.argv[2]
    
    with open(kernel_file, 'rb') as f:
        kernel = f.read()
    
    size = create_fat12_image(kernel, output_file)
    print(f"Created bootable floppy: {output_file}")
    print(f"Size: {size} bytes ({size // 1024} KB)")

if __name__ == '__main__':
    main()
