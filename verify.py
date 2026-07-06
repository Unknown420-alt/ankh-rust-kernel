import struct
f = open(r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh', 'rb')
data = f.read()
f.close()
e = struct.unpack_from('<Q', data, 24)[0]
print(f'Entry: 0x{e:x}')
idx = data.find(b'\x36\x34')
print(f'64 marker at 0x{idx:x}' if idx >= 0 else '64 NOT FOUND')
idx2 = data.find(b'BOOT')
print(f'BOOT string at 0x{idx2:x}' if idx2 >= 0 else 'BOOT NOT FOUND')
idx3 = data.find(bytes([0x02, 0xB0, 0xAD, 0x1B]))
print(f'mb1 magic at 0x{idx3:x}' if idx3 >= 0 else 'mb1 NOT FOUND')
# Check file size
print(f'File size: {len(data)}')
