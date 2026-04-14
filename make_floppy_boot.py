#!/usr/bin/env python3
"""
Create a bootable ISO with simple bootloader that jumps to kernel
"""
import struct
import os

KERNEL_FILE = "target/x86_64-unknown-none/release/ankh"
OUTPUT_ISO = "ankh_boot.iso"

# Simple boot sector (boot.S equivalent in binary)
# This boots from floppy/ISO, loads kernel from second sector, jumps to it
BOOT_SECTOR = bytes([
    # Boot sector starts at 0x7c00
    # Simple bootloader that loads kernel from disk
    0xfa,                           # cli
    0x31, 0xc0,                    # xor ax, ax
    0x8e, 0xd0,                    # mov ss, ax
    0xbc, 0x00, 0x7c,             # mov sp, 0x7c00
    0x31, 0xc0,                    # xor ax, ax  
    0x8e, 0xd8,                    # mov ds, ax
    0x8e, 0xc0,                    # mov es, ax
    0x8e, 0xd0,                    # mov ss, ax
    
    # Load kernel from disk (second sector = sector 2) to 0x100000
    0xb8, 0x00, 0x10,             # mov ax, 0x1000 (segment)
    0x8e, 0xd8,                    # mov ds, ax
    0xbe, 0x00, 0x00,             # mov si, 0 (buffer offset)
    
    # BIOS int 13h AH=02h: Read sectors from disk
    # AL = number of sectors to read
    # CH = cylinder
    # CL = sector (1-63)
    # DH = head
    # DL = drive number (0x80 = first HDD)
    # ES:BX = buffer address
    
    # Read 2 sectors to 0x100000
    0xb8, 0x00, 0x00,             # mov ax, 0 (sector count low)
    0xb8, 0x02, 0x00,             # mov ax, 0x0002 (sector count = 2)
    0xb5, 0x00,                   # mov ch, 0 (cylinder 0)
    0xb6, 0x01,                   # mov dh, 0 (head 0)
    0xb2, 0x80,                   # mov dl, 0x80 (first HDD)
    0xb4, 0x02,                   # mov ah, 0x02 (read sectors)
    0x31, 0xdb,                   # xor bx, bx
    0x8e, 0xc3,                   # mov es, bx
    0xb8, 0x00, 0x00,             # mov ax, 0x1000
    0x8e, 0xd8,                   # mov ds, ax
    0xcd, 0x13,                   # int 0x13
    0x73, 0x05,                   # jnc ok
    0xf4,                          # hlt
    
    # Jump to kernel at 0x100000
    0x66, 0xea, 0x00, 0x00, 0x10, 0x00,  # jmp 0x100000
    
    # Boot signature
    0x55, 0xaa,
    
    # Pad to 512 bytes
] + [0] * (510 - len([0xfa, 0x31, 0xc0, 0x8e, 0xd0, 0xbc, 0x00, 0x7c, 0x31, 0xc0, 
    0x8e, 0xd8, 0x8e, 0xc0, 0x8e, 0xd0, 0xb8, 0x00, 0x10, 0x8e, 0xd8, 0xbe, 0x00, 0x00,
    0xb8, 0x00, 0x00, 0xb8, 0x02, 0x00, 0xb5, 0x00, 0xb6, 0x01, 0xb2, 0x80, 0xb4, 0x02,
    0x31, 0xdb, 0x8e, 0xc3, 0xb8, 0x00, 0x00, 0x8e, 0xd8, 0xcd, 0x13, 0x73, 0x05, 0xf4,
    0x66, 0xea, 0x00, 0x00, 0x10, 0x00, 0x55, 0xaa])))

# Actually build a proper boot sector
boot_sector = bytearray(512)

# Boot code
boot_code = bytes([
    0xfa,           # cli
    0x31, 0xc0,     # xor ax, ax
    0x8e, 0xd0,     # mov ss, ax
    0xbc, 0x00, 0x7c,  # mov sp, 0x7c00
    0x31, 0xc0,     # xor ax, ax  
    0x8e, 0xd8,     # mov ds, ax
    0x8e, 0xc0,     # mov es, ax
    
    # Load kernel from disk to 0x100000
    # BIOS int 13h AH=02h: Read sectors from disk
    0xb8, 0x00, 0x10, # mov ax, 0x1000
    0x8e, 0xd8,       # mov ds, ax
    0x31, 0xff,       # xor di, di (destination = 0)
    
    0xb8, 0x10, 0x00, # ax = number of sectors (16)
    0xb5, 0x00,       # ch = cylinder (0)
    0xb6, 0x00,       # dh = head (0)
    0xb2, 0x80,       # dl = first HDD
    0xb4, 0x02,       # ah = read sectors
    0x31, 0xdb,       # xor bx, bx (destination offset)
    0xcd, 0x13,       # int 13h
    0x72, 0xfe,       # jc (loop on error)
    
    # Jump to kernel at 0x100000
    0x66, 0xea, 0x00, 0x00, 0x10, 0x00,  # jmp 0x100000
])

boot_sector[0:len(boot_code)] = boot_code
boot_sector[510] = 0x55
boot_sector[511] = 0xaa

# Read kernel if exists
kernel_data = b''
if os.path.exists(KERNEL_FILE):
    with open(KERNEL_FILE, 'rb') as f:
        kernel_data = f.read()
    print(f"Loaded kernel: {len(kernel_data)} bytes")
else:
    print(f"Kernel not found at {KERNEL_FILE}, creating minimal kernel")

# Create minimal kernel if none exists
if not kernel_data:
    # Create simple kernel that halts
    kernel_data = bytes([0xf4, 0xeb, 0xfe]) * 100  # halt loop
    kernel_data = kernel_data[:8192]

# Pad kernel to multiple of 512
if len(kernel_data) % 512 != 0:
    kernel_data += b'\x00' * (512 - (len(kernel_data) % 512))

# Create floppy image (1.44MB)
floppy_size = 1474560
image = bytearray(floppy_size)

# Write boot sector
image[0:512] = boot_sector

# Write kernel starting at sector 2 (offset 512*2 = 1024)
kernel_offset = 1024
image[kernel_offset:kernel_offset + len(kernel_data)] = kernel_data

# Write to file
with open(OUTPUT_ISO, 'wb') as f:
    f.write(image)

print(f"Created {OUTPUT_ISO}: {len(image)} bytes")
print(f"Boot sector at 0, kernel at {kernel_offset}")

# Try to run with QEMU
print("\nTrying QEMU with floppy image...")
os.system(f'"C:/Program Files/QEMU/qemu-system-x86_64.exe" -fda {OUTPUT_ISO} -nographic -no-reboot 2>&1 | head -20')
