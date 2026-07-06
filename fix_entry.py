import struct
with open(r'D:\kerneltest1\boot32_elf.bin', 'rb') as f:
    data = bytearray(f.read())
print(f'Old entry: 0x{struct.unpack_from("<I", data, 24)[0]:x}')
struct.pack_into('<I', data, 24, 0x1000C)  # Skip 12-byte multiboot header
print(f'New entry: 0x{struct.unpack_from("<I", data, 24)[0]:x}')
with open(r'D:\kerneltest1\boot32_elf.bin', 'wb') as f:
    f.write(data)
print('Fixed entry point')
