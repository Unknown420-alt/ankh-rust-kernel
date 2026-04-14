#!/usr/bin/env python3
"""
Fix PVH note - QEMU expects specific type values
"""
import struct

# Read original kernel
with open('target/x86_64-unknown-none/release/ankh', 'rb') as f:
    kernel = bytearray(f.read())

print(f"Original kernel size: {len(kernel)} bytes")

# Find PVH note (at offset 0x80)
# ELF header at 0, PH at 0x40, first note at 0x80
# Note structure: namesz(4) + descsz(4) + type(4) + name(n*4) + desc(n*4)
# For PVH: namesz=5, descsz=16, type=?, name="Linux\x00" padded to 8, desc=entry

# At 0x80: PVH note
# Current: type = 0x00000002
# Should be: 0x00000000 or 0x200 for PVH

# Fix the type at offset 0x84
# The type field is at offset 0x84 (0x80 + 4 for namesz + 4 for descsz)
kernel[0x84] = 0x00  # type = 0 (was 2)
kernel[0x85] = 0x00
kernel[0x86] = 0x00  
kernel[0x87] = 0x00

print(f"Fixed PVH note type at offset 0x84 to 0x00000000")

# Also fix the second PVH note at 0x190
if len(kernel) > 0x190:
    kernel[0x194] = 0x00
    kernel[0x195] = 0x00
    kernel[0x196] = 0x00
    kernel[0x197] = 0x00
    print(f"Fixed second PVH note type at offset 0x194")

# Save fixed kernel
output = 'ankh_fixed.bin'
with open(output, 'wb') as f:
    f.write(kernel)

print(f"Created {output}")

# Verify
with open(output, 'rb') as f:
    data = f.read(0xa0)
    print(f"\nVerification at 0x80: {data[0x80:0x90].hex()}")
    print(f"Type at 0x84: {data[0x84:0x88].hex()}")
