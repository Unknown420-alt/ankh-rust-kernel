#!/usr/bin/env python3
"""
Try different PVH note type values
"""
import struct

# Read original kernel
with open('target/x86_64-unknown-none/release/ankh', 'rb') as f:
    kernel = bytearray(f.read())

# Test with different type values
type_values = [0, 0x200, 0x100, 1, 3, 4, 5]

for type_val in type_values:
    # Copy original
    test_kernel = kernel[:]
    
    # Fix type
    test_kernel[0x88] = type_val & 0xFF
    test_kernel[0x89] = (type_val >> 8) & 0xFF
    test_kernel[0x8a] = (type_val >> 16) & 0xFF
    test_kernel[0x8b] = (type_val >> 24) & 0xFF
    
    # Also fix second note
    if len(test_kernel) > 0x198:
        test_kernel[0x198] = type_val & 0xFF
        test_kernel[0x199] = (type_val >> 8) & 0xFF
        test_kernel[0x19a] = (type_val >> 16) & 0xFF
        test_kernel[0x19b] = (type_val >> 24) & 0xFF
    
    output = f'ankh_type_{type_val:04x}.bin'
    with open(output, 'wb') as f:
        f.write(test_kernel)
    
    print(f"Created {output} with type=0x{type_val:04x}")
