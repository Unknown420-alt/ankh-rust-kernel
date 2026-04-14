#!/usr/bin/env python3
"""Create PVH kernel with PT_NOTE before PT_LOAD."""

import struct

OUT = "ankh_pvh_final.bin"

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
data.extend(le64(64))       # e_phoff
data.extend(le64(0))        # e_shoff
data.extend(le32(0))       # e_flags
data.extend(le16(64))      # e_ehsize
data.extend(le16(56))      # e_phentsize
data.extend(le16(2))       # e_phnum = 2
data.extend(le16(0))       # e_shentsize
data.extend(le16(0))       # e_shnum

# Pad to 0x80
while len(data) < 0x80:
    data.append(0)

# === PVH Note at 0x80 (36 bytes total) ===
data.extend(le32(5))        # namesz
data.extend(le32(16))       # descsz  
data.extend(le32(0x200))   # type
data.extend(b'Linux\x00\x00\x00')  # name
data.extend(le64(0x100000)) # entry
data.extend(le64(0))       # flags

# === Program Header 1: PT_NOTE first (as some QEMU docs suggest) ===
data.extend(le32(4))        # p_type = PT_NOTE
data.extend(le32(4))        # p_flags = PF_R
data.extend(le64(0x80))   # p_offset
data.extend(le64(0x80))   # p_vaddr
data.extend(le64(0x80))   # p_paddr
data.extend(le64(32))      # p_filesz
data.extend(le64(32))      # p_memsz
data.extend(le64(4))       # p_align

# === Program Header 2: PT_LOAD for code ===
data.extend(le32(1))        # p_type = PT_LOAD
data.extend(le32(5))       # p_flags = PF_R | PF_X
data.extend(le64(0x1000))  # p_offset
data.extend(le64(0x100000))# p_vaddr
data.extend(le64(0x100000))# p_paddr
data.extend(le64(0x1000)) # p_filesz
data.extend(le64(0x1000)) # p_memsz
data.extend(le64(0x1000)) # p_align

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
print(f"PH count: {struct.unpack('<H', d[54:56])[0]}")

print("\n=== PVH Note at 0x80 ===")
note = d[0x80:0xA4]
print(f"namesz: {struct.unpack('<I', note[0:4])[0]}")
print(f"descsz: {struct.unpack('<I', note[4:8])[0]}")
print(f"type: {struct.unpack('<I', note[8:12])[0]:#x}")
print(f"entry: {struct.unpack('<Q', note[20:28])[0]:#x}")

# Calculate where PHs start (after ELF header = 64)
ph_start = 64
print(f"\n=== PH1 (PT_NOTE) at {ph_start:#x} ===")
ph1 = d[ph_start:ph_start+56]
print(f"type: {struct.unpack('<I', ph1[0:4])[0]}")
print(f"offset: {struct.unpack('<Q', ph1[8:16])[0]:#x}")

ph2_start = ph_start + 56
print(f"\n=== PH2 (PT_LOAD) at {ph2_start:#x} ===")
ph2 = d[ph2_start:ph2_start+56]
print(f"type: {struct.unpack('<I', ph2[0:4])[0]}")
print(f"offset: {struct.unpack('<Q', ph2[8:16])[0]:#x}")
print(f"vaddr: {struct.unpack('<Q', ph2[16:24])[0]:#x}")

print(f"\n=== Code at 0x1000 ===")
print(f"First bytes: {d[0x1000:0x1010].hex()}")
