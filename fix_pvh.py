#!/usr/bin/env python3
"""Fix kernel ELF for QEMU PVH boot - manually add PT_NOTE segment"""

import struct
import sys
import os

def read_elf(filename):
    with open(filename, 'rb') as f:
        return bytearray(f.read())

def write_elf(filename, data):
    with open(filename, 'wb') as f:
        f.write(data)
    print(f"Written to {filename}")

def parse_elf_header(data):
    """Parse ELF64 header"""
    if data[:4] != b'\x7fELF':
        raise ValueError("Not an ELF file")
    
    return {
        'e_ident': data[:16],
        'e_type': struct.unpack('<H', data[16:18])[0],
        'e_machine': struct.unpack('<H', data[18:20])[0],
        'e_version': struct.unpack('<I', data[20:24])[0],
        'e_entry': struct.unpack('<Q', data[24:32])[0],
        'e_phoff': struct.unpack('<Q', data[32:40])[0],
        'e_shoff': struct.unpack('<Q', data[40:48])[0],
        'e_flags': struct.unpack('<I', data[48:52])[0],
        'e_ehsize': struct.unpack('<H', data[52:54])[0],
        'e_phentsize': struct.unpack('<H', data[54:56])[0],
        'e_phnum': struct.unpack('<H', data[56:58])[0],
        'e_shentsize': struct.unpack('<H', data[58:60])[0],
        'e_shnum': struct.unpack('<H', data[60:62])[0],
        'e_shstrndx': struct.unpack('<H', data[62:64])[0],
    }

def parse_program_headers(data, hdr):
    """Parse program headers"""
    phoff = hdr['e_phoff']
    phentsize = hdr['e_phentsize']
    phnum = hdr['e_phnum']
    
    headers = []
    for i in range(phnum):
        offset = phoff + i * phentsize
        p_type = struct.unpack('<I', data[offset:offset+4])[0]
        p_flags = struct.unpack('<I', data[offset+4:offset+8])[0]
        p_offset = struct.unpack('<Q', data[offset+8:offset+16])[0]
        p_vaddr = struct.unpack('<Q', data[offset+16:offset+24])[0]
        p_paddr = struct.unpack('<Q', data[offset+24:offset+32])[0]
        p_filesz = struct.unpack('<Q', data[offset+32:offset+40])[0]
        p_memsz = struct.unpack('<Q', data[offset+40:offset+48])[0]
        p_align = struct.unpack('<Q', data[offset+48:offset+56])[0]
        
        headers.append({
            'type': p_type,
            'flags': p_flags,
            'offset': p_offset,
            'vaddr': p_vaddr,
            'paddr': p_paddr,
            'filesz': p_filesz,
            'memsz': p_memsz,
            'align': p_align,
        })
    
    return headers

def find_note_section(data, hdr):
    """Find .note section in the ELF"""
    # We need to find the .note section in section headers
    shoff = hdr['e_shoff']
    shentsize = hdr['e_shentsize']
    shnum = hdr['e_shnum']
    shstrndx = hdr['e_shstrndx']
    
    # Get string table
    strtbl_offset = shoff + shstrndx * shentsize
    strtbl_sh = struct.unpack('<Q', data[strtbl_offset+24:strtbl_offset+32])[0]
    strtbl_size = struct.unpack('<Q', data[strtbl_offset+32:strtbl_offset+40])[0]
    strtbl = data[strtbl_sh:strtbl_sh+strtbl_size]
    
    # Find .note section
    for i in range(shnum):
        offset = shoff + i * shentsize
        sh_name = struct.unpack('<I', data[offset:offset+4])[0]
        sh_type = struct.unpack('<I', data[offset+4:offset+8])[0]
        sh_offset = struct.unpack('<Q', data[offset+24:offset+32])[0]
        sh_size = struct.unpack('<Q', data[offset+32:offset+40])[0]
        
        # Get section name
        name_end = strtbl.find(b'\x00', sh_name)
        if name_end == -1:
            continue
        name = strtbl[sh_name:name_end].decode('utf-8', errors='ignore')
        
        if name == '.note':
            return {'offset': sh_offset, 'size': sh_size, 'type': sh_type}
    
    return None

def fix_elf_for_pvh(input_file, output_file):
    """Add PT_NOTE segment and fix ELF type for QEMU PVH boot"""
    data = read_elf(input_file)
    original_size = len(data)
    
    hdr = parse_elf_header(data)
    print(f"Original ELF type: {hdr['e_type']} (2=EXEC, 3=DYN)")
    print(f"Entry point: 0x{hdr['e_entry']:x}")
    print(f"Program headers: {hdr['e_phnum']} at offset {hdr['e_phoff']}")
    
    # Find .note section
    note_section = find_note_section(data, hdr)
    if note_section:
        print(f"Found .note section at offset 0x{note_section['offset']:x}, size {note_section['size']}")
    else:
        print("No .note section found!")
        return
    
    # Check if PT_NOTE already exists
    phdrs = parse_program_headers(data, hdr)
    has_note = any(p['type'] == 4 for p in phdrs)  # PT_NOTE = 4
    if has_note:
        print("PT_NOTE segment already exists")
    else:
        # Add PT_NOTE segment
        # We need to insert a new program header
        new_phdr_size = hdr['e_phentsize']
        note_offset = note_section['offset']
        note_size = note_section['size']
        
        # Find position to insert new header (after existing headers)
        insert_pos = hdr['e_phoff'] + hdr['e_phnum'] * hdr['e_phentsize']
        
        # Create new program header for PT_NOTE
        # p_type = 4 (PT_NOTE)
        # p_flags = 4 (R)
        # p_offset = note_offset
        # p_vaddr = note_offset (for simplicity)
        # p_paddr = note_offset
        # p_filesz = note_size
        # p_memsz = note_size
        # p_align = 4
        new_phdr = struct.pack('<I', 4)  # PT_NOTE
        new_phdr += struct.pack('<I', 4)  # PF_R
        new_phdr += struct.pack('<Q', note_offset)  # offset
        new_phdr += struct.pack('<Q', note_offset)  # vaddr
        new_phdr += struct.pack('<Q', note_offset)  # paddr
        new_phdr += struct.pack('<Q', note_size)  # filesz
        new_phdr += struct.pack('<Q', note_size)  # memsz
        new_phdr += struct.pack('<Q', 4)  # align
        
        # Insert new header
        data = data[:insert_pos] + new_phdr + data[insert_pos:]
        
        # Update ELF header: increment phnum
        new_phnum = hdr['e_phnum'] + 1
        data[56:58] = struct.pack('<H', new_phnum)
        
        print(f"Added PT_NOTE segment at offset 0x{insert_pos:x}")
    
    # Fix ELF type to EXEC (change from 3 to 2)
    if hdr['e_type'] != 2:
        data[16:18] = struct.pack('<H', 2)
        print("Changed ELF type from DYN to EXEC")
    
    # Write output
    write_elf(output_file, data)
    print(f"Output size: {len(data)} bytes (was {original_size})")

if __name__ == '__main__':
    if len(sys.argv) < 2:
        print("Usage: fix_pvh.py <kernel_file> [output_file]")
        sys.exit(1)
    
    input_file = sys.argv[1]
    output_file = sys.argv[2] if len(sys.argv) > 2 else input_file.replace('.bin', '_fixed.bin')
    
    fix_elf_for_pvh(input_file, output_file)
