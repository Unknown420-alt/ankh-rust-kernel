#!/usr/bin/env python3
"""
Create a minimal PVH kernel that QEMU can boot.
This creates a proper ELF with PVH note at the exact location QEMU expects.
"""

import struct
import os

OUTPUT_FILE = "ankh_pvh.bin"

# ELF constants
ELF_MAGIC = b'\x7fELF'
ELF_CLASS_64 = 2
ELF_DATA_LITTLE = 1
ELF_TYPE_EXEC = 2
ELF_MACHINE_X86_64 = 0x3e

# PVH note constants
NT_X86_X86_64 = 0x200  # NT_X86_X86_64

def create_elf_with_pvh():
    """Create a minimal ELF with proper PVH note."""
    
    # Create a simple kernel that just halts
    # This is a minimal x86_64 code that will run
    kernel_code = bytes([
        # Simple halt loop
        0xF4,  # hlt
        0xEB, 0xFE,  # jmp $ (infinite loop)
    ])
    
    # Pad kernel to a reasonable size (64KB)
    kernel_code = kernel_code + b'\x00' * (65536 - len(kernel_code))
    
    # ELF Header (64 bytes)
    e_ident = bytearray(16)
    e_ident[0:4] = ELF_MAGIC
    e_ident[4] = ELF_CLASS_64
    e_ident[5] = ELF_DATA_LITTLE
    e_ident[6] = 1  # ELF version
    e_ident[7:16] = b'\x00' * 9  # padding
    
    # ELF Header fields
    e_type = ELF_TYPE_EXEC
    e_machine = ELF_MACHINE_X86_64
    e_version = 1
    
    # Entry point - will be at 0x100000 + code offset
    entry_point = 0x100000 + 64 + 56  # After ELF header + program header
    
    # Program header offset
    e_phoff = 64  # Right after ELF header
    
    # Section header offset (not used for executable)
    e_shoff = 0
    
    # Flags
    e_flags = 0
    
    # ELF header size
    e_ehsize = 64
    
    # Program header size
    e_phentsize = 56
    
    # Number of program headers
    e_phnum = 1
    
    # Section header size
    e_shentsize = 0
    
    # Number of section headers
    e_shnum = 0
    
    # Build ELF header (format: 16sHHIQQQIHHHHH)
    elf_header = struct.pack('<16sHHIQQQIHHHHH',
        bytes(e_ident),
        e_type,
        e_machine,
        e_version,
        entry_point,
        e_phoff,
        e_shoff,
        e_flags,
        e_ehsize,
        e_phentsize,
        e_phnum,
        e_shentsize,
        e_shnum
    )
    
    # Program header (PT_NOTE for PVH)
    # This tells QEMU where to find the PVH note
    p_type = 4  # PT_NOTE
    p_flags = 4  # PF_R (readable)
    p_offset = 0x80  # File offset to note
    p_vaddr = 0x80  # Virtual address
    p_paddr = 0x80  # Physical address
    p_filesz = 32  # Size of note (5+3 padding + 16 + 8 = 32)
    p_memsz = 32
    p_align = 4
    
    program_header = struct.pack('<IIQQQQQQ',
        p_type,
        p_flags,
        p_offset,
        p_vaddr,
        p_paddr,
        p_filesz,
        p_memsz,
        p_align
    )
    
    # PVH ELF Note at offset 0x80
    namesz = 5  # "Linux"
    descsz = 16  # entry (8 bytes) + flags (8 bytes)
    note_type = NT_X86_X86_64
    name = b'Linux\x00'  # Null-padded to 8 bytes
    
    # Entry address where kernel should be loaded
    pvh_entry = 0x100000
    pvh_flags = 0
    
    pvh_note = struct.pack('<III8sQQ',
        namesz,
        descsz,
        note_type,
        name,
        pvh_entry,
        pvh_flags
    )
    
    # Pad to 0x80
    padding_to_note = b'\x00' * (0x80 - len(elf_header) - len(program_header))
    
    # Build final kernel
    kernel = elf_header + program_header + padding_to_note + pvh_note + kernel_code
    
    return kernel

def main():
    kernel = create_elf_with_pvh()
    
    with open(OUTPUT_FILE, 'wb') as f:
        f.write(kernel)
    
    print(f"Created PVH kernel: {OUTPUT_FILE}")
    print(f"Size: {len(kernel)} bytes")
    
    # Verify
    with open(OUTPUT_FILE, 'rb') as f:
        data = f.read(256)
    
    print("\nFirst 256 bytes:")
    for i in range(0, min(256, len(data)), 16):
        hex_str = ' '.join(f'{b:02x}' for b in data[i:i+16])
        ascii_str = ''.join(chr(b) if 32 <= b < 127 else '.' for b in data[i:i+16])
        print(f'{i:04x}: {hex_str}  {ascii_str}')
    
    print("\n--- PVH Note at 0x80 ---")
    note = data[0x80:0xA0]
    print(f"namesz: {struct.unpack('<I', note[0:4])[0]}")
    print(f"descsz: {struct.unpack('<I', note[4:8])[0]}")
    print(f"type:   {struct.unpack('<I', note[8:12])[0]}")
    print(f"name:   {note[12:20]}")
    print(f"entry:  {struct.unpack('<Q', note[20:28])[0]:#x}")
    print(f"flags:  {struct.unpack('<Q', note[28:36])[0]:#x}")
    
    print("\nTo test:")
    print(f"  qemu-system-x86_64 -kernel {OUTPUT_FILE}")

if __name__ == "__main__":
    main()
