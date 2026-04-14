#!/usr/bin/env python3
"""
Create a proper PVH kernel that QEMU can boot.
Based on analysis of what QEMU expects.
"""

import struct

OUTPUT_FILE = "ankh_pvh2.bin"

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
    
    # Minimal kernel code - halt loop
    code = bytearray([0xF4, 0xEB, 0xFE])  # hlt; jmp $
    
    # We'll put the code at virtual address 0x100000
    code_vaddr = 0x100000
    code_offset = 0x1000  # File offset where code starts
    
    # Pad code to 4KB
    code = code + b'\x90' * (0x1000 - len(code))
    
    # ELF e_ident
    e_ident = bytearray(16)
    e_ident[0:4] = ELF_MAGIC
    e_ident[4] = ELF_CLASS_64
    e_ident[5] = ELF_DATA_LITTLE
    e_ident[6] = 1
    
    # ELF Header
    # We'll have 3 program headers: PT_LOAD for code, PT_LOAD for data, PT_NOTE
    e_type = ELF_TYPE_EXEC
    e_machine = ELF_MACHINE_X86_64
    e_version = 1
    e_entry = code_vaddr  # Entry point at start of code
    e_phoff = 64  # Program headers start after ELF header
    e_shoff = 0
    e_flags = 0
    e_ehsize = 64
    e_phentsize = 56
    e_phnum = 3  # 3 program headers
    e_shentsize = 0
    e_shnum = 0
    
    elf_header = struct.pack('<16sHHIQQQIHHHHH',
        bytes(e_ident), e_type, e_machine, e_version,
        e_entry, e_phoff, e_shoff, e_flags,
        e_ehsize, e_phentsize, e_phnum, e_shentsize, e_shnum
    )
    
    # Build program headers
    ph_offset = 64  # After ELF header
    
    # Program Header 1: PT_LOAD for code (at 0x100000)
    ph1 = struct.pack('<IIQQQQQQ',
        PT_LOAD,  # p_type
        PF_R | PF_X,  # p_flags (readable, executable)
        code_offset,  # p_offset
        code_vaddr,  # p_vaddr
        code_vaddr,  # p_paddr
        len(code),  # p_filesz
        len(code),  # p_memsz
        0x1000  # p_align (4KB)
    )
    
    # Program Header 2: PT_LOAD for bss/stack area
    bss_offset = code_offset + len(code)
    bss_vaddr = code_vaddr + 0x1000
    ph2 = struct.pack('<IIQQQQQQ',
        PT_LOAD,
        PF_R | PF_W,
        bss_offset,
        bss_vaddr,
        bss_vaddr,
        0x1000,  # 4KB BSS
        0x1000,
        0x1000
    )
    
    # Program Header 3: PT_NOTE for PVH
    # QEMU looks for this to determine it's a PVH kernel
    note_offset = 0x80
    note_vaddr = 0x80  # Can be any address, just needs to be findable
    ph3 = struct.pack('<IIQQQQQQ',
        PT_NOTE,
        PF_R,
        note_offset,
        note_vaddr,
        note_vaddr,
        32,  # Note size
        32,
        4
    )
    
    # PVH Note at offset 0x80
    namesz = 5
    descsz = 16
    note_type = NT_X86_X86_64
    name = b'Linux\x00'
    pvh_entry = code_vaddr  # Entry point for PVH
    pvh_flags = 0
    
    pvh_note = struct.pack('<III8sQQ',
        namesz, descsz, note_type, name, pvh_entry, pvh_flags
    )
    
    # Pad from end of headers to note offset
    header_size = len(elf_header) + len(ph1) + len(ph2) + len(ph3)
    padding = b'\x00' * (note_offset - header_size)
    
    # Build kernel
    # First we need code at offset 0x1000
    code_section = b'\x00' * (code_offset) + code + b'\x00' * 0x1000
    
    kernel = elf_header + ph1 + ph2 + ph3 + padding + pvh_note + code_section
    
    return kernel

def main():
    kernel = create_proper_pvh_kernel()
    
    with open(OUTPUT_FILE, 'wb') as f:
        f.write(kernel)
    
    print(f"Created PVH kernel: {OUTPUT_FILE}")
    print(f"Size: {len(kernel)} bytes")
    
    # Show structure
    print("\n=== ELF Header ===")
    with open(OUTPUT_FILE, 'rb') as f:
        data = f.read(512)
    
    print(f"Magic: {data[0:4]}")
    print(f"Type: {struct.unpack('<H', data[16:18])[0]}")
    print(f"Machine: {struct.unpack('<H', data[18:20])[0]}")
    print(f"Entry: {struct.unpack('<Q', data[24:32])[0]:#x}")
    print(f"Program headers: {struct.unpack('<H', data[54:56])[0]}")
    
    print("\n=== Program Headers ===")
    for i in range(3):
        offset = 64 + i * 56
        p_type = struct.unpack('<I', data[offset:offset+4])[0]
        p_flags = struct.unpack('<I', data[offset+4:offset+8])[0]
        p_offset = struct.unpack('<Q', data[offset+8:offset+16])[0]
        p_vaddr = struct.unpack('<Q', data[offset+16:offset+24])[0]
        p_filesz = struct.unpack('<Q', data[offset+32:offset+40])[0]
        print(f"PH{i}: type={p_type}, flags={p_flags:#x}, offset={p_offset:#x}, vaddr={p_vaddr:#x}, filesz={p_filesz}")
    
    print("\n=== PVH Note at 0x80 ===")
    note = data[0x80:0xA0]
    print(f"namesz: {struct.unpack('<I', note[0:4])[0]}")
    print(f"descsz: {struct.unpack('<I', note[4:8])[0]}")
    print(f"type: {struct.unpack('<I', note[8:12])[0]}")
    print(f"name: {note[12:20]}")
    print(f"entry: {struct.unpack('<Q', note[20:28])[0]:#x}")
    
    print("\nTrying to boot in QEMU...")

if __name__ == "__main__":
    main()
