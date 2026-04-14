#!/usr/bin/env python3
"""Create minimal PVH kernel for QEMU."""

import struct

OUT = "ankh_min.bin"

def make_word(v): return v & 0xFFFF
def make_dword(v): return v & 0xFFFFFFFF
def make_qword(v): return v & 0xFFFFFFFFFFFFFFFF

# Build kernel
data = bytearray()

# === ELF e_ident (16 bytes) ===
data += b'\x7fELF'           # magic
data += bytes([2, 1, 1])     # class=64, data=little, version
data += bytes(9)             # padding

# === ELF Header (64 - 16 = 48 bytes) ===
# e_type = 2 (EXEC)
data += struct.pack('<H', 2)
# e_machine = 0x3E (x86-64)
data += struct.pack('<H', 0x3E)
# e_version = 1
data += struct.pack('<I', 1)
# e_entry = 0x100000
data += struct.pack('<Q', 0x100000)
# e_phoff = 64
data += struct.pack('<Q', 64)
# e_shoff = 0
data += struct.pack('<Q', 0)
# e_flags = 0
data += struct.pack('<I', 0)
# e_ehsize = 64
data += struct.pack('<H', 64)
# e_phentsize = 56
data += struct.pack('<H', 56)
# e_phnum = 2
data += struct.pack('<H', 2)
# e_shentsize = 0
data += struct.pack('<H', 0)
# e_shnum = 0
data += struct.pack('<H', 0)

# === Program Header 1: PT_LOAD for code (56 bytes) ===
# p_type = 1 (PT_LOAD)
data += struct.pack('<I', 1)
# p_flags = 5 (PF_R | PF_X)
data += struct.pack('<I', 5)
# p_offset = 0x1000
data += struct.pack('<Q', 0x1000)
# p_vaddr = 0x100000
data += struct.pack('<Q', 0x100000)
# p_paddr = 0x100000
data += struct.pack('<Q', 0x100000)
# p_filesz = 0x1000
data += struct.pack('<Q', 0x1000)
# p_memsz = 0x1000
data += struct.pack('<Q', 0x1000)
# p_align = 0x1000
data += struct.pack('<Q', 0x1000)

# === Program Header 2: PT_NOTE (56 bytes) ===
# p_type = 4 (PT_NOTE)
data += struct.pack('<I', 4)
# p_flags = 4 (PF_R)
data += struct.pack('<I', 4)
# p_offset = 0x80
data += struct.pack('<Q', 0x80)
# p_vaddr = 0x80
data += struct.pack('<Q', 0x80)
# p_paddr = 0x80
data += struct.pack('<Q', 0x80)
# p_filesz = 32
data += struct.pack('<Q', 32)
# p_memsz = 32
data += struct.pack('<Q', 32)
# p_align = 4
data += struct.pack('<Q', 4)

# === Pad to 0x80 ===
while len(data) < 0x80:
    data += b'\x00'

# === PVH Note (at 0x80) ===
# namesz = 5
data += struct.pack('<I', 5)
# descsz = 16
data += struct.pack('<I', 16)
# type = 0x200 (NT_X86_X86_64)
data += struct.pack('<I', 0x200)
# name = "Linux\0\0\0"
data += b'Linux\x00\x00\x00'
# entry = 0x100000
data += struct.pack('<Q', 0x100000)
# flags = 0
data += struct.pack('<Q', 0)

# === Pad to code at 0x1000 ===
while len(data) < 0x1000:
    data += b'\x00'

# === Code (at 0x1000) - simple halt loop ===
# This will run at 0x100000 (entry point)
code = bytes([0xF4, 0xEB, 0xFE])  # hlt; jmp $
code += b'\x90' * (0x1000 - len(code))  # pad to 4KB
data += code

with open(OUT, 'wb') as f:
    f.write(data)

print(f"Created: {OUT} ({len(data)} bytes)")

# Verify
with open(OUT, 'rb') as f:
    d = f.read(256)

print("\nHeader at 0x80:")
print(f"  namesz={struct.unpack('<I', d[0x80:0x84])[0]}")
print(f"  descsz={struct.unpack('<I', d[0x84:0x88])[0]}")
print(f"  type={struct.unpack('<I', d[0x88:0x8C])[0]:#x}")
print(f"  name={d[0x8C:0x94]}")
print(f"  entry={struct.unpack('<Q', d[0x94:0x9C])[0]:#x}")

print("\nTrying QEMU...")
