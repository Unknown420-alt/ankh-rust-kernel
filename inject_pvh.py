#!/usr/bin/env python3
"""Create a proper PVH ELF note and inject into kernel binary."""

import struct
import sys
import os

def inject_pvh_note(input_file, output_file):
    # Read kernel
    with open(input_file, 'rb') as f:
        kernel = bytearray(f.read())
    
    # Check it's an ELF file
    if kernel[:4] != b'\x7fELF':
        raise ValueError("Not an ELF file")
    
    # Get entry point from ELF header (offset 24, 8 bytes little endian)
    e_entry = struct.unpack('<Q', kernel[24:32])[0]
    print(f"Entry point: 0x{e_entry:016x}")
    
    # PVH note needs to be in a PT_NOTE segment
    # PT_NOTE = 4
    # The note structure:
    # - namesz (4 bytes): 5 (for "Linux" + null terminator)
    # - descsz (4 bytes): 16 (entry 8 + flags 8)
    # - type (4 bytes): 0x200 (NT_X86_X86_84)
    # - name (5 bytes + padding to 8): "Linux\0\0\0"
    # - desc (16 bytes): entry + flags
    
    # But wait - namesz is supposed to include the null!
    # So "Linux\0" = 6 bytes
    namesz = 6
    descsz = 16
    note_type = 0x200
    
    # Name: "Linux\0" padded to 4-byte boundary = 8 bytes
    name = b"Linux\x00\x00"
    
    # Descriptor: entry point + zero flags
    desc = struct.pack('<QQ', e_entry, 0)
    
    # Note header + name + desc
    note = struct.pack('<III', namesz, descsz, note_type) + name + desc
    note_len = len(note)  # Should be 32 bytes: 4+4+4+8+8+4 = 32
    
    print(f"PVH note ({note_len} bytes): {note.hex()}")
    
    # Find program header table
    e_phoff = struct.unpack('<Q', kernel[32:40])[0]
    e_phentsize = struct.unpack('<H', kernel[54:56])[0]
    e_phnum = struct.unpack('<H', kernel[56:58])[0]
    
    print(f"Program headers: {e_phnum} entries at 0x{e_phoff:x}, size {e_phentsize}")
    
    # Append note to end of file
    note_offset = len(kernel)
    kernel.extend(note)
    
    # Create new program header for PT_NOTE
    # struct: type(4), flags(4), offset(8), vaddr(8), paddr(8), filesz(8), memsz(8), align(8)
    new_ph = struct.pack('<IIQQQQQQ',
        4,          # p_type = PT_NOTE
        4,          # p_flags = PF_R (read)
        note_offset, # p_offset
        0x1000,     # p_vaddr (arbitrary)
        0x1000,     # p_paddr
        note_len,   # p_filesz
        note_len,   # p_memsz
        4            # p_align
    )
    
    # Insert new program header after existing headers
    ph_insert_pos = e_phoff + (e_phentsize * e_phnum)
    
    # Update program header count
    new_phnum = e_phnum + 1
    kernel[56:58] = struct.pack('<H', new_phnum)
    
    # Insert the new header
    kernel = kernel[:ph_insert_pos] + bytearray(new_ph) + kernel[ph_insert_pos:]
    
    # Also need to update e_phoff if we inserted before it (but we added at end)
    
    # Write output
    with open(output_file, 'wb') as f:
        f.write(kernel)
    
    print(f"Output: {output_file}, size: {len(kernel)}")

if __name__ == '__main__':
    input_file = 'E:/kerneltest1/kernel.bin'
    output_file = 'E:/kerneltest1/kernel-pvh.bin'
    inject_pvh_note(input_file, output_file)
