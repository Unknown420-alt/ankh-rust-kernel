#!/usr/bin/env python3
"""
Create a bootable ISO image for ANKH Kernel.
Uses QEMU's cdrom capability with GRUB.
"""

import os
import struct
import sys

def create_iso():
    # Copy kernel to iso/boot/
    kernel_src = 'E:/kerneltest1/kernel.bin'
    kernel_dst = 'E:/kerneltest1/iso_build/boot/ankh'
    
    # Create directory structure
    os.makedirs('E:/kerneltest1/iso_build/boot/grub', exist_ok=True)
    os.makedirs('E:/kerneltest1/iso_build/boot', exist_ok=True)
    
    # Copy kernel
    with open(kernel_src, 'rb') as f:
        kernel_data = f.read()
    with open(kernel_dst, 'wb') as f:
        f.write(kernel_data)
    print(f"Copied kernel to {kernel_dst}")
    
    # Create GRUB config
    grub_cfg = """set timeout=0
menuentry "ANKH Kernel" {
    multiboot2 /boot/ankh
    boot
}
"""
    with open('E:/kerneltest1/iso_build/boot/grub/grub.cfg', 'w') as f:
        f.write(grub_cfg)
    print("Created GRUB config")

    # Create a simple ISO with the boot sector
    # We'll create a hybrid ISO that works as both CD-ROM and hard disk
    
    # For now, let's create a simple raw disk image with the kernel
    # that can be booted via GRUB
    
    # Create a small disk image with MBR
    disk_size = 10 * 1024 * 1024  # 10 MB
    disk = bytearray(disk_size)
    
    # MBR partition table (starting at offset 446)
    # Partition 1: start at sector 1, size = rest of disk, bootable
    partition_start = 2048  # 1 MB in
    partition_sectors = (disk_size // 512) - partition_start
    
    # Partition entry 1
    disk[446:447] = bytes([0x80])  # Bootable
    disk[447:448] = bytes([0xFE])  # Head (CHS)
    disk[448:449] = bytes([0xFF])  # Sector (CHS)  
    disk[449:450] = bytes([0xFF])  # Cylinder (CHS)
    disk[450:451] = bytes([0x00])  # File system type (0x00 = none)
    disk[451:452] = bytes([0xFF])  # End head
    disk[452:453] = bytes([0xFE])  # End sector
    disk[453:454] = bytes([0xFF])  # End cylinder
    # Partition start (LBA)
    disk[454:458] = struct.pack('<I', partition_start)
    # Partition size (in sectors)
    disk[458:462] = struct.pack('<I', partition_sectors)
    
    # Boot signature
    disk[510:512] = b'\x55\xAA'
    
    # Now we need to write a bootloader to the MBR
    # For simplicity, let's use a simple boot sector that chainloads
    
    # Write disk image
    with open('E:/kerneltest1/ankh_hdd.img', 'wb') as f:
        f.write(disk)
    
    print(f"Created disk image: ankh_hdd.img ({disk_size} bytes)")

def create_iso_image():
    """Try to create ISO using mkisofs or similar"""
    import subprocess
    
    # Try to find a tool to create ISO
    tools = ['mkisofs', 'genisoimage', 'xorriso']
    tool = None
    
    for t in tools:
        try:
            result = subprocess.run([t, '--version'], capture_output=True, timeout=5)
            if result.returncode == 0:
                tool = t
                break
        except:
            pass
    
    if not tool:
        print("No ISO creation tool found")
        return False
    
    # Create ISO
    cmd = [
        tool,
        '-boot-load-size', '4',
        '-boot-info-table',
        '-R',
        '-J',
        '-o', 'E:/kerneltest1/ankh.iso',
        'E:/kerneltest1/iso_build'
    ]
    
    try:
        subprocess.run(cmd, check=True, timeout=30)
        print("Created ISO: ankh.iso")
        return True
    except Exception as e:
        print(f"Failed to create ISO: {e}")
        return False

if __name__ == '__main__':
    create_iso()
    create_iso_image()
