import struct

# Debug: create kernel step by step
kernel = bytearray(0x30000)
print(f'kernel size: {len(kernel)} bytes')

# Write PVH note at offset 0x20000
struct.pack_into('<I', kernel, 0x20000, 5)
struct.pack_into('<I', kernel, 0x20004, 16)
struct.pack_into('<I', kernel, 0x20008, 0x200)
kernel[0x2000c:0x20011] = b'Linux'
kernel[0x20011:0x20014] = b'\x00\x00\x00'
struct.pack_into('<Q', kernel, 0x20014, 0x100000)
struct.pack_into('<Q', kernel, 0x2001c, 0)

# Verify
ns = struct.unpack_from('<I', kernel, 0x20000)[0]
ds = struct.unpack_from('<I', kernel, 0x20004)[0]
nt = struct.unpack_from('<I', kernel, 0x20008)[0]
nm = kernel[0x2000c:0x2000c+ns]
entry = struct.unpack_from('<Q', kernel, 0x20014)[0]
print(f'In memory: namesz={ns} descsz={ds} type=0x{nt:x} name={nm} entry=0x{entry:x}')
# Check raw bytes
raw = kernel[0x20000:0x20024]
print('Raw:', ' '.join(hex(b) for b in raw))
