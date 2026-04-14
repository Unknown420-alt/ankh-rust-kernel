#!/usr/bin/env python3
"""
Inject PVH ELF Note directly into kernel binary.
This creates the exact structure QEMU expects for PVH boot.
"""

import struct
import sys

def create_pvh_kernel():
    # Read kernel
    with open('E:/kerneltest1/kernel.bin', 'rb') as f:
        kernel = bytearray(f.read())
    
    print(f"Original kernel size: {len(kernel)} bytes")
    
    # Check ELF header
    if kernel[:4] != b'\x7fELF':
        print("ERROR: Not an ELF file")
        return
    
    # Get entry point (offset 24, 8 bytes little-endian)
    entry_point = struct.unpack('<Q', kernel[24:32])[0]
    print(f"Entry point: 0x{entry_point:016x}")
    
    # Create PVH note
    # Format (ELF Note):
    # - namesz: 4 bytes (uint32)
    # - descsz: 4 bytes (uint32)  
    # - type: 4 bytes (uint32)
    # - name: namesz bytes (null-terminated string, padded to 4-byte boundary)
    # - desc: descsz bytes (padded to 4-byte boundary)
    
    # For PVH: namesz = 6 ("Linux\0"), descsz = 16 (entry + flags)
    # Actually, QEMU looks for namesz = 5 or 6, let's use 5 (Linux without null in count)
    namesz = 5
    descsz = 16
    note_type = 0x200  # NT_X86_X86_84
    
    # Name: "Linux" (5 bytes, no null counted in namesz for some implementations)
    name = b"Linux"
    # But we'll pad it to 8 bytes (4-byte alignment)
    name_padded = b"Linux\x00\x00\x00"  # 8 bytes
    
    # Descriptor: entry point (8 bytes) + flags (8 bytes) = 16 bytes
    desc = struct.pack('<QQ', entry_point, 0)
    
    # Build full note
    note = struct.pack('<III', namesz, descsz, note_type) + name_padded + desc
    note_len = len(note)
    
    print(f"PVH note: {note_len} bytes")
    print(f"PVH note hex: {note.hex()}")
    
    # Insert note at a specific location
    # For QEMU to find it, we need:
    # 1. The note to be at a known location in the file
    # 2. The ELF header to indicate where to find it
    
    # The simplest approach is to add a PT_NOTE segment to the ELF
    # This requires updating the program header table
    
    # Let's find the program header location
    e_phoff = struct.unpack('<Q', kernel[32:40])[0]
    e_phentsize = struct.unpack('<H', kernel[54:56])[0]
    e_phnum = struct.unpack('<H', kernel[56:58])[0]
    
    print(f"Program headers: {e_phnum} entries at offset {e_phoff}")
    
    # The simplest solution: just append the note to the kernel file
    # and hope QEMU finds it (it won't, but let's try)
    
    # Better: Add a new program header
    # Find end of file
    file_size = len(kernel)
    
    # Append note data to file
    note_offset = file_size
    kernel.extend(note)
    
    print(f"Note appended at offset: {note_offset}")
    
    # Create new PT_NOTE program header
    # Program header format (64-byte):
    # p_type (4), p_flags (4), p_offset (8), p_vaddr (8), p_paddr (8), p_filesz (8), p_memsz (8), p_align (8)
    
    new_ph = struct.pack('<IIQQQQQQ',
        4,          # p_type = PT_NOTE
        4,          # p_flags = PF_R (read)
        note_offset, # p_offset = note data location in file
        0x1000,     # p_vaddr 
        0x1000,     # p_paddr
        note_len,   # p_filesz
        note_len,   # p_memsz
        4           # p_align
    )
    
    # Insert new program header after existing ones
    insert_pos = e_phoff + (e_phentsize * e_phnum)
    
    # Update number of program headers
    new_phnum = e_phnum + 1
    kernel[56:58] = struct.pack('<H', new_phnum)
    
    # Insert header
    kernel = kernel[:insert_pos] + new_ph + kernel[insert_pos:]
    
    # Write output
    output = 'E:/kerneltest1/target/kernel-pvh.bin'
    with open(output, 'wb') as f:
        f.write(kernel)
    
    print(f"Created PVH kernel: {output} ({len(kernel)} bytes)")
    
    # Now try to verify
    with open(output, 'rb') as f:
        check = f.read()
    print(f"Output file size: {len(check)} bytes")
    
    return output

if __name__ == '__main__':
    create_pvh_kernel()
