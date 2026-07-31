import struct

# Create a simple kernel with PVH note
kernel = bytearray(0x30000)

# Write PVH note at offset 0x20000 in the kernel bytearray
struct.pack_into('<I', kernel, 0x20000, 5)
struct.pack_into('<I', kernel, 0x20004, 16)
struct.pack_into('<I', kernel, 0x20008, 0x200)
kernel[0x2000c:0x20011] = b'Linux'
kernel[0x20011:0x20014] = b'\x00\x00\x00'
struct.pack_into('<Q', kernel, 0x20014, 0x100000)
struct.pack_into('<Q', kernel, 0x2001c, 0)

# Create ELF header
eh = bytearray(64)
eh[0:4] = b'\x7fELF'
eh[4] = 2
eh[5] = 1
eh[6] = 1
eh[16:18] = struct.pack('<H', 2)
eh[18:20] = struct.pack('<H', 0x3E)
eh[24:32] = struct.pack('<Q', 0x100000)
eh[32:40] = struct.pack('<Q', 64)
eh[52:54] = struct.pack('<H', 64)
eh[54:56] = struct.pack('<H', 56)
eh[56:58] = struct.pack('<H', 2)

# Program headers
ph1 = bytearray(56)
ph1[0:4] = struct.pack('<I', 1)
ph1[4:8] = struct.pack('<I', 7)
ph1[8:16] = struct.pack('<Q', 0)
ph1[16:24] = struct.pack('<Q', 0x100000)
ph1[24:32] = struct.pack('<Q', 0x100000)
ph1[32:40] = struct.pack('<Q', 0x20000)
ph1[40:48] = struct.pack('<Q', 0x20000)
ph1[48:56] = struct.pack('<Q', 0x1000)

# Calculate file offset for PVH note
# ELF header (64) + program headers (112) = 176 bytes before kernel code
# PVH note at offset 0x20000 in kernel = offset 0x20000 + 176 - 0x10000 = 0x100B0 in file
# But we want it at a fixed offset. Let's put it at offset 0x20000 in the file directly.

# Actually, the kernel code starts at offset 176 in the file
# So the PVH note at offset 0x20000 in the kernel bytearray is at offset 0x20000 + 176 - 0x10000 = 0x100B0

# Let's recalculate: the LOAD segment starts at file offset 0
# So kernel bytearray offset 0x20000 = file offset 0x20000
ph2 = bytearray(56)
ph2[0:4] = struct.pack('<I', 4)
ph2[4:8] = struct.pack('<I', 4)
ph2[8:16] = struct.pack('<Q', 0x20000)  # offset in file
ph2[16:24] = struct.pack('<Q', 0x100000 + 0x20000)  # vaddr
ph2[24:32] = struct.pack('<Q', 0x100000 + 0x20000)  # paddr
ph2[32:40] = struct.pack('<Q', 36)
ph2[40:48] = struct.pack('<Q', 36)
ph2[48:56] = struct.pack('<Q', 4)

# Combine: ELF header + program headers + kernel code
out = bytes(eh) + bytes(ph1) + bytes(ph2) + bytes(kernel)

with open(r'D:\kerneltest1\pvh_test5.bin', 'wb') as f:
    f.write(out)

# Verify
with open(r'D:\kerneltest1\pvh_test5.bin', 'rb') as f:
    d = f.read()

noff = 0x20000
ns = struct.unpack_from('<I', d, noff)[0]
ds = struct.unpack_from('<I', d, noff+4)[0]
nt = struct.unpack_from('<I', d, noff+8)[0]
nm = d[noff+12:noff+12+ns]
print(f'PVH note at file offset 0x{noff:x}: namesz={ns} descsz={ds} type=0x{nt:x} name={nm}')
print(f'PVH entry: 0x{struct.unpack_from("<Q", d, noff+20)[0]:x}')
print(f'ELF entry: 0x{struct.pack("<Q", 0x100000).hex()}')
print(f'File size: {len(d)} bytes')
