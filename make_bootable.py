#!/usr/bin/env python3
"""
Create a bootable ANKH kernel image with 32-bit -> 64-bit long mode switcher.
This creates a minimal boot sector that:
1. Sets up basic environment
2. Switches to long mode (64-bit)
3. Jumps to the kernel
"""

import struct
import sys

# Minimal 16-bit real mode boot sector that switches to Long Mode
# This boot sector will:
# 1. Set up simple GDT
# 2. Enable PAE paging
# 3. Enable Long Mode
# 4. Jump to 64-bit kernel

BOOT_SECTOR = bytes([
    # --- 16-bit real mode code ---
    0xFA,               # cli - disable interrupts
    0xB8, 0x00, 0x00,   # mov ax, 0
    0x8E, 0xD0,         # mov ss, ax
    0xB8, 0x00, 0x00,   # mov ax, 0x9000
    0x8E, 0xC0,         # mov es, ax
    0xB8, 0x00, 0x00,   # mov ax, 0x8000
    0x8E, 0xD8,         # mov ds, ax
    
    # Load GDT (will be at 0x8000)
    0x0F, 0x01, 0x16, 0x00, 0x00,  # lgdt [GDT_pointer]
    
    # Enable PAE (CR4 bit 5)
    0x0F, 0x20, 0xE0,   # mov eax, cr4
    0x66, 0xB8, 0x20, 0x00, 0x00, 0x00,  # mov eax, 0x20 (PAE)
    0x0F, 0x22, 0xE0,   # mov cr4, eax
    
    # Set up page table (at 0x90000 - right after our GDT)
    # PML4 at 0x90000
    0x66, 0xB8, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x00,  # mov rax, 0x90003
    0x66, 0xA3, 0x00, 0x00, 0x09, 0x00,  # mov [0x90000], rax
    
    # PDPT at 0x91000 (pointing to same 2MB identity mapping)
    0x66, 0xB8, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x00,  # mov rax, 0x91003
    0x66, 0xA3, 0x00, 0x00, 0x09, 0x00,  # mov [0x90008], rax
    
    # PD at 0x92000 (2MB page, present+write+execute)
    0x66, 0xB8, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00,  # mov rax, 0x800003 (2MB page, present+write)
    0x66, 0xA3, 0x00, 0x00, 0x09, 0x00,  # mov [0x91000], rax
    
    # Enable paging (CR3 = PML4)
    0x0F, 0x22, 0xD8,   # mov cr3, eax  (actually we need to load PML4 address)
    
    # Actually let's do it properly
    # mov eax, 0x90000; mov cr3, eax
    0x66, 0xB8, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x00,  # mov rax, 0x90000
    0x0F, 0x22, 0xD8,   # mov cr3, rax
    
    # Enable Long Mode (EFER MSR 0xC0000080)
    0x0F, 0x32,          # rdmsr
    0x66, 0xB8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,  # mov rax, 0x100 (LME bit)
    0x0F, 0x30,          # wrmsr
    
    # Enable paging (CR0 bit 31)
    0x0F, 0x20, 0xC0,   # mov rax, cr0
    0x66, 0xB8, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,  # mov rax, 0x80000000 (PG bit)
    0x0F, 0x22, 0xC0,   # mov cr0, rax
    
    # Jump to enable IA32e mode
    0x66, 0xEA, 0x20, 0x00, 0x08, 0x00,  # jmp 0x08:0x20 (will be after we load GDT)
    
    # GDT will be placed here
])

