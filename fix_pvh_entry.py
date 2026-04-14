#!/usr/bin/env python3
"""
Fix PVH note entry to match actual ELF entry point
"""
import struct

# Read original kernel
with open('target/x86_64-unknown-none/release/ankh', 'rb') as f:
    kernel = bytearray(f.read())

# Get actual entry point
entry = struct.unpack('<Q', kernel[0x18:0x20])[0]
print(f'ELF entry point: {entry:#x}')

# Fix first PVH note at 0x80
# Entry is at offset 0x94 (after namesz + descsz + type + name)
kernel[0x94:0x9c] = struct.pack('<Q', entry)

# Fix second PVH note at 0x190  
kernel[0x19c:0x1a4] = struct.pack('<Q', entry)

print(f'Updated PVH note entry to: {entry:#x}')

# Save
output = 'ankh_fixed_entry.bin'
with open(output, 'wb') as f:
    f.write(kernel)

print(f'Created {output}')
