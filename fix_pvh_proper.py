#!/usr/bin/env python3
"""
Fix PVH note properly - need to fix type but preserve descsz
"""
import struct

# Read original kernel
with open('target/x86_64-unknown-none/release/ankh', 'rb') as f:
    kernel = bytearray(f.read())

print(f"Original kernel size: {len(kernel)} bytes")

# The PVH note is at 0x80
# Format: namesz(4) + descsz(4) + type(4) + name + padding + desc
# "Linux\x00" + 3 null bytes = 8 bytes
# desc = 16 bytes (entry point)

# At 0x80: 05 00 10 00 = namesz=5, descsz=16
# At 0x88: 02 00 00 00 = type=2 (should be 0x200 or 0)

# Fix type at 0x88
kernel[0x88] = 0x00  # type = 0 (was 2)
kernel[0x89] = 0x00
kernel[0x8a] = 0x00
kernel[0x8b] = 0x00

# Also fix second note at 0x190
if len(kernel) > 0x198:
    kernel[0x198] = 0x00
    kernel[0x199] = 0x00
    kernel[0x19a] = 0x00
    kernel[0x19b] = 0x00

print(f"Fixed PVH note type at offset 0x88 to 0x00000000")

# Save fixed kernel
output = 'ankh_fixed.bin'
with open(output, 'wb') as f:
    f.write(kernel)

print(f"Created {output}")

# Verify
with open(output, 'rb') as f:
    data = f.read(0xa0)
    print(f"\nVerification:")
    print(f"  At 0x80: {data[0x80:0x90].hex()}")
    print(f"  namesz={struct.unpack('<I', data[0x80:0x84])[0]}, descsz={struct.unpack('<I', data[0x84:0x88])[0]}, type={struct.unpack('<I', data[0x88:0x8c])[0]}")
