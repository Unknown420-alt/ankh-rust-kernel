#!/usr/bin/env python3
"""Inject PVH ELF Note at exact offset 0x40 for QEMU"""

import struct
import sys

def inject_at_offset_40(input_file, output_file):
    """Inject PVH note at exact file offset 0x40"""
    
    with open(input_file, 'rb') as f:
        data = bytearray(f.read())
    
    print(f"Original size: {len(data)} bytes")
    
    # ELF header is 64 bytes (0x40)
    # We need to inject the note BEFORE the program headers
    
    # Get entry point from ELF header
    entry_point = struct.unpack('<Q', data[24:32])[0]
    print(f"Entry point: 0x{entry_point:x}")
    
    # Get current program header info
    ph_offset = struct.unpack('<Q', data[32:40])[0]
    ph_num = struct.unpack('<H', data[56:58])[0]
    ph_size = struct.unpack('<H', data[54:56])[0]
    
    print(f"Program headers: {ph_num} at offset {ph_offset}")
    
    # Create PVH note (at offset 0x40)
    # namesz = 5 ("Linux")
    # descsz = 16 (8 bytes entry + 8 bytes flags)
    # type = 0x200 (NT_X86_X86_84)
    namesz = 5
    descsz = 16
    note_type = 0x200
    
    # Build note: header (12) + name (8, padded) + desc (16) = 36 bytes
    name = b"Linux\x00\x00\x00"  # 8 bytes (padded)
    desc = struct.pack('<QQ', entry_point, 0)  # 16 bytes
    
    note = struct.pack('<III', namesz, descsz, note_type) + name + desc
    note_len = len(note)
    
    print(f"PVH note: {note_len} bytes")
    
    # We need to:
    # 1. Move current ELF header (64 bytes) to after the note
    # 2. Insert note at offset 0x40
    # 3. Update program header offset
    
    # New data layout:
    # 0x00 - 0x03: ELF magic
    # 0x04 - 0x3F: Part of ELF header
    # 0x40 - 0x67: PVH note (36 bytes + padding)
    # 0x68+: Original ELF header + rest
    
    # Actually, simpler: just change the e_phoff to point after the note
    # And insert note at 0x40
    
    # Create new data with note at 0x40
    new_data = bytearray()
    
    # Copy first 0x40 bytes (ELF header) 
    new_data.extend(data[:0x40])
    
    # Insert PVH note at offset 0x40
    new_data.extend(note)
    
    # Copy rest of data starting from original 0x40
    new_data.extend(data[0x40:])
    
    # Update program header offset in the copied ELF header
    # The e_phoff is at bytes 32-40 in the copy
    new_ph_offset = 0x40 + note_len
    new_data[32:40] = struct.pack('<Q', new_ph_offset)
    
    # Add new PT_NOTE program header
    # Insert after the last program header
    ph_insert_pos = new_ph_offset + (ph_num * ph_size)
    
    # Build PT_NOTE header
    note_ph = struct.pack('<IIQQQQQQ',
        4,          # p_type = PT_NOTE
        4,          # p_flags = PF_R
        0x40,       # p_offset = where note is
        0x100000,   # p_vaddr 
        0x100000,   # p_paddr
        note_len,   # p_filesz
        note_len,   # p_memsz
        4           # p_align
    )
    
    # Insert new program header
    new_data = new_data[:ph_insert_pos] + note_ph + new_data[ph_insert_pos:]
    
    # Update program count
    new_data[56:58] = struct.pack('<H', ph_num + 1)
    
    # Write output
    with open(output_file, 'wb') as f:
        f.write(new_data)
    
    print(f"New size: {len(new_data)} bytes")
    print(f"PVH note at offset: 0x40")
    print(f"Output: {output_file}")

if __name__ == '__main__':
    if len(sys.argv) < 3:
        print("Usage: fix_pvh_exact.py <input.elf> <output.elf>")
        sys.exit(1)
    
    inject_at_offset_40(sys.argv[1], sys.argv[2])
