#!/usr/bin/env python3
"""
Create a minimal bootloader that loads ANKH kernel from disk
and jumps to it in protected/long mode.
"""

import struct
import os

def create_bootloader():
    # Boot sector code - 512 bytes
    boot = bytearray(512)
    
    # Machine code for a simple bootloader that:
    # 1. Loads kernel from disk
    # 2. Enables A20
    # 3. Enters protected mode
    # 4. Jumps to kernel at 0x100000
    
    code = [
        # 0x00: Disable interrupts
        0xFA,  # cli
        
        # Set up segments
        0xB8, 0x00, 0x00,  # mov ax, 0
        0x8E, 0xD0,         # mov ss, ax
        0xBC, 0x00, 0x7C,   # mov sp, 0x7C00
        0x8E, 0xD8,         # mov ds, ax
        0x8E, 0xC0,         # mov es, ax
        
        # Enable A20
        0xE4, 0x92,         # in al, 0x92
        0x0C, 0x02,         # or al, 2
        0xE6, 0x92,         # out 0x92, al
        
        # Load kernel from disk (simplified - just read some sectors)
        # For now, just print message and jump to 0x100000
        # where our kernel should already be loaded by QEMU
        
        # Print "K" to indicate boot sector running
        0xB4, 0x0E,         # mov ah, 0x0E
        0xB0, 0x4B,         # mov al, 'K'
        0xCD, 0x10,         # int 0x10
        
        # Enable protected mode - load GDT
        0x66, 0x0F, 0x01, 0x16, 0x30, 0x7C,  # lgdt [0x7C30]
        
        # Enable PE bit in CR0
        0x0F, 0x20, 0xC0,   # mov eax, cr0
        0x0C, 0x01,         # or eax, 1
        0x0F, 0x22, 0xC0,   # mov cr0, eax
        
        # Far jump to set CS
        0xEA, 0x20, 0x00, 0x08, 0x00,  # jmp 0x08:0x20
        
        # GDT starts at 0x7C30
        # 16 bytes (3 descriptors)
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,  # Null
        0xFF, 0xFF, 0x00, 0x00, 0x00, 0x9A, 0xCF, 0x00,  # Code
        0xFF, 0xFF, 0x00, 0x00, 0x00, 0x92, 0xCF, 0x00,  # Data
        
        # GDT descriptor
        0x17, 0x00, 0x30, 0x7C, 0x00, 0x00,
        
        # 32-bit code starts here at 0x7C50
        # Set up segment registers
        0x66, 0xB8, 0x10, 0x00,  # mov ax, 0x10
        0x66, 0x8E, 0xD8,         # mov ds, ax
        0x66, 0x8E, 0xC0,         # mov es, ax  
        0x66, 0x8E, 0xE0,         # mov fs, ax
        0x66, 0x8E, 0xE8,         # mov gs, ax
        0x66, 0x8E, 0xD0,         # mov ss, ax
        
        # Set up stack
        0x66, 0xBC, 0x00, 0x00, 0x00, 0x10,  # mov esp, 0x10000000
        
        # Enable PAE/paging (optional, kernel sets this up)
        
        # Jump to kernel entry
        0x66, 0xB8, 0x57, 0x16, 0x00, 0x00,  # mov eax, 0x1657 (placeholder)
        0x66, 0xFF, 0xE0,         # jmp eax
    ]
    
    # Copy code to boot sector
    for i, b in enumerate(code):
        if i < 512:
            boot[i] = b
    
    # Boot signature
    boot[510] = 0x55
    boot[511] = 0xAA
    
    return bytes(boot)

def create_disk_image():
    # Read kernel
    with open('E:/kerneltest1/kernel.bin', 'rb') as f:
        kernel = f.read()
    
    kernel_size = len(kernel)
    print(f"Kernel: {kernel_size} bytes")
    
    # Create 10MB disk
    disk_size = 10 * 1024 * 1024
    disk = bytearray(disk_size)
    
    # Add boot sector
    boot_sector = create_bootloader()
    disk[0:512] = boot_sector
    
    # Partition table - make sector 1 bootable
    # Partition 1: starts at sector 1, bootable
    disk[446] = 0x80  # Bootable
    disk[447:451] = b'\xFE\xFF\xFF'  # CHS
    disk[451] = 0x83  # Type: Linux
    disk[452:456] = b'\xFE\xFF\xFF'  # CHS end
    disk[456:460] = struct.pack('<I', 1)  # Start LBA
    disk[460:464] = struct.pack('<I', (disk_size // 512) - 1)  # Size
    
    # Copy kernel to memory location 0x100000 (1MB)
    # This is where QEMU -kernel loads the kernel
    kernel_offset = 0x100000
    disk[kernel_offset:kernel_offset + kernel_size] = kernel
    
    print(f"Kernel loaded at: 0x{kernel_offset:x}")
    
    # Write disk image
    output = 'E:/kerneltest1/target/ankh_boot.img'
    with open(output, 'wb') as f:
        f.write(disk)
    
    print(f"Created: {output}")
    return output

if __name__ == '__main__':
    create_disk_image()
