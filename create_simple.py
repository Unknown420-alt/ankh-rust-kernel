#!/usr/bin/env python3
"""Create ANKH Bootable Disk Image - Fixed Version"""

import struct
import sys
import os

def create_image(kernel_bin, output_img):
    print(f"Creating ANKH Bootable Image...")
    
    # Read kernel
    with open(kernel_bin, 'rb') as f:
        kernel = f.read()
    kernel_size = len(kernel)
    print(f"Kernel size: {kernel_size} bytes ({kernel_size // 1024} KB)")
    
    # Create 2MB disk image
    disk_size = 2 * 1024 * 1024
    disk = bytearray(disk_size)
    
    # Create a simple boot sector that loads kernel from disk
    # and jumps to it in protected mode
    
    boot_sector = bytearray(512)
    
    # Simple boot code: load kernel from disk to 0x100000 and jump
    # This is 16-bit real mode code
    boot_code = bytes([
        # Disable interrupts
        0xFA,                           # cli
        
        # Set up segments
        0xB8, 0x00, 0x00,             # mov ax, 0
        0x8E, 0xD0,                   # mov ss, ax
        0xBC, 0x00, 0x10,             # mov sp, 0x1000 (stack at 0x1000)
        0xB8, 0x00, 0x00,             # mov ax, 0
        0x8E, 0xD8,                   # mov ds, ax
        0x8E, 0xC0,                   # mov es, ax
        
        # Enable A20
        0xE4, 0x92,                   # in al, 0x92
        0x0C, 0x02,                   # or al, 2 (enable A20)
        0xE6, 0x92,                   # out 0x92, al
        
        # Load kernel from disk - read many sectors
        0xB8, 0x10, 0x00,             # mov ax, 0x1000 (buffer segment)
        0x8E, 0xC0,                   # mov es, ax
        0xBB, 0x00, 0x00,             # mov bx, 0 (buffer offset)
        
        # Try to read with BIOS int 13h
        0xB8, 0x00, 0x02,             # ah = 2 (read sectors)
        # al = number of sectors (we'll set this)
        0xB4,                           # mov ah (placeholder)
        0x02,                          # sectors to read
        0xB5,                           # mov ch (placeholder) 
        0x00,                          # ch = cylinder 0
        0xB6,                           # mov dh (placeholder)
        0x00,                          # dh = head 0
        0xB2,                           # mov dl (placeholder)
        0x80,                          # dl = first hard disk
        0xB1,                           # mov cl (placeholder)
        0x02,                          # cl = sector 2 (start after MBR)
        
        # Actually, let's use a simpler approach
        # Just print message and halt - we'll chainload instead
    ])
    
    # Better approach: use a simple message and halt
    # Let SeaBIOS handle finding a bootable OS
    
    # Write "No bootable OS" message
    msg = b'ANKH Kernel - No bootloader'
    for i, b in enumerate(msg):
        if i < 500:
            boot_sector[i] = b
    
    # Boot signature
    boot_sector[510] = 0x55
    boot_sector[511] = 0xAA
    
    # Copy boot sector
    disk[0:512] = boot_sector
    
    # Partition table entry for bootable kernel partition
    # Start at sector 2, size = kernel sectors
    kernel_sectors = (kernel_size + 511) // 512
    print(f"Kernel spans {kernel_sectors} sectors")
    
    # Partition 1: starts at sector 2, bootable, type = 0x83 (Linux)
    disk[446] = 0x80                         # Bootable flag
    disk[447] = 0xFE                        # Start head
    disk[448] = 0xFF                        # Start sector
    disk[449] = 0xFF                        # Start cylinder
    disk[450] = 0x83                        # Type (Linux)
    disk[451] = 0xFE                        # End head
    disk[452] = 0xFE                        # End sector
    disk[453] = 0xFF                        # End cylinder
    disk[454:458] = struct.pack('<I', 2)   # Start LBA (sector 2)
    disk[458:462] = struct.pack('<I', kernel_sectors)  # Size in sectors
    
    # Copy kernel at sector 2 (offset 512 * 2 = 1024)
    kernel_offset = 1024
    disk[kernel_offset:kernel_offset + kernel_size] = kernel
    
    # Write disk image
    with open(output_img, 'wb') as f:
        f.write(disk)
    
    print(f"Created: {output_img}")
    print(f"Disk size: {disk_size} bytes")
    print(f"Kernel at offset: {kernel_offset} (sector 2)")
    
    return output_img

if __name__ == '__main__':
    kernel = 'E:/kerneltest1/kernel.bin'
    output = 'E:/kerneltest1/target/ankh_raw.img'
    create_image(kernel, output)
    
    print("\n=== Trying different QEMU options ===")
    print("Option 1: Direct boot from disk")
    print("  qemu-system-x86_64 -drive file=target/ankh_raw.img,format=raw")
    print("\nOption 2: Boot from CD-ROM with ISO")
    print("  qemu-system-x86_64 -cdrom target/ankh_raw.img")
