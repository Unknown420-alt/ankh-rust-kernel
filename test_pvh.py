import struct

# Create a proper PVH kernel
kernel = bytearray(0x30000)  # 192KB

# Entry code: write "HELLO\n" to serial port 0x3F8 and halt
code = bytes([
    0x66, 0xBA, 0xF8, 0x03,  # movw $0x3F8, %dx
    0xB0, ord('H'),           # movb 'H', %al
    0xEE,                     # outb %al, %dx
    0xB0, ord('E'),
    0xEE,
    0xB0, ord('L'),
    0xEE,
    0xB0, ord('L'),
    0xEE,
    0xB0, ord('O'),
    0xEE,
    0xB0, 0x0A,               # newline
    0xEE,
    0xF4,                     # hlt
    0xEB, 0xFC,               # jmp -2
])
kernel[0:0+len(code)] = code

# ELF64 header
eh = bytearray(64)
eh[0:4] = b'\x7fELF'
eh[4] = 2     # ELFCLASS64
eh[5] = 1     # ELFDATA2LSB
eh[6] = 1     # EV_CURRENT
eh[16:18] = struct.pack('<H', 2)   # ET_EXEC
eh[18:20] = struct.pack('<H', 0x3E) # EM_X86_64
eh[24:32] = struct.pack('<Q', 0x100000)  # entry
eh[32:40] = struct.pack('<Q', 64)   # phoff
eh[52:54] = struct.pack('<H', 64)   # ehsize
eh[54:56] = struct.pack('<H', 56)   # phentsize
eh[56:58] = struct.pack('<H', 2)    # phnum

# PT_LOAD
ph1 = bytearray(56)
ph1[0:4] = struct.pack('<I', 1)     # PT_LOAD
ph1[4:8] = struct.pack('<I', 7)     # PF_R|PF_W|PF_X
ph1[8:16] = struct.pack('<Q', 0)    # offset
ph1[16:24] = struct.pack('<Q', 0x100000)  # vaddr
ph1[24:32] = struct.pack('<Q', 0x100000)  # paddr
ph1[32:40] = struct.pack('<Q', 0x20000)   # filesz
ph1[40:48] = struct.pack('<Q', 0x20000)   # memsz
ph1[48:56] = struct.pack('<Q', 0x1000)    # align

# PVH note at offset 0x20000 (end of LOAD segment)
note_off = 0x20000
# namesz=5, descsz=16, type=0x200, name="Linux\0\0\0", entry=0x100000, flags=0
struct.pack_into('<I', kernel, note_off, 5)       # namesz
struct.pack_into('<I', kernel, note_off+4, 16)    # descsz
struct.pack_into('<I', kernel, note_off+8, 0x200)  # type
kernel[note_off+12:note_off+17] = b'Linux'
kernel[note_off+17:note_off+20] = b'\x00\x00\x00'
struct.pack_into('<Q', kernel, note_off+20, 0x100000)  # entry
struct.pack_into('<Q', kernel, note_off+28, 0)          # flags

# PT_NOTE pointing to the note data
ph2 = bytearray(56)
ph2[0:4] = struct.pack('<I', 4)     # PT_NOTE
ph2[4:8] = struct.pack('<I', 4)     # PF_R
ph2[8:16] = struct.pack('<Q', note_off)     # offset
ph2[16:24] = struct.pack('<Q', note_off)     # vaddr
ph2[24:32] = struct.pack('<Q', note_off)     # paddr
ph2[32:40] = struct.pack('<Q', 36)          # filesz
ph2[40:48] = struct.pack('<Q', 36)          # memsz
ph2[48:56] = struct.pack('<Q', 4)           # align

out = bytes(eh) + bytes(ph1) + bytes(ph2) + bytes(kernel[0x10000:])
with open(r'D:\kerneltest1\pvh_test3.bin', 'wb') as f:
    f.write(out)

# Verify
with open(r'D:\kerneltest1\pvh_test3.bin', 'rb') as f:
    d = f.read()

noff = 0x20000
ns = struct.unpack_from('<I', d, noff)[0]
ds = struct.unpack_from('<I', d, noff+4)[0]
nt = struct.unpack_from('<I', d, noff+8)[0]
nm = d[noff+12:noff+12+ns]
print(f'PVH note: namesz={ns} descsz={ds} type=0x{nt:x} name={nm}')
print(f'PVH entry: 0x{struct.unpack_from("<Q", d, noff+20)[0]:x}')
print(f'ELF entry: 0x{struct.unpack_from("<Q", d, 24)[0]:x}')
