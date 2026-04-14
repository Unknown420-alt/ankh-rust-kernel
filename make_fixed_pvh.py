#!/usr/bin/env python3
"""Create minimal PVH kernel - fixed layout."""

import struct

OUT = "ankh_fixed.bin"

def le16(v): return bytes([v & 0xFF, (v >> 8) & 0xFF])
def le32(v): return bytes([v & 0xFF, (v >> 8) & 0xFF, (v >> 16) & 0xFF, (v >> 24) & 0xFF])
def le64(v): return bytes([v & 0xFF, (v >> 8) & 0xFF, (v >> 16) & 0xFF, (v >> 24) & 0xFF,
                           (v >> 32) & 0xFF, (v >> 40) & 0xFF, (v >> 48) & 0xFF, (v >> 56) & 0xFF])

data = bytearray()

# === Layout ===
# 0x0000-0x007F: ELF header + padding
# 0x0080-0x00A0: PVH Note
# 0x00A0-0x0100: Program headers
# 0x01000-0x02000: Code

# === ELF e_ident (16 bytes) ===
data.extend(b'\x7fELF')     # magic
data.extend([2, 1, 1])     # class=64, data=little, version
data.extend([0] * 9)        # padding

# === ELF Header (48 bytes) ===
data.extend(le16(2))        # e_type = EXEC
data.extend(le16(0x3E))    # e_machine = x86-64
data.extend(le32(1))        # e_version
data.extend(le64(0x100000)) # e_entry
data.extend(le64(64))       # e_phoff = after ELF header
data.extend(le64(0))        # e_shoff
data.extend(le32(0))       # e_flags
data.extend(le16(64))      # e_ehsize
data.extend(le16(56))      # e_phentsize
data.extend(le16(2))       # e_phnum
data.extend(le16(0))       # e_shentsize
data.extend(le16(0))       # e_shnum

# Pad to 0x80 for PVH note
while len(data) < 0x80:
    data.append(0)

# === PVH Note at 0x80 ===
data.extend(le32(5))        # namesz
data.extend(le32(16))       # descsz
data.extend(le32(0x200))    # type
data.extend(b'Linux\x00\x00\x00')  # name
data.extend(le64(0x100000)) # entry
data.extend(le64(0))        # flags

# Program headers at 0xA0
# === Program Header 1: PT_LOAD ===
data.extend(le32(1))        # p_type = PT_LOAD
data.extend(le32(5))        # p_flags = PF_R | PF_X
data.extend(le64(0x1000))   # p_offset
data.extend(le64(0x100000))# p_vaddr
data.extend(le64(0x100000))# p_paddr
data.extend(le64(0x1000))  # p_filesz
data.extend(le64(0x1000))  # p_memsz
data.extend(le64(0x1000))  # p_align

# === Program Header 2: PT_NOTE ===
data.extend(le32(4))        # p_type = PT_NOTE
data.extend(le32(4))        # p_flags = PF_R
data.extend(le64(0x80))   # p_offset
data.extend(le64(0x80))   # p_vaddr
data.extend(le64(0x80))   # p_paddr
data.extend(le64(32))      # p_filesz
data.extend(le64(32))      # p_memsz
data.extend(le64(4))       # p_align

# Pad to 0x1000
while len(data) < 0x1000:
    data.append(0)

# Code at 0x1000 -> 0x100000
data.extend([0xF4, 0xEB, 0xFE])  # hlt; jmp $
while len(data) < 0x2000:
    data.append(0x90)

with open(OUT, 'wb') as f:
    f.write(data)

print(f"Created: {OUT} ({len(data)} bytes)")

# Verify
with open(OUT, 'rb') as f:
    d = f.read(512)

print("\n=== ELF Header ===")
print(f"Magic: {d[0:4]}")
print(f"Entry: {struct.unpack('<Q', d[24:32])[0]:#x}")

print("\n=== PVH Note at 0x80 ===")
note = d[0x80:0xA0]
print(f"namesz: {struct.unpack('<I', note[0:4])[0]}")
print(f"descsz: {struct.unpack('<I', note[4:8])[0]}")
print(f"type: {struct.unpack('<I', note[8:12])[0]:#x}")
print(f"name: {note[12:20]}")
print(f"entry: {struct.unpack('<Q', note[20:28])[0]:#x}")

print("\n=== Code at 0x1000 ===")
print(f"First bytes: {d[0x1000:0x1010].hex()}")
