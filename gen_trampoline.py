import struct

# 32-bit trampoline: page tables → PAE → LME → PG → jump to 0x100000
code = bytearray()

# Multiboot1 header
code += struct.pack('<III', 0x1BADB002, 0x00000003, -(0x1BADB002 + 0x00000003) & 0xFFFFFFFF)

# Save multiboot info
code += bytes([0x89, 0x1D]) + struct.pack('<I', 0x90000)

# Clear VM from EFLAGS (critical for wrmsr)
code += bytes([0x9C])  # pushfl
code += bytes([0x58])  # popl %eax
code += bytes([0x25]) + struct.pack('<I', 0xFFFCFFFF)  # andl ~0x30000 (clear VM+RF)
code += bytes([0x9D])  # popfl

# Zero page tables at 0x1000
code += bytes([0x31, 0xC0])
code += bytes([0xBF]) + struct.pack('<I', 0x1000)
code += bytes([0xB9]) + struct.pack('<I', 4096)
code += bytes([0xF3, 0xAB])

# PML4[0] = 0x2003
code += bytes([0xB8]) + struct.pack('<I', 0x2003) + bytes([0xA3]) + struct.pack('<I', 0x1000)
# PDPT[0] = 0x3003
code += bytes([0xB8]) + struct.pack('<I', 0x3003) + bytes([0xA3]) + struct.pack('<I', 0x2000)
# PD[0] = 0x83
code += bytes([0xB8]) + struct.pack('<I', 0x83) + bytes([0xA3]) + struct.pack('<I', 0x3000)
# PD[1] = 0x200083
code += bytes([0xB8]) + struct.pack('<I', 0x200083) + bytes([0xA3]) + struct.pack('<I', 0x3008)

# CR3
code += bytes([0xB8]) + struct.pack('<I', 0x1000) + bytes([0x0F, 0x22, 0xD8])

# PAE
code += bytes([0x0F, 0x20, 0xE0, 0x83, 0xC8, 0x20, 0x0F, 0x22, 0xE0])

# LME (EFER bit 8)
code += bytes([0xB9]) + struct.pack('<I', 0xC0000080)
code += bytes([0x0F, 0x32])  # rdmsr
code += bytes([0x0D]) + struct.pack('<I', 0x100)  # orl $0x100, %eax (LME)
code += bytes([0x0F, 0x30])  # wrmsr

# PG
code += bytes([0x0F, 0x20, 0xC0, 0x0D]) + struct.pack('<I', 0x80000000) + bytes([0x0F, 0x22, 0xC0])

# Jump to boot32 trampoline at 0x100000
code += bytes([0xEA]) + struct.pack('<I', 0x10000C) + struct.pack('<H', 0x08)

# Build ELF
entry = 0x100000 + 12
eh = bytearray(52)
eh[0:4] = b'\x7fELF'; eh[4]=1; eh[5]=1; eh[6]=1
struct.pack_into('<H', eh, 16, 2); struct.pack_into('<H', eh, 18, 3); struct.pack_into('<I', eh, 20, 1)
struct.pack_into('<I', eh, 24, entry); struct.pack_into('<I', eh, 28, 52)
struct.pack_into('<H', eh, 42, 32); struct.pack_into('<H', eh, 44, 1)
ph = bytearray(32)
struct.pack_into('<I', ph, 0, 1); struct.pack_into('<I', ph, 4, 84)
struct.pack_into('<I', ph, 8, 0x100000); struct.pack_into('<I', ph, 12, 0x100000)
struct.pack_into('<I', ph, 16, len(code)); struct.pack_into('<I', ph, 20, len(code))
struct.pack_into('<I', ph, 24, 7); struct.pack_into('<I', ph, 28, 0x1000)

with open(r'D:\kerneltest1\trampoline_elf.bin', 'wb') as f:
    f.write(bytes(eh) + bytes(ph) + code)
print(f'Trampoline: {len(eh)+len(ph)+len(code)} bytes, entry=0x{entry:x}')
