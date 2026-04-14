#!/usr/bin/env python3
"""
Create working PVH kernel by copying ANKH's code into a proper ELF
"""
import struct
import os

# Read ANKH kernel
with open('target/x86_64-unknown-none/release/ankh', 'rb') as f:
    ankh = f.read()

ankh_entry = struct.unpack('<Q', ankh[0x18:0x20])[0]
print(f'ANKH entry: {ankh_entry:#x}')
print(f'ANKH size: {len(ankh)} bytes')

# Find where the code actually starts
# Based on program headers, code should be loaded at various addresses
# Let's just put all of ANKH into a simple PT_LOAD segment

# Create new ELF
elf = bytearray(0x200000)  # 2MB

# ELF header
elf[0:4] = b'\x7fELF'
elf[4] = 2               # 64-bit
elf[5] = 1               # Little endian
elf[6] = 1               # ELF version
elf[7] = 0               # OS/ABI
elf[0x10:0x12] = struct.pack('<H', 2)  # ET_EXEC
elf[0x12:0x14] = struct.pack('<H', 0x3e)  # x86_64
elf[0x14:0x18] = struct.pack('<I', 1)   # ELF version
elf[0x18:0x20] = struct.pack('<Q', ankh_entry)  # Entry point
elf[0x20:0x28] = struct.pack('<Q', 0x40)   # PH offset
elf[0x28:0x30] = struct.pack('<Q', 0)   # SH offset
elf[0x30:0x34] = struct.pack('<I', 0)   # Flags
elf[0x34:0x36] = struct.pack('<H', 64)  # EH size
elf[0x36:0x38] = struct.pack('<H', 56)  # PH size
elf[0x38:0x3a] = struct.pack('<H', 2)   # PH count

# Program header 0: PT_NOTE at offset 0x200
ph0 = 0x40
note_offset = 0x200
elf[ph0:ph0+4] = struct.pack('<I', 4)   # PT_NOTE
elf[ph0+4:ph0+8] = struct.pack('<I', 0)   # Flags
elf[ph0+8:ph0+16] = struct.pack('<Q', note_offset)
elf[ph0+0x10:ph0+0x18] = struct.pack('<Q', 0)
elf[ph0+0x18:ph0+0x20] = struct.pack('<Q', 0)
elf[ph0+0x20:ph0+0x28] = struct.pack('<Q', 0x30)  # Size
elf[ph0+0x28:ph0+0x30] = struct.pack('<Q', 0)
elf[ph0+0x30:ph0+0x38] = struct.pack('<Q', 0)

# Program header 1: PT_LOAD for kernel code
ph1 = ph0 + 56
code_offset = 0x1000
elf[ph1:ph1+4] = struct.pack('<I', 1)   # PT_LOAD
elf[ph1+4:ph1+8] = struct.pack('<I', 5)   # R+X
elf[ph1+8:ph1+16] = struct.pack('<Q', code_offset)
elf[ph1+0x10:ph1+0x18] = struct.pack('<Q', code_offset)
elf[ph1+0x18:ph1+0x20] = struct.pack('<Q', code_offset)
elf[ph1+0x20:ph1+0x28] = struct.pack('<Q', len(ankh))
elf[ph1+0x28:ph1+0x30] = struct.pack('<Q', len(ankh))
elf[ph1+0x30:ph1+0x38] = struct.pack('<Q', 0x1000)

# PVH Note at offset 0x200
elf[note_offset:note_offset+4] = struct.pack('<I', 5)   # namesz
elf[note_offset+4:note_offset+8] = struct.pack('<I', 8)   # descsz
elf[note_offset+8:note_offset+12] = struct.pack('<I', 0x200)  # type
elf[note_offset+12:note_offset+20] = b'Linux\x00\x00\x00'
elf[note_offset+20:note_offset+28] = struct.pack('<Q', ankh_entry)

# Copy ANKH kernel code at 0x1000
elf[code_offset:code_offset+len(ankh)] = ankh

# Write
output = 'ankh_rebuilt.bin'
with open(output, 'wb') as f:
    f.write(elf[:0x100000 + len(ankh)])

print(f'Created {output}')
print(f'Entry: {ankh_entry:#x}')
print(f'Note at {note_offset:#x}, code at {code_offset:#x}')
