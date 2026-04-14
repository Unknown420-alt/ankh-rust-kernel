#!/usr/bin/env python3
"""
Create proper PVH ELF with PT_NOTE segment

This creates a proper ELF binary with a PVH note in a PT_NOTE segment
that QEMU's -kernel option can recognize.
"""

import struct
import sys
import os

def create_pvh_elf_with_note(kernel_path, output_path):
    """Create ELF with proper PT_NOTE segment for PVH."""
    
    # Read original kernel
    with open(kernel_path, 'rb') as f:
        kernel = f.read()
    
    # Parse original ELF header
    if kernel[:4] != b'\x7fELF':
        print("Not an ELF file")
        return False
    
    e_entry = struct.unpack('<Q', kernel[24:32])[0]
    e_phoff = struct.unpack('<Q', kernel[32:40])[0]
    e_phentsize = struct.unpack('<H', kernel[54:56])[0]
    e_phnum = struct.unpack('<H', kernel[56:58])[0]
    
    print(f"Entry: 0x{e_entry:x}")
    print(f"Program headers at: 0x{e_phoff:x}")
    print(f"Program header size: {e_phentsize}")
    print(f"Number of headers: {e_phnum}")
    
    # Create PVH note
    # struct elf_note {
    #   u32 n_namesz;  // "Linux\0" = 6, padded to 4 = 4
    #   u32 n_descsz;  // 16 (entry + flags)
    #   u32 n_type;    // NT_X86_X86_84 = 0x200
    #   char n_name[4]; // "Linux\0\0"
    #   u64 n_desc[2];  // entry + flags
    # }
    
    namesz = 4  # "Linux" padded
    descsz = 16  # 8 bytes entry + 8 bytes flags
    note_type = 0x200  # NT_X86_X86_84
    
    pvh_note = struct.pack('<III', namesz, descsz, note_type)
    pvh_note += b'Linux\x00\x00'  # 8 bytes
    pvh_note += struct.pack('<QQ', e_entry, 0)  # entry + flags
    
    print(f"PVH note: {pvh_note.hex()}")
    print(f"PVH note size: {len(pvh_note)}")
    
    # Create new program header for PT_NOTE
    # PHdr: type=4 (PT_NOTE), offset=end of file, vaddr=0, paddr=0
    # filesz=len(pvh_note), memsz=len(pvh_note), flags=0, align=4
    
    note_phdr = struct.pack('<IIQQQQII',
        4,  # p_type = PT_NOTE
        0,   # p_flags = 0
        len(kernel),  # p_offset = at end of original kernel
        0,   # p_vaddr
        0,   # p_paddr
        len(pvh_note),  # p_filesz
        len(pvh_note),  # p_memsz
        0,   # p_align
    )
    
    print(f"Note phdr: {note_phdr.hex()}")
    
    # Modify ELF: add new program header
    # We need to add one more program header
    new_phnum = e_phnum + 1
    
    # Create new ELF
    new_elf = bytearray(kernel)
    
    # Update program header count
    new_elf[56:58] = struct.pack('<H', new_phnum)
    
    # Move existing headers to make room for new one at position 2 (after PT_LOAD headers)
    # Actually, let's just append the new header at the end of the header table
    
    # Insert the new program header after the existing ones
    header_end = e_phoff + e_phnum * e_phentsize
    
    # Create new header space
    new_elf = list(new_elf)
    for i in range(e_phentsize):
        new_elf.insert(header_end + i, 0)
    new_elf = bytes(new_elf)
    
    # Write new PT_NOTE header
    offset = header_end
    new_elf = bytearray(new_elf)
    new_elf[offset:offset+len(note_phdr)] = note_phdr
    new_elf = bytes(new_elf)
    
    # Append PVH note data
    new_elf = new_elf + pvh_note
    
    # Write output
    with open(output_path, 'wb') as f:
        f.write(new_elf)
    
    print(f"Created: {output_path}")
    print(f"New size: {len(new_elf)} bytes")
    
    return True

if __name__ == '__main__':
    kernel = sys.argv[1] if len(sys.argv) > 1 else 'target/x86_64-unknown-none/release/ankh'
    output = sys.argv[2] if len(sys.argv) > 2 else kernel + '_pvh2'
    
    if not os.path.exists(kernel):
        print(f"Kernel not found: {kernel}")
        sys.exit(1)
    
    create_pvh_elf_with_note(kernel, output)
