#!/usr/bin/env python3
"""Create a FAT32 disk image with test files for ANKH kernel testing"""
import struct
import os

def create_fat32_image(output_path, size_mb=32):
    size = size_mb * 1024 * 1024
    img = bytearray(size)
    
    # FAT32 BPB at offset 0
    bpb = bytearray(512)
    bpb[0:3] = b'\xEB\x58\x90'  # Jump
    bpb[3:11] = b'MSWIN4.1'    # OEM
    struct.pack_into('<H', bpb, 0x0B, 512)   # Bytes per sector
    bpb[0x0D] = 8              # Sectors per cluster (4KB)
    struct.pack_into('<H', bpb, 0x0E, 32)     # Reserved sectors
    bpb[0x10] = 2              # Number of FATs
    bpb[0x15] = 0xF8           # Media type
    struct.pack_into('<I', bpb, 0x24, 256)     # FAT size (sectors)
    struct.pack_into('<I', bpb, 0x2C, 2)       # Root cluster
    struct.pack_into('<H', bpb, 0x30, 1)       # FS info sector
    bpb[0x42] = 0x29           # Boot signature
    struct.pack_into('<I', bpb, 0x43, 0x12345678)  # Volume ID
    bpb[0x47:0x52] = b'ANKH OS    '  # Volume label
    bpb[0x52:0x5A] = b'FAT32   '     # FS type
    struct.pack_into('<H', bpb, 0x1FE, 0xAA55)  # Boot sector signature
    
    # Write BPB
    img[0:512] = bpb
    
    # Write backup boot sector at sector 6
    img[6*512:7*512] = bpb
    
    # Initialize FAT32 tables
    for fat_num in range(2):
        fat_offset = 32 * 512 + fat_num * 256 * 512
        # Cluster 0 and 1 are reserved
        img[fat_offset:fat_offset+4] = b'\xF8\xFF\xFF\x0F'
        img[fat_offset+4:fat_offset+8] = b'\xF8\xFF\xFF\x0F'
        # Cluster 2 = end of chain (root directory)
        struct.pack_into('<I', img, fat_offset + 8, 0x0FFFFFF8)
    
    # Data starts at sector 544 (reserved=32 + FAT1=256 + FAT2=256)
    data_start = 544
    
    # Create root directory at cluster 2
    root_offset = data_start * 512
    
    # Create HELLO.TXT entry
    entry = bytearray(32)
    entry[0:8] = b'HELLO   '
    entry[8:11] = b'TXT'
    entry[0x0B] = 0x20  # Archive
    struct.pack_into('<H', entry, 0x1A, 3)  # Cluster 3
    struct.pack_into('<I', entry, 0x1C, 13)  # Size
    img[root_offset:root_offset+32] = entry
    
    # Write file data at cluster 3
    data_offset = (data_start + (3-2) * 8) * 512  # Cluster 3
    hello_data = b'Hello ANKH!\r\n'
    img[data_offset:data_offset+len(hello_data)] = hello_data
    
    with open(output_path, 'wb') as f:
        f.write(img)
    
    print(f'FAT32 image created: {output_path} ({size_mb}MB)')

if __name__ == '__main__':
    output = r'E:\vmtest\kerneltest1\disk_fat32.img'
    create_fat32_image(output, 32)
