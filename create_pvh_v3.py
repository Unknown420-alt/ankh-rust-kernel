#!/usr/bin/env python3
"""
Create a proper PVH kernel that QEMU can boot.
"""

import struct

OUTPUT_FILE = "ankh_pvh3.bin"

# ELF constants
ELF_MAGIC = b'\x7fELF'
ELF_CLASS_64 = 2
ELF_DATA_LITTLE = 1
ELF_TYPE_EXEC = 2
ELF_MACHINE_X86_64 = 0x3e

# Program header types
PT_LOAD = 1
PT_NOTE = 4

# PF flags
PF_X = 1
PF_W = 2
PF_R = 4

# PVH note type  
NT_X86_X86_64 = 0x200

def create_proper_pvh_kernel():
    """Create a proper ELF with PVH note that QEMU can load."""
    
    # Minimal kernel code - halt loop at entry point
    code = bytes([0xF4, 0xEB, 0xFE])  # hlt; jmp $
    
    # Pad code to 4KB
    code = code + b'\x90' * (0x1000 - len(code))
    
    # Virtual addresses
    code_vaddr = 0x100000
    code_offset = 0x1000  # File offset where code starts
    
    # ELF e_ident (16 bytes)
    e_ident = bytearray(16)
    e_ident[0:4] = ELF_MAGIC
    e_ident[4] = ELF_CLASS_64
    e_ident[5] = ELF_DATA_LITTLE
    e_ident[6] = 1
    
    # ELF Header values
    e_type = ELF_TYPE_EXEC
    e_machine = ELF_MACHINE_X86_64
    e_version = 1
    e_entry = code_vaddr  # Entry point at start of code
    e_phoff = 64
    e_shoff = 0
    e_flags = 0
    e_ehsize = 64
    e_phentsize = 56
    e_phnum = 2
    e_shentsize = 0
    e_shnum = 0
    
    # Pack ELF header
    elf_header = struct.pack('<HHIQQQIHHHHH',
        e_type, e_machine, e_version,
        e_entry, e_phoff, e_shoff, e_flags,
        e_ehsize, e_phentsize, e_phnum, e_shentsize, e_shnum
    )
    elf_header = bytes(e_ident) + elf_header
    
    # Program Header 1: PT_LOAD for code
    ph1 = struct.pack('<IIQQQQQQ',
        PT_LOAD, PF_R | PF_X,
        code_offset, code_vaddr, code_vaddr,
        len(code), len(code), 0x1000
    )
    
    # Program Header 2: PT_NOTE for PVH
    ph2 = struct.pack('<IIQQQQQQ',
        PT_NOTE, PF_R,
        0x80, 0x80, 0x80, 32, 32, 4
    )
    
    # PVH Note at offset 0x80
    pvh_note = struct.pack('<III8sQQ',
        5, 16, NT_X86_X86_64,
        b'Linux\x00',
        code_vaddr, 0
    )
    
    # Pad
    header_size = 64 + 56 + 56
    padding = b'\x00' * (0x80 - header_size)
    padding2 = b'\x00' * (code_offset - 0x80 - 32)
    
    kernel = elf_header + ph1 + ph2 + padding + pvh_note + padding2 + code
    
    return kernel

def main():
    kernel = create_proper_pvh_kernel()
    
    with open(OUTPUT_FILE, 'wb') as f:
        f.write(kernel)
    
    print(f"Created PVH kernel: {OUTPUT_FILE}")
    print(f"Size: {len(kernel)} bytes ({len(kernel)/1024:.1f} KB)")
    
    with open(OUTPUT_FILE, 'rb') as f:
        data = f.read(512)
    
    print("\n=== ELF Header ===")
    print(f"Magic: {data[0:4]}")
    print(f"Entry: {struct.unpack('<Q', data[24:32])[0]:#x}")
    print(f"Program headers: {struct.unpack('<H', data[54:56])[0]}")
    
    print("\n=== Program Headers ===")
    for i in range(2):
        offset = 64 + i * 56
        p_type = struct.unpack('<I', data[offset:offset+4])[0]
        p_flags = struct.unpack('<I', data[offset+4:offset+8])[0]
        p_offset = struct.unpack('<Q', data[offset+8:offset+16])[0]
        p_vaddr = struct.unpack('<Q', data[offset+16:offset+24])[0]
        p_filesz = struct.unpack('<Q', data[offset+32:offset+40])[0]
        print(f"PH{i}: type={p_type}, offset={p_offset:#x}, vaddr={p_vaddr:#x}")
    
    print("\n=== PVH Note at 0x80 ===")
    note = data[0x80:0xA0]
    namesz = struct.unpack('<I', note[0:4])[0]
    descsz = struct.unpack('<I', note[4:8])[0]
    note_type = struct.unpack('<I', note[8:12])[0]
    name = note[12:20]
    entry = struct.unpack('<Q', note[20:28])[0]
    print(f"namesz={namesz}, descsz={descsz}, type={note_type:#x}")
    print(f"name={name}, entry={entry:#x}")

if __name__ == "__main__":
    main()
