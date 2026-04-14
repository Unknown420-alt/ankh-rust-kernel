#!/usr/bin/env python3
"""
Fix ANKH kernel to work with QEMU PVH boot
"""
import struct

# Read original kernel
with open('target/x86_64-unknown-none/release/ankh', 'rb') as f:
    kernel = bytearray(f.read())

print(f'Original kernel size: {len(kernel)} bytes')

# Get actual entry point
entry = struct.unpack('<Q', kernel[0x18:0x20])[0]
print(f'ELF entry point: {entry:#x}')

# Fix PVH note entry at 0x80
kernel[0x94:0x9c] = struct.pack('<Q', entry)

# Fix PVH note entry at 0x190
kernel[0x19c:0x1a4] = struct.pack('<Q', entry)

print(f'Updated PVH note entries to: {entry:#x}')

# Now the key fix - we need to ensure PT_NOTE has correct offset and alignment
# Find the PT_NOTE program header
ph_offset = 0x40
ph_size = 56
ph_num = 6

for i in range(ph_num):
    base = ph_offset + i * ph_size
    p_type = struct.unpack('<I', kernel[base:base+4])[0]
    
    if p_type == 4:  # PT_NOTE
        print(f'\\nFound PT_NOTE at header {i} (offset {base:#x})')
        
        # The offset should point to a valid note location
        # For now, let's make it point to 0x80 where we have a valid note
        p_offset = struct.unpack('<Q', kernel[base+8:base+16])[0]
        print(f'  Current offset: {p_offset:#x}')
        
        # Check if the note at that offset is valid
        if p_offset + 0x30 <= len(kernel):
            note_type = struct.unpack('<I', kernel[p_offset+8:p_offset+12])[0]
            print(f'  Note type at offset: {note_type}')

# Save
output = 'ankh_working.bin'
with open(output, 'wb') as f:
    f.write(kernel)

print(f'\\nCreated {output}')
print('\\nTesting in QEMU...')
