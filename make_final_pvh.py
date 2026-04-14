#!/usr/bin/env python3
"""Create minimal PVH kernel - manual byte construction."""

OUT = "ankh_final.bin"

def le16(v): return bytes([v & 0xFF, (v >> 8) & 0xFF])
def le32(v): return bytes([v & 0xFF, (v >> 8) & 0xFF, (v >> 16) & 0xFF, (v >> 24) & 0xFF])
def le64(v): return bytes([v & 0xFF, (v >> 8) & 0xFF, (v >> 16) & 0xFF, (v >> 24) & 0xFF,
                           (v >> 32) & 0xFF, (v >> 40) & 0xFF, (v >> 48) & 0xFF, (v >> 56) & 0xFF])

data = bytearray()

# === ELF e_ident (16 bytes) ===
data.extend(b'\x7fELF')     # magic
data.extend([2, 1, 1])     # class=64, data=little, version
data.extend([0] * 9)        # padding

# === ELF Header (48 bytes) ===
data.extend(le16(2))        # e_type = EXEC
data.extend(le16(0x3E))     # e_machine = x86-64
data.extend(le32(1))        # e_version
data.extend(le64(0x100000)) # e_entry
data.extend(le64(64))       # e_phoff
data.extend(le64(0))        # e_shoff
data.extend(le32(0))        # e_flags
data.extend(le16(64))       # e_ehsize
data.extend(le16(56))       # e_phentsize
data.extend(le16(2))        # e_phnum
data.extend(le16(0))        # e_shentsize
data.extend(le16(0))        # e_shnum

# === Program Header 1: PT_LOAD ===
data.extend(le32(1))        # p_type = PT_LOAD
data.extend(le32(5))        # p_flags = PF_R | PF_X
data.extend(le64(0x1000))   # p_offset
data.extend(le64(0x100000)) # p_vaddr
data.extend(le64(0x100000)) # p_paddr
data.extend(le64(0x1000))   # p_filesz
data.extend(le64(0x1000))   # p_memsz
data.extend(le64(0x1000))   # p_align

# === Program Header 2: PT_NOTE ===
data.extend(le32(4))        # p_type = PT_NOTE
data.extend(le32(4))        # p_flags = PF_R
data.extend(le64(0x80))     # p_offset
data.extend(le64(0x80))     # p_vaddr
data.extend(le64(0x80))     # p_paddr
data.extend(le64(32))       # p_filesz
data.extend(le64(32))       # p_memsz
data.extend(le64(4))        # p_align

# === Pad to 0x80 ===
while len(data) < 0x80:
    data.append(0)

# === PVH Note ===
data.extend(le32(5))        # namesz
data.extend(le32(16))       # descsz
data.extend(le32(0x200))    # type = NT_X86_X86_64
data.extend(b'Linux\x00\x00\x00')  # name (8 bytes)
data.extend(le64(0x100000)) # entry
data.extend(le64(0))        # flags

# === Pad to 0x1000 ===
while len(data) < 0x1000:
    data.append(0)

# === Code at 0x1000 (will be at 0x100000) ===
# Simple halt loop
data.extend([0xF4, 0xEB, 0xFE])  # hlt; jmp $
while len(data) < 0x2000:
    data.append(0x90)  # NOP padding

with open(OUT, 'wb') as f:
    f.write(data)

print(f"Created: {OUT} ({len(data)} bytes)")

# Verify
with open(OUT, 'rb') as f:
    d = f.read(256)

print("\n=== ELF Header ===")
print(f"Magic: {d[0:4]}")
print(f"Entry: {int.from_bytes(d[24:32], 'little'):#x}")

print("\n=== Program Headers ===")
for i in range(2):
    off = 64 + i * 56
    p_type = int.from_bytes(d[off:off+4], 'little')
    p_flags = int.from_bytes(d[off+4:off+8], 'little')
    p_offset = int.from_bytes(d[off+8:off+16], 'little')
    p_vaddr = int.from_bytes(d[off+16:off+24], 'little')
    print(f"PH{i}: type={p_type}, offset={p_offset:#x}, vaddr={p_vaddr:#x}")

print("\n=== PVH Note at 0x80 ===")
note = d[0x80:0xA0]
namesz = int.from_bytes(note[0:4], 'little')
descsz = int.from_bytes(note[4:8], 'little')
note_type = int.from_bytes(note[8:12], 'little')
name = note[12:20]
entry = int.from_bytes(note[20:28], 'little')
flags = int.from_bytes(note[28:36], 'little')
print(f"namesz={namesz}")
print(f"descsz={descsz}")
print(f"type={note_type:#x}")
print(f"name={name}")
print(f"entry={entry:#x}")
print(f"flags={flags}")

print("\n=== Code at 0x1000 ===")
code = d[0x1000:0x1010]
print(f"First bytes: {code.hex()}")
