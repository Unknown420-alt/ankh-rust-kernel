#!/usr/bin/env python3
"""
Create a minimal PVH kernel that definitely works - simple halt loop
"""
import struct

# Minimal ELF header for x86_64
elf = bytearray(0x2000)

# ELF header (64-byte)
elf[0:4] = b'\x7fELF'           # Magic
elf[4] = 2                       # 64-bit
elf[5] = 1                       # Little endian
elf[6] = 1                       # ELF version
elf[7] = 0                       # OS/ABI
elf[8:10] = struct.pack('<H', 0)  # Padding
elf[0x10:0x12] = struct.pack('<H', 2)  # ET_EXEC
elf[0x12:0x14] = struct.pack('<H', 0x3e)  # x86_64
elf[0x14:0x18] = struct.pack('<I', 1)   # ELF version
elf[0x18:0x20] = struct.pack('<Q', 0x1000)  # Entry point
elf[0x20:0x28] = struct.pack('<Q', 0x40)   # Program header offset
elf[0x28:0x30] = struct.pack('<Q', 0)   # Section header offset
elf[0x30:0x34] = struct.pack('<I', 0)   # Flags
elf[0x34:0x36] = struct.pack('<H', 64)  # ELF header size
elf[0x36:0x38] = struct.pack('<H', 56)  # Program header size
elf[0x38:0x3a] = struct.pack('<H', 2)   # Number of program headers
elf[0x3a:0x3c] = struct.pack('<H', 0)   # Section header size
elf[0x3c:0x3e] = struct.pack('<H', 0)   # Number of section headers

# Program header 0: PT_NOTE
ph0 = 0x40
elf[ph0:ph0+4] = struct.pack('<I', 4)      # PT_NOTE
elf[ph0+4:ph0+8] = struct.pack('<I', 0)    # Flags
elf[ph0+8:ph0+16] = struct.pack('<Q', 0x80)  # Offset
elf[ph0+0x10:ph0+0x18] = struct.pack('<Q', 0)   # Virtual address
elf[ph0+0x18:ph0+0x20] = struct.pack('<Q', 0)   # Physical address
elf[ph0+0x20:ph0+0x28] = struct.pack('<Q', 0x30)  # File size
elf[ph0+0x28:ph0+0x30] = struct.pack('<Q', 0)   # Memory size
elf[ph0+0x30:ph0+0x38] = struct.pack('<Q', 0)   # Alignment

# Program header 1: PT_LOAD for code
ph1 = ph0 + 56
elf[ph1:ph1+4] = struct.pack('<I', 1)      # PT_LOAD
elf[ph1+4:ph1+8] = struct.pack('<I', 5)    # Flags (R+X)
elf[ph1+8:ph1+16] = struct.pack('<Q', 0x1000)  # Offset
elf[ph1+0x10:ph1+0x18] = struct.pack('<Q', 0x1000)  # Virtual address
elf[ph1+0x18:ph1+0x20] = struct.pack('<Q', 0x1000)  # Physical address
elf[ph1+0x20:ph1+0x28] = struct.pack('<Q', 0x1000)  # File size (4KB)
elf[ph1+0x28:ph1+0x30] = struct.pack('<Q', 0x1000)  # Memory size
elf[ph1+0x30:ph1+0x38] = struct.pack('<Q', 0x1000)  # Alignment

# PVH Note at offset 0x80
note = 0x80
elf[note:note+4] = struct.pack('<I', 5)           # namesz (5 = "Linux")
elf[note+4:note+8] = struct.pack('<I', 8)         # descsz (8 = just entry point)
elf[note+8:note+12] = struct.pack('<I', 0x200)    # type (0x200 = NT_X86_X86_84)
elf[note+12:note+20] = b'Linux\x00\x00\x00'       # name (padded to 8)
elf[note+20:note+28] = struct.pack('<Q', 0x1000)  # entry point = 0x1000

# Code at offset 0x1000 - simple halt loop
code = 0x1000
code_start = code
# Halt loop: hlt; jmp $
elf[code] = 0xf4        # hlt
elf[code+1] = 0xeb      # jmp
elf[code+2] = 0xfe      # -2 (relative jump back)

# Fill rest with zeros
# Already zeros by default

# Write
with open('test_pvh.bin', 'wb') as f:
    f.write(elf)

print(f"Created test_pvh.bin")
print(f"Entry: 0x1000")
print(f"Note at 0x80, entry in note: 0x1000")

# Verify
with open('test_pvh.bin', 'rb') as f:
    d = f.read()
    print(f"\\nVerification:")
    print(f"  ELF magic: {d[0:4].hex()}")
    print(f"  Entry: {struct.unpack('<Q', d[0x18:0x20])[0]:#x}")
    print(f"  PT_NOTE offset: {struct.unpack('<Q', d[0x48:0x50])[0]:#x}")
    print(f"  PVH note type: {struct.unpack('<I', d[0x88:0x8c])[0]:#x}")
    print(f"  PVH entry: {struct.unpack('<Q', d[0x94:0x9c])[0]:#x}")
