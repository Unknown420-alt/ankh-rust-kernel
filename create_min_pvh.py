#!/usr/bin/env python3
"""Create a minimal PVH-bootable ELF for QEMU testing."""
import struct

# Minimal x86_64 code: write 'X' to QEMU debug port 0xE9, then halt
code = bytes([
    0xB0, 0x58,          # mov $'X', %al
    0xBA, 0xE9, 0x00,    # mov $0xE9, %dx
    0xEE,                 # outb %al, %dx
    0xF4,                 # hlt
    0xEB, 0xFE,          # jmp .
])

note_off = 64 + 56*2  # After ELF header + 2 PHDRs = 176 = 0xB0
code_off = note_off + len(struct.pack('<III', 4, 16, 0) + b'Xen\x00' + struct.pack('<QQ', 0, 0))  # Note size = 28
note = struct.pack('<III', 4, 16, 0) + b'Xen\x00' + struct.pack('<QQ', 0x100000, 0)

# ELF header
elf = b'\x7fELF'
elf += struct.pack('<BBBBI', 2, 1, 1, 0, 0)
elf += struct.pack('<HHIQQQIHHHHHH',
    2, 0x3E, 1, 0x100000, 0x40, 0, 0, 64, 56, 2, 0, 0, 0)

# PHDR[0]: PT_NOTE (virtual addr = where note maps to)
phdr0 = struct.pack('<IIQQQQQQ', 4, 0, note_off, 0x10000, note_off, 28, 0, 0)
# PHDR[1]: PT_LOAD at 0x100000, code at code_off in file
phdr1 = struct.pack('<IIQQQQQQ', 1, 7, 0x100000, 0x100000, code_off, len(code), 0x1000)

data = elf + phdr0 + phdr1
data += b'\x00' * (note_off - len(data))
data += note
data += b'\x00' * (code_off - len(data))
data += code

with open('test_pvh_min.elf', 'wb') as f:
    f.write(data)
print(f"Created test_pvh_min.elf: {len(data)} bytes")
print(f"Note at: {note_off:#x}, Entry: 0x100000")
