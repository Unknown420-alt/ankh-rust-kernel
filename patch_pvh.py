#!/usr/bin/env python3
"""Patch kernel binary to add PVH ELF note at offset 0x80"""
import struct
import sys
import os

def create_pvh_note(entry_point=0x100000):
    """Create PVH ELF note in proper format"""
    # ELF note structure:
    # namesz (4 bytes) = 5 ("Linux" + null)
    # descsz (4 bytes) = 16 (8 bytes for entry + 8 bytes for flags)
    # type (4 bytes) = 0x200 (NT_X86_X86_64)
    # name (8 bytes) = "Linux\0\0\0"
    # descriptor (16 bytes) = entry (8 bytes) + flags (8 bytes)
    
    note = struct.pack('<III',
        5,      # namesz
        16,     # descsz  
        0x200   # type = NT_X86_X86_64
    )
    note += b'Linux\x00\x00\x00'  # name (padded to 8 bytes)
    note += struct.pack('<QQ', entry_point, 0)  # entry + flags
    
    return note

def patch_kernel(kernel_path):
    """Patch the kernel to add PVH note at offset 0x80"""
    with open(kernel_path, 'rb') as f:
        data = f.read()
    
    # Check ELF header
    if data[:4] != b'\x7fELF':
        print("Error: Not an ELF file")
        return False
    
    # Get entry point
    entry = struct.unpack('<Q', data[0x18:0x20])[0]
    print(f"Original entry point: 0x{entry:016x}")
    
    # Create PVH note
    pvh_note = create_pvh_note(entry)
    print(f"PVH note length: {len(pvh_note)} bytes")
    
    # The note needs to be at file offset 0x80
    # We need to insert padding before the note if needed
    # Or just write it at the right position
    
    # Check what's currently at offset 0x80
    print(f"Current bytes at 0x80: {data[0x80:0x90].hex()}")
    
    # Insert PVH note at offset 0x80
    new_data = data[:0x80] + pvh_note + data[0x80 + len(pvh_note):]
    
    # Write patched kernel
    with open(kernel_path, 'wb') as f:
        f.write(new_data)
    
    print(f"Patched kernel written to {kernel_path}")
    return True

if __name__ == '__main__':
    kernel = sys.argv[1] if len(sys.argv) > 1 else 'target/x86_64-unknown-none/release/ankh'
    if os.path.exists(kernel):
        patch_kernel(kernel)
    else:
        print(f"Kernel not found: {kernel}")