def create_boot_sector(kernel_entry):
    """Create a boot sector that sets up long mode and jumps to kernel."""
    
    # Build GDT
    gdt = bytearray()
    
    # Null descriptor
    gdt.extend(struct.pack('<Q', 0))
    
    # Code segment (0x08) - 64-bit code
    # Base=0, Limit=FFFFF, Type=Code, DPL=0, P=1
    # 0x00CF9B000000FFFF for 64-bit
    gdt.extend(struct.pack('<Q', 0x0020980000000000))  # Code segment
    
    # Data segment (0x10)
    # 0x00CF93000000FFFF
    gdt.extend(struct.pack('<Q', 0x00CF93000000FFFF))  # Data segment
    
    # GDT descriptor
    gdt_desc = struct.pack('<HH', len(gdt), 0x9000)  # Limit, Base
    
    # Full boot sector with GDT
    boot = bytearray(512)
    
    # Simple 32-bit boot code
    code = bytes([
        0xFA,                           # cli
        0xB8, 0x00, 0x90,               # mov ax, 0x9000
        0x8E, 0xD0,                     # mov ss, ax
        0xBC, 0x00, 0xF0,               # mov esp, 0xF000
        0xB8, 0x00, 0x80,               # mov ax, 0x8000
        0x8E, 0xC0,                     # mov es, ax  
        0x8E, 0xD8,                     # mov ds, ax
        
        # LGDT
        0x0F, 0x01, 0x16, 0x00, 0x00,   # lgdt [GDT_desc]
        
        # CR4.PAE
        0x0F, 0x20, 0xE0,               # mov eax, cr4
        0x0D, 0x20, 0x00, 0x00, 0x00,   # or eax, 0x20
        0x0F, 0x22, 0xE0,               # mov cr4, eax
        
        # Build page tables at 0x90000
        # PML4 at 0x90000 -> PDPT at 0x91000
        0xB8, 0x00, 0x00, 0x91, 0x00,   # mov eax, 0x91003
        0xA3, 0x00, 0x00, 0x90, 0x00,   # mov [0x90000], eax
        
        # PDPT at 0x91000 -> PD at 0x92000
        0xB8, 0x00, 0x00, 0x92, 0x00,   # mov eax, 0x92003  
        0xA3, 0x08, 0x00, 0x90, 0x00,   # mov [0x90008], eax
        
        # PD at 0x92000 -> 2MB identity page at 0x0
        0xB8, 0x00, 0x00, 0x80, 0x03,   # mov eax, 0x80000003
        0xA3, 0x00, 0x00, 0x92, 0x00,   # mov [0x92000], eax
        
        # CR3 = PML4
        0xB8, 0x00, 0x00, 0x90, 0x00,   # mov eax, 0x90000
        0x0F, 0x22, 0xD8,               # mov cr3, eax
        
        # EFER.LME = 1
        0xB8, 0xC0, 0x00, 0x80, 0x00,   # mov eax, 0x800000
        0x0F, 0x38, 0x30, 0xD8,         # rdmsr
        0x0D, 0x00, 0x01, 0x00, 0x00,   # or eax, 0x100
        0x0F, 0x38, 0x31, 0xD8,         # wrmsr
        
        # CR0.PG = 1
        0x0F, 0x20, 0xC0,               # mov eax, cr0
        0x0D, 0x00, 0x00, 0x00, 0x80,   # or eax, 0x80000000
        0x0F, 0x22, 0xC0,               # mov cr0, eax
        
        # Far jump to 64-bit mode
        0x66, 0xEA, 0x10, 0x00, 0x00, 0x08,  # jmp 0x08:0x10
    ])
    
    boot[0:len(code)] = code
    
    # GDT at offset 0x50 (after our code)
    gdt_offset = 0x50
    
    # Null descriptor
    boot[gdt_offset:gdt_offset+8] = struct.pack('<Q', 0)
    
    # Code segment (0x08) - 64-bit
    boot[gdt_offset+8:gdt_offset+16] = struct.pack('<Q', 0x0020980000000000)
    
    # Data segment (0x10)
    boot[gdt_offset+16:gdt_offset+24] = struct.pack('<Q', 0x00CF93000000FFFF)
    
    # GDT descriptor at offset 0x40 (part of our code area)
    boot[0x40:0x46] = struct.pack('<HH', 24, gdt_offset)
    
    # Boot signature
    boot[510:512] = b'\x55\xAA'
    
    return boot

def create_efi_stub(kernel_data, kernel_entry):
    """Create a simple EFI-like stub that jumps to kernel."""
    # This is a placeholder - real EFI stub would be more complex
    pass

def main():
    if len(sys.argv) < 3:
        print("Usage: make_bootable.py <kernel> <output> [entry_point]")
        print("  If no entry_point given, tries to extract from ELF")
        sys.exit(1)
    
    kernel_file = sys.argv[1]
    output_file = sys.argv[2]
    
    # Read kernel
    with open(kernel_file, 'rb') as f:
        kernel = f.read()
    
    # Check ELF header
    if kernel[:4] != b'\x7fELF':
        print(f"Error: {kernel_file} is not an ELF file")
        sys.exit(1)
    
    elf_class = kernel[4]
    if elf_class != 2:
        print(f"Error: Only 64-bit ELF supported")
        sys.exit(1)
    
    # Get entry point
    entry = struct.unpack('<Q', kernel[24:32])[0]
    print(f"Kernel entry point: 0x{entry:016x}")
    
    # Create boot sector
    boot_sector = create_boot_sector(entry)
    
    # Write output: boot sector + kernel
    # But we need to also copy the kernel to a loadable location
    
    # For simplicity, create a raw image that QEMU can load
    # We'll place kernel at 1MB (0x100000)
    with open(output_file, 'wb') as f:
        # Write boot sector
        f.write(boot_sector)
        
        # Write zeros up to 1MB
        f.write(b'\x00' * (0x100000 - 512))
        
        # Write kernel at 1MB
        f.write(kernel)
    
    print(f"Bootable image created: {output_file}")
    print(f"  Boot sector: 512 bytes")
    print(f"  Kernel loaded at: 0x100000")
    print(f"  Kernel entry: 0x{entry + 0x100000:016x}")
    print(f"  Total size: {0x100000 + len(kernel)} bytes")

if __name__ == '__main__':
    main()
