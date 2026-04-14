#!/usr/bin/env python3
"""Create PVH kernel with correct offsets."""

import struct

OUT = "ankh_pvh_working.bin"

def le16(v): return bytes([v & 0xFF, (v >> 8) & 0xFF])
def le32(v): return bytes([v & 0xFF, (v >> 8) & 0xFF, (v >> 16) & 0xFF, (v >> 24) & 0xFF])
def le64(v): return bytes([v & 0xFF, (v >> 8) & 0xFF, (v >> 16) & 0xFF, (v >> 24) & 0xFF,
                           (v >> 32) & 0xFF, (v >> 40) & 0xFF, (v >> 48) & 0xFF, (v >> 56) & 0xFF])

data = bytearray()

# === ELF e_ident (16 bytes) ===
data.extend(b'\x7fELF')
data.extend([2, 1, 1])
data.extend([0] * 9)

# === ELF Header (48 bytes) ===
data.extend(le16(2))        # e_type = EXEC
data.extend(le16(0x3E))    # e_machine = x86-64
data.extend(le32(1))        # e_version
data.extend(le64(0x100000)) # e_entry

# PH offset: after PVH note (0x80) + note size (36) = 0xA4
# But let's put PH right after ELF header to avoid confusion
# So we need to move PVH note somewhere else, or just adjust the offsets

# Actually, let's put PHs right after ELF header (at 0x40)
# And put PVH note somewhere else

# Start over with cleaner layout:
# 0x00-0x3F: ELF header
# 0x40-0x77: PH1 (PT_NOTE)
# 0x78-0xAF: PH2 (PT_LOAD)
# 0xB0-0xD7: (unused/gap)
# 0x1000-: code

# For now, let's set e_phoff = 0x40 (right after ELF header)
data.extend(le64(0x40))    # e_phoff = 0x40 (right after header)
data.extend(le64(0))        # e_shoff
data.extend(le32(0))       # e_flags
data.extend(le16(64))      # e_ehsize
data.extend(le16(56))      # e_phentsize
data.extend(le16(2))       # e_phnum = 2
data.extend(le16(0))       # e_shentsize
data.extend(le16(0))       # e_shnum

# Now we need to REWRITE the ELF header to include the note
# Let me start fresh

# Create fresh data structure
data2 = bytearray()

# === ELF e_ident (16 bytes) ===
data2.extend(b'\x7fELF')
data2.extend([2, 1, 1])
data2.extend([0] * 9)

# === ELF Header (48 bytes) ===
data2.extend(le16(2))        # e_type = EXEC
data2.extend(le16(0x3E))    # e_machine = x86-64
data2.extend(le32(1))        # e_version
data2.extend(le64(0x100000)) # e_entry = 0x100000
data2.extend(le64(0x40))    # e_phoff = 0x40 (PHs right after header)
data2.extend(le64(0))        # e_shoff
data2.extend(le32(0))       # e_flags
data2.extend(le16(64))      # e_ehsize
data2.extend(le16(56))      # e_phentsize
data2.extend(le16(2))       # e_phnum = 2
data2.extend(le16(0))       # e_shentsize
data2.extend(le16(0))       # e_shnum

# Now at 0x40: Program Headers

# === PH1: PT_NOTE (at 0x40) ===
data2.extend(le32(4))       # p_type = PT_NOTE
data2.extend(le32(4))       # p_flags = PF_R
data2.extend(le64(0x80))    # p_offset = 0x80 (PVH note location)
data2.extend(le64(0x80))    # p_vaddr = 0x80
data2.extend(le64(0x80))    # p_paddr = 0x80
data2.extend(le64(32))      # p_filesz = 32
data2.extend(le64(32))      # p_memsz = 32
data2.extend(le64(4))       # p_align = 4

# === PH2: PT_LOAD for code (at 0x78) ===
data2.extend(le32(1))       # p_type = PT_LOAD
data2.extend(le32(5))       # p_flags = PF_R | PF_X
data2.extend(le64(0x1000)) # p_offset = 0x1000 (code location)
data2.extend(le64(0x100000))# p_vaddr = 0x100000
data2.extend(le64(0x100000))# p_paddr = 0x100000
data2.extend(le64(0x1000)) # p_filesz = 4KB
data2.extend(le64(0x1000)) # p_memsz = 4KB
data2.extend(le64(0x1000)) # p_align = 4KB

# Now add padding to get to 0x80 for PVH note
# Currently at 0x78 + 56 = 0xB0
while len(data2) < 0x80:
    data2.append(0)

# === PVH Note at 0x80 (32 bytes) ===
data2.extend(le32(5))       # namesz = "Linux" + null
data2.extend(le32(16))      # descsz = 16 (entry + flags)
data2.extend(le32(0x200))  # type = NT_X86_X86_64
data2.extend(b'Linux\x00\x00\x00')  # name = "Linux\0\0\0"
data2.extend(le64(0x100000)) # entry = 0x100000
data2.extend(le64(0))       # flags = 0

# Pad to 0x1000 for code
while len(data2) < 0x1000:
    data2.append(0)

# === Code at 0x1000 (loaded to 0x100000) ===
data2.extend([0xF4, 0xEB, 0xFE])  # hlt; jmp $
while len(data2) < 0x2000:
    data2.append(0x90)

with open(OUT, 'wb') as f:
    f.write(data2)

print(f"Created: {OUT} ({len(data2)} bytes)")

# Verify structure
with open(OUT, 'rb') as f:
    d = f.read(512)

print("\n=== ELF Header ===")
print(f"Magic: {d[0:4]}")
print(f"Entry: {struct.unpack('<Q', d[24:32])[0]:#x}")
print(f"PH offset: {struct.unpack('<Q', d[32:40])[0]:#x}")

print("\n=== PH1 (PT_NOTE) at 0x40 ===")
ph1 = d[0x40:0x78]
print(f"type: {struct.unpack('<I', ph1[0:4])[0]}")
print(f"offset: {struct.unpack('<Q', ph1[8:16])[0]:#x}")

print("\n=== PH2 (PT_LOAD) at 0x78 ===")
ph2 = d[0x78:0xB0]
print(f"type: {struct.unpack('<I', ph2[0:4])[0]}")
print(f"offset: {struct.unpack('<Q', ph2[8:16])[0]:#x}")
print(f"vaddr: {struct.unpack('<Q', ph2[16:24])[0]:#x}")

print("\n=== PVH Note at 0x80 ===")
note = d[0x80:0xA0]
print(f"namesz: {struct.unpack('<I', note[0:4])[0]}")
print(f"descsz: {struct.unpack('<I', note[4:8])[0]}")
print(f"type: {struct.unpack('<I', note[8:12])[0]:#x}")
print(f"entry: {struct.unpack('<Q', note[20:28])[0]:#x}")

print("\n=== Code at 0x1000 ===")
print(f"bytes: {d[0x1000:0x1010].hex()}")
