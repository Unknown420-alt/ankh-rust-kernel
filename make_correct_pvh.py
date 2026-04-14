#!/usr/bin/env python3
"""Create correct PVH kernel with note in PT_NOTE segment."""

OUT = "ankh_correct.bin"

def le16(v): return bytes([v & 0xFF, (v >> 8) & 0xFF])
def le32(v): return bytes([v & 0xFF, (v >> 8) & 0xFF, (v >> 16) & 0xFF, (v >> 24) & 0xFF])
def le64(v): return bytes([v & 0xFF, (v >> 8) & 0xFF, (v >> 16) & 0xFF, (v >> 24) & 0xFF,
                           (v >> 32) & 0xFF, (v >> 40) & 0xFF, (v >> 48) & 0xFF, (v >> 56) & 0xFF])

data = bytearray()

# === Layout ===
# 0x00-0x3F: ELF header (64 bytes)
# 0x40-0x77: PH1 (PT_NOTE) 
# 0x78-0xAF: PH2 (PT_LOAD)
# 0x100: PVH note (start of PT_NOTE segment)
# 0x1000: Code (start of PT_LOAD segment)

# === ELF e_ident (16 bytes) ===
data.extend(b'\x7fELF')
data.extend([2, 1, 1])  # 64-bit, little-endian, v1
data.extend([0] * 9)

# === ELF Header (48 bytes) ===
data.extend(le16(2))          # e_type = EXEC
data.extend(le16(0x3E))      # e_machine = x86-64
data.extend(le32(1))         # e_version
data.extend(le64(0x100000)) # e_entry = 0x100000
data.extend(le64(0x40))      # e_phoff = 0x40 (PHs after header)
data.extend(le64(0))         # e_shoff = 0
data.extend(le32(0))          # e_flags
data.extend(le16(64))        # e_ehsize
data.extend(le16(56))        # e_phentsize = 56
data.extend(le16(2))          # e_phnum = 2
data.extend(le16(0))          # e_shentsize
data.extend(le16(0))          # e_shnum

# === PH1: PT_NOTE at 0x40 (56 bytes) ===
data.extend(le32(4))          # p_type = PT_NOTE
data.extend(le32(4))          # p_flags = PF_R
data.extend(le64(0x100))     # p_offset = 0x100 (where note will be)
data.extend(le64(0x100))      # p_vaddr = 0x100
data.extend(le64(0x100))      # p_paddr = 0x100
data.extend(le64(32))         # p_filesz = 32
data.extend(le64(32))         # p_memsz = 32
data.extend(le64(4))           # p_align

# === PH2: PT_LOAD at 0x78 (56 bytes) ===
data.extend(le32(1))          # p_type = PT_LOAD
data.extend(le32(5))          # p_flags = PF_R | PF_X
data.extend(le64(0x1000))    # p_offset = 0x1000 (where code will be)
data.extend(le64(0x100000))   # p_vaddr = 0x100000
data.extend(le64(0x100000))   # p_paddr = 0x100000
data.extend(le64(0x1000))    # p_filesz = 4KB
data.extend(le64(0x1000))    # p_memsz = 4KB
data.extend(le64(0x1000))    # p_align = 4KB

# Pad to 0x100 where PVH note will be
while len(data) < 0x100:
    data.append(0)

# === PVH Note at 0x100 (32 bytes) ===
data.extend(le32(5))          # namesz = "Linux"
data.extend(le32(16))         # descsz = entry(8) + flags(8)
data.extend(le32(0x200))     # type = NT_X86_X86_64
data.extend(b'Linux\x00\x00\x00')  # name = "Linux" + padding
data.extend(le64(0x100000)) # entry = 0x100000
data.extend(le64(0))          # flags = 0

# Pad to 0x1000 where code will be
while len(data) < 0x1000:
    data.append(0)

# === Code at 0x1000 (goes to 0x100000) ===
data.extend([0xF4, 0xEB, 0xFE])  # hlt; jmp $
while len(data) < 0x2000:
    data.append(0x90)

with open(OUT, 'wb') as f:
    f.write(data)

print(f"Created: {OUT} ({len(data)} bytes)")

# Verify
with open(OUT, 'rb') as f:
    d = f.read()

print("\n=== Verification ===")
print(f"ELF magic: {d[0:4]}")
print(f"Entry: {int.from_bytes(d[24:32], 'little'):#x}")

# Check PVH note at 0x100
print("\n=== PVH Note at 0x100 ===")
note = d[0x100:0x120]
print(f"namesz: {int.from_bytes(note[0:4], 'little')}")
print(f"descsz: {int.from_bytes(note[4:8], 'little')}")
print(f"type: {int.from_bytes(note[8:12], 'little'):#x}")
print(f"entry: {int.from_bytes(note[20:28], 'little'):#x}")

print("\nTrying QEMU...")
