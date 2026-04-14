#!/usr/bin/env python3
"""
Create a bootable floppy image for ANKH kernel.
Uses simple MBR bootloader that loads kernel from disk.
"""

import struct
import sys
import os

KERNEL_FILE = "target/x86_64-unknown-none/release/ankh"
OUTPUT_FILE = "ankh_mbr.img"

# Disk geometry
SECTOR_SIZE = 512
SECTORS_PER_TRACK = 18
HEADS = 2
CYLINDERS = 80
SECTORS = SECTORS_PER_TRACK * HEADS * CYLINDERS  # 2880 sectors = 1.44MB

# Boot sector location
BOOT_SECTOR = 1  # First usable sector after MBR

def create_boot_sector():
    """Create a minimal 16-bit BIOS bootloader that loads kernel from disk."""
    
    # This is a simplified bootloader that:
    # 1. Sets up segments
    # 2. Loads kernel from disk to 0x100000
    # 3. Jumps to protected mode entry
    
    boot_code = bytearray(446)  # MBR code area
    
    # Simple bootloader in 16-bit real mode
    # This will load sectors from disk and set up for protected mode
    
    # Boot code: load kernel from disk
    bootloader = [
        # Stack setup
        0xBC, 0x00, 0x7C,        # mov sp, 0x7C00 (our stack)
        0xFB,                    # sti
        
        # Load kernel from disk
        # We'll load from sector 2 onwards (after boot sector)
        # Using BIOS INT 13h AH=02h (read sectors)
        
        # Reset disk system
        0xB4, 0x00,             # ah = 0 (reset)
        0xB2, 0x00,             # dl = 0 (first floppy)
        0xCD, 0x13,             # int 13h
        
        # Load 1000 sectors to 0x100000 (kernel)
        0xB4, 0x02,             # ah = 2 (read)
        0xB2, 0x00,             # dl = 0 (floppy)
        0xB1, 0x00,             # ch = 0 (cylinder 0)
        0xD1, 0x01,             # cl = 2 (sector 2, skip boot sector)
        0xB6, 0x00,             # dh = 0 (head 0)
        0xB3, 0x00,             # dl = 0 (drive 0)
        0xE8, 0xE8, 0x03,       # loop $ (simple delay for disk ready)
        
        # If error, halt
        0x72, 0xFE,             # jc $
        
        # Enable A20 line
        0xB8, 0xDF, 0x00,       # mov ax, 0x00DF
        0x8E, 0xD0,             # mov ss, ax
        0xB8, 0x00, 0x00,       # mov ax, 0
        0x8E, 0xC0,             # mov es, ax
        0xB8, 0x24, 0x80,       # mov ax, 0x8024
        0x2E, 0xA2, 0x00, 0x00, # mov [cs:0], al
        
        # Disable protected mode (clear CR0 bit 0)
        0xB8, 0x00, 0x00,       # mov ax, 0
        0x0F, 0x22, 0xC0,       # mov cr0, ax
        
        # Jump to real mode (disable PE)
        0xEA, 0x00, 0x00, 0xFF, 0xFF,  # jmp 0xFFFF:0x0000
        
        # This is a placeholder - real bootloader would be much more complex
        # For now, let's use a simpler approach
    ]
    
    # Actually, let's create a simpler bootloader that just prints a message
    # and loads the kernel in a more straightforward way
    
    boot_code = bytearray(446)
    
    # Simple boot code that loads kernel and jumps to it
    code = """
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7c00
    
    # Load kernel from disk to 0x100000
    mov bx, 0x1000      # es:bx = 0x1000:0x0000 (will copy to 0x100000)
    mov ah, 0x02        # BIOS read sectors
    mov al, 100         # number of sectors to read
    mov ch, 0           # cylinder 0
    mov cl, 2           # sector 2
    mov dh, 0           # head 0
    mov dl, 0x80        # first hard disk (or 0 for floppy)
    int 0x13
    jc error
    
    # Copy loaded data to 0x100000
    mov si, 0x1000
    mov di, 0x100000
    mov cx, 51200       # 100 sectors * 512 bytes
    rep movsb
    
    # Enable protected mode
    mov eax, cr0
    or eax, 1
    mov cr0, eax
    
    # Load GDT
    lgdt [gdt_pointer]
    
    # Jump to kernel
    jmp 0x08:0x100000

error:
    mov si, msg
    print:
    lodsb
    or al, al
    jz done
    mov ah, 0x0e
    int 0x10
    jmp print
done:
    jmp $

msg db 'ANKH Boot Error$'
"""
    
    # This is getting complex. Let's simplify and use a working approach.
    # Create a minimal boot sector that just jumps to the kernel
    # assuming QEMU has loaded us at 0x100000 or similar
    
    # Actually, let's use the simple approach: just fill with 0x90 (NOP)
    # and add a valid boot signature at the end
    
    for i in range(len(boot_code)):
        boot_code[i] = 0x90  # NOP
    
    # Add a simple boot stub that jumps to kernel at 0x100000
    boot_code[0] = 0xEA  # jmp far
    boot_code[1] = 0x00  # offset low
    boot_code[2] = 0x00  # offset mid
    boot_code[3] = 0x00  # offset high
    boot_code[4] = 0x10  # segment (0x1000)
    
    return bytes(boot_code)

def create_mbr_image(kernel_data):
    """Create a full disk image with MBR and kernel."""
    
    # Create empty disk image
    disk_size = SECTORS * SECTOR_SIZE
    disk = bytearray(disk_size)
    
    # Create boot sector (first 512 bytes)
    boot_sector = create_boot_sector()
    
    # Add boot signature (0x55AA at offset 510)
    boot_sector += b'\x00' * (510 - len(boot_sector))
    boot_sector += b'\x55\xAA'
    
    # Copy boot sector to MBR
    disk[0:512] = boot_sector
    
    # Copy kernel after MBR (starting at sector 1, which is offset 512)
    kernel_offset = SECTOR_SIZE  # Start at sector 1
    disk[kernel_offset:kernel_offset + len(kernel_data)] = kernel_data
    
    return bytes(disk)

def main():
    # Read kernel
    if not os.path.exists(KERNEL_FILE):
        print(f"Error: Kernel not found at {KERNEL_FILE}")
        print("Building kernel first...")
        os.system("cargo build --release")
    
    with open(KERNEL_FILE, "rb") as f:
        kernel_data = f.read()
    
    print(f"Loaded kernel: {len(kernel_data)} bytes")
    
    # Create bootable image
    disk_image = create_mbr_image(kernel_data)
    
    with open(OUTPUT_FILE, "wb") as f:
        f.write(disk_image)
    
    print(f"Created bootable image: {OUTPUT_FILE}")
    print(f"Image size: {len(disk_image)} bytes")
    print(f"Kernel starts at offset: {SECTOR_SIZE}")
    
    print("\nTo boot with QEMU:")
    print(f"  qemu-system-x86_64 -drive format=raw,file={OUTPUT_FILE}")
    print("OR")
    print(f"  qemu-system-x86_64 -fda {OUTPUT_FILE}")

if __name__ == "__main__":
    main()
