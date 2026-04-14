#!/usr/bin/env python3
"""
PVH ELF Note Injector for ANKH Kernel
Adds the required PVH ELF note to the kernel binary for QEMU -kernel boot
"""

import sys
import struct

def create_pvh_note(entry_point, flags=0):
    """Create a PVH ELF note structure.
    
    Format:
    - namesz: 4 bytes (u32) = 5 ("Linux\0")
    - descsz: 4 bytes (u32) = 16 (8 bytes entry + 8 bytes flags)
    - type:   4 bytes (u32) = 0x200 (NT_X86_X86_84)
    - name:   5 bytes + 1 padding = "Linux\0" + padding
    - desc:   16 bytes (8 bytes entry_point + 8 bytes flags)
    """
    namesz = 5
    descsz = 16
    note_type = 0x200
    
    # Build the note
    note = struct.pack('<III', namesz, descsz, note_type)
    note += b'Linux\x00'  # name (null-terminated, padded to 8 bytes)
    note += struct.pack('<QQ', entry_point, flags)  # entry point and flags
    
    return note

def inject_pvh_note(input_file, output_file):
    """Inject PVH note into ELF kernel."""
    
    # Read the kernel
    with open(input_file, 'rb') as f:
        data = bytearray(f.read())
    
    # Check ELF magic
    if data[:4] != b'\x7fELF':
        print(f"Error: {input_file} is not an ELF file")
        return False
    
    # Get ELF class (32 or 64 bit)
    elf_class = data[4]
    if elf_class != 2:  # Not 64-bit
        print(f"Error: Only 64-bit ELF supported, got class {elf_class}")
        return False
    
    # Get endianness
    endian = data[5]
    if endian != 1:  # Not little endian
        print(f"Error: Only little-endian ELF supported, got endianness {endian}")
        return False
    
    # Parse ELF header to find program headers
    e_phoff = struct.unpack('<Q', data[32:40])[0]  # Program header offset
    e_phentsize = struct.unpack('<H', data[54:56])[0]  # Program header entry size
    e_phnum = struct.unpack('<H', data[56:58])[0]  # Number of program headers
    
    # Find entry point
    entry_point = struct.unpack('<Q', data[24:32])[0]
    print(f"Entry point: 0x{entry_point:016x}")
    
    # Find the loadable segment (PT_LOAD) with lowest file offset
    # We'll place our note just before it
    load_segment = None
    min_offset = len(data)
    
    print(f"Program headers at 0x{e_phoff:x}, count: {e_phnum}")
    
    for i in range(e_phnum):
        ph_offset = e_phoff + i * e_phentsize
        p_type = struct.unpack('<I', data[ph_offset:ph_offset+4])[0]
        
        if p_type == 1:  # PT_LOAD
            p_offset = struct.unpack('<Q', data[ph_offset+8:ph_offset+16])[0]
            if p_offset < min_offset:
                min_offset = p_offset
                load_segment = ph_offset
                print(f"Found PT_LOAD at file offset 0x{p_offset:x}")
    
    if load_segment is None:
        print("Error: No PT_LOAD segment found")
        return False
    
    # Create PVH note
    pvh_note = create_pvh_note(entry_point)
    print(f"PVH note size: {len(pvh_note)} bytes")
    
    # We need to expand the file to add the note
    # Insert note at the beginning of the first PT_LOAD segment
    # But we also need to adjust all the offsets
    
    # For simplicity, let's insert at offset 0x40 (right after ELF header)
    # and adjust the first segment
    
    # Actually, let's just prepend the note and adjust program headers
    # Insert PVH note right after ELF header (at offset 0x40)
    insert_offset = 0x40
    
    # Create new data with note inserted
    new_data = data[:insert_offset] + pvh_note + data[insert_offset:]
    
    # Adjust program header offsets
    for i in range(e_phnum):
        ph_offset = e_phoff + i * e_phentsize
        p_offset = struct.unpack('<Q', data[ph_offset+8:ph_offset+16])[0]
        if p_offset >= insert_offset:
            new_offset = p_offset + len(pvh_note)
            new_data[ph_offset+8:ph_offset+16] = struct.pack('<Q', new_offset)
    
    # Adjust section header offsets if they exist
    e_shoff = struct.unpack('<Q', data[40:48])[0]
    if e_shoff != 0:
        new_data[40:48] = struct.pack('<Q', e_shoff + len(pvh_note))
    
    # Write output
    with open(output_file, 'wb') as f:
        f.write(new_data)
    
    print(f"PVH note injected at offset 0x{insert_offset:x}")
    print(f"Output written to: {output_file}")
    print(f"New file size: {len(new_data)} bytes")
    
    return True

if __name__ == '__main__':
    if len(sys.argv) < 3:
        print("Usage: inject_pvh.py <input_kernel> <output_kernel>")
        sys.exit(1)
    
    input_file = sys.argv[1]
    output_file = sys.argv[2]
    
    if inject_pvh_note(input_file, output_file):
        print("Success!")
        sys.exit(0)
    else:
        print("Failed!")
        sys.exit(1)
