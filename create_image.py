#!/usr/bin/env python3
"""Create ANKH Bootable Disk Image"""

import struct
import sys
import os

def create_image(kernel_bin, output_img, output_iso=None):
    print(f"Creating ANKH Bootable Image...")
    
    # Read kernel
    with open(kernel_bin, 'rb') as f:
        kernel = f.read()
    print(f"Kernel size: {len(kernel)} bytes")
    
    # Create 1.44MB floppy image
    floppy_size = 1474560
    img = bytearray(floppy_size)
    
    # Build boot sector (512 bytes)
    boot = bytearray(512)
    
    # Boot code (real mode)
    boot_code = [
        0xFA,                           # cli
        0xB8, 0x00, 0x00,             # mov ax, 0
        0x8E, 0xD0,                     # mov ss, ax
        0xBC, 0x00, 0x7C,               # mov sp, 0x7C00
        0xB8, 0x00, 0x00,               # mov ax, 0
        0x8E, 0xD8,                     # mov ds, ax
        0x8E, 0xC0,                     # mov es, ax
        # Enable A20
        0xE4, 0x92,                    # in al, 0x92
        0x0C, 0x01,                    # or al, 1
        0xE6, 0x92,                    # out 0x92, al
        # Load GDT
        0x66, 0x0F, 0x01, 0x16,        # lgdt [rel]
        0x30, 0x7C,                    # offset 0x7C30
        # Enable protected mode
        0x0F, 0x20, 0xC0,              # mov eax, cr0
        0x66, 0x0C, 0x01,               # or eax, 1
        0x0F, 0x22, 0xC0,              # mov cr0, eax
        # Far jump to 32-bit
        0xEA, 0x10, 0x00, 0x08, 0x00, # jmp 0x08:0x10
    ]
    
    # Copy boot code
    for i, b in enumerate(boot_code):
        if i < len(boot):
            boot[i] = b
    
    # GDT at offset 0x7C30
    gdt_offset = 0x7C30 - 0x7C00
    gdt = [
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,  # null
        0xFF, 0xFF, 0x00, 0x00, 0x00, 0x9A, 0xCF, 0x00,  # code
        0xFF, 0xFF, 0x00, 0x00, 0x00, 0x92, 0xCF, 0x00,  # data
    ]
    
    for i, b in enumerate(gdt):
        boot[gdt_offset + i] = b
    
    # GDT descriptor at offset 0x7C20
    gdt_desc_offset = 0x7C20 - 0x7C00
    boot[gdt_desc_offset:gdt_desc_offset + 6] = [0x17, 0x00, 0x30, 0x7C, 0x00, 0x00]
    
    # 32-bit mode code at offset 0x7C40
    mode32_offset = 0x7C40 - 0x7C00
    mode32 = [
        0x66, 0xB8, 0x10, 0x00,     # mov ax, 0x10
        0x66, 0x8E, 0xD8,             # mov ds, ax
        0x66, 0x8E, 0xC0,             # mov es, ax
        0x66, 0x8E, 0xE0,             # mov fs, ax
        0x66, 0x8E, 0xE8,             # mov gs, ax
        0x66, 0x8E, 0xD0,             # mov ss, ax
        0x66, 0xBC, 0x00, 0x00,        # mov esp, 0x100000 (high dword)
        0x00, 0x10, 0x00, 0x00,
        0x66, 0xB8, 0x00, 0x00,        # mov eax, 0x100000 (high dword)
        0x00, 0x10, 0x00, 0x00,
        0x66, 0xFF, 0xE0,             # jmp eax
    ]
    
    for i, b in enumerate(mode32):
        boot[mode32_offset + i] = b
    
    # Boot signature
    boot[510] = 0x55
    boot[511] = 0xAA
    
    # Copy boot sector
    img[:512] = boot
    
    # Copy kernel at 1MB
    kernel_offset = 0x100000
    img[kernel_offset:kernel_offset + len(kernel)] = kernel
    
    # Write image
    with open(output_img, 'wb') as f:
        f.write(img)
    print(f"Created: {output_img}")
    
    # Create ISO if requested
    if output_iso:
        try:
            import subprocess
            os.makedirs('iso_build/boot', exist_ok=True)
            with open('iso_build/boot/ankh.img', 'wb') as f:
                f.write(img)
            with open('iso_build/boot/grub/grub.cfg', 'w') as f:
                f.write("""set timeout=0
menuentry "ANKH OS" {
    multiboot /boot/ankh.img
    boot
}
""")
            result = subprocess.run(['mkisofs', '-b', 'boot/ankh.img', '-no-emul-boot', 
                                    '-o', output_iso, 'iso_build'], 
                                   capture_output=True, text=True)
            if result.returncode == 0:
                print(f"Created: {output_iso}")
        except Exception as e:
            print(f"ISO creation skipped: {e}")
    
    print("\n=== BUILD COMPLETE ===")
    print(f"Bootable image: {output_img}")
    if os.path.exists(output_iso) if output_iso else False:
        print(f"ISO image: {output_iso}")
    print("\nTo test with QEMU:")
    print(f"  qemu-system-x86_64 -drive format=raw,file={output_img}")

if __name__ == '__main__':
    kernel = 'target/x86_64-unknown-none/release/ankh'
    if len(sys.argv) > 1:
        kernel = sys.argv[1]
    
    create_image(kernel, 'target/ankh.img', 'target/ankh.iso')
