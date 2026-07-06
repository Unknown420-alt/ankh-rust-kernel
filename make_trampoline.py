import struct

def sw(c):
    return bytes([0xB0, c, 0xEE, 0xB0, 0x0A, 0xEE])

code = bytearray()
code += struct.pack('<III', 0x1BADB002, 0x00000003, -(0x1BADB002 + 0x00000003) & 0xFFFFFFFF)
code += bytes([0xBA]) + struct.pack('<I', 0x3F8)
code += sw(ord('T'))

# Try wrmsr IMMEDIATELY - no page tables, no PAE
code += bytes([0x31, 0xC0, 0x31, 0xD2])  # xor eax,eax; xor edx,edx
code += bytes([0x0D]) + struct.pack('<I', 0x100)  # orl $0x100, %eax
code += bytes([0xB9]) + struct.pack('<I', 0xC0000080)  # movl $0xC0000080, %ecx
code += bytes([0x0F, 0x30])  # wrmsr
code += sw(ord('W'))

# Halt
code += bytes([0xF4])  # hlt
code += bytes([0xEB, 0xFC])  # jmp .

entry = 0x1000C
co = 84
eh = bytearray(52)
eh[0:4] = b'\x7fELF'
eh[4]=1; eh[5]=1; eh[6]=1
struct.pack_into('<H', eh, 16, 2)
struct.pack_into('<H', eh, 18, 3)
struct.pack_into('<I', eh, 20, 1)
struct.pack_into('<I', eh, 24, entry)
struct.pack_into('<I', eh, 28, 52)
struct.pack_into('<H', eh, 42, 32)
struct.pack_into('<H', eh, 44, 1)
ph = bytearray(32)
struct.pack_into('<I', ph, 0, 1)
struct.pack_into('<I', ph, 4, co)
struct.pack_into('<I', ph, 8, 0x10000)
struct.pack_into('<I', ph, 12, 0x10000)
struct.pack_into('<I', ph, 16, len(code))
struct.pack_into('<I', ph, 20, len(code))
struct.pack_into('<I', ph, 24, 7)
struct.pack_into('<I', ph, 28, 0x1000)

with open(r'D:\kerneltest1\boot32_elf.bin', 'wb') as f:
    f.write(bytes(eh) + bytes(ph) + code)
print(f'{len(code)} bytes')
