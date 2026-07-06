import struct, subprocess, os

# Create a minimal multiboot2 ELF64 kernel
# Just writes "T" to serial port 0x3F8, then halts

# Build a tiny flat binary first
code = bytearray()

# Multiboot2 header (28 bytes)
mb2_header = struct.pack('<IIIIIII',
    0xe85250d6,  # magic
    0,           # arch: i386 protected mode
    28,          # header length
    -(0xe85250d6 + 28) & 0xFFFFFFFF,  # checksum
    0,           # type: end
    0,           # flags
    8,           # size
)

# Code: write 'K' to serial, then halt
# mov $0x3F8, %dx; mov $0x4B, %al; out %al, %dx; hlt; jmp .
code = bytearray([
    0xBA, 0xF8, 0x03,  # mov $0x3F8, %dx
    0xB0, 0x4B,        # mov $0x4B, %al  ('K')
    0xEE,              # out %al, %dx
    0xB0, 0x0A,        # mov $0x0A, %al  ('\n')
    0xEE,              # out %al, %dx
    0xF4,              # hlt
    0xEB, 0xFC,        # jmp . (relative to next instruction)
])

# Create ELF64
elf = bytearray()
# ELF header (64 bytes)
elf_header = bytearray(64)
elf_header[0:4] = b'\x7fELF'
elf_header[4] = 2    # 64-bit
elf_header[5] = 1    # little endian
elf_header[6] = 1    # ELF version
elf_header[7] = 0    # OS/ABI
struct.pack_into('<H', elf_header, 16, 2)    # ET_EXEC
struct.pack_into('<H', elf_header, 18, 0x3E) # AMD64
struct.pack_into('<I', elf_header, 20, 1)    # ELF version
struct.pack_into('<Q', elf_header, 24, 0x100000)  # entry point
struct.pack_into('<Q', elf_header, 32, 64)   # phoff
struct.pack_into('<Q', elf_header, 40, 0)    # shoff
struct.pack_into('<I', elf_header, 52, 64)   # ehsize
struct.pack_into('<H', elf_header, 54, 56)   # phentsize
struct.pack_into('<H', elf_header, 56, 1)    # phnum
struct.pack_into('<H', elf_header, 58, 64)   # shentsize
struct.pack_into('<H', elf_header, 60, 0)    # shnum

# Program header (56 bytes)
phdr = bytearray(56)
struct.pack_into('<I', phdr, 0, 1)     # PT_LOAD
struct.pack_into('<I', phdr, 4, 5)     # PF_R | PF_X
struct.pack_into('<Q', phdr, 8, 0x1000)    # offset (after ELF+phdr)
struct.pack_into('<Q', phdr, 16, 0x100000) # vaddr
struct.pack_into('<Q', phdr, 24, 0x100000) # paddr
struct.pack_into('<Q', phdr, 32, len(mb2_header) + len(code)) # filesz
struct.pack_into('<Q', phdr, 40, len(mb2_header) + len(code)) # memsz
struct.pack_into('<Q', phdr, 48, 0x1000)   # align

# Assemble ELF
elf = bytes(elf_header) + bytes(phdr) + mb2_header + code

out_path = r'D:\kerneltest1\tiny_test.elf'
with open(out_path, 'wb') as f:
    f.write(elf)

print(f"Created tiny test kernel: {len(elf)} bytes")
print(f"Entry: 0x100000, LOAD offset: 0x1000")
