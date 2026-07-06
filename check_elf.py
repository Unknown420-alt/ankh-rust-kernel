import struct
f = open(r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh', 'rb')
data = f.read()
f.close()
e_entry = struct.unpack_from('<Q', data, 24)[0]
e_phoff = struct.unpack_from('<Q', data, 32)[0]
e_phnum = struct.unpack_from('<H', data, 56)[0]
print(f'Entry: 0x{e_entry:x}')
print(f'PHdr: off=0x{e_phoff:x} n={e_phnum}')
for i in range(e_phnum):
    off = e_phoff + i * 56
    p_type = struct.unpack_from('<I', data, off)[0]
    p_offset = struct.unpack_from('<Q', data, off+8)[0]
    p_vaddr = struct.unpack_from('<Q', data, off+16)[0]
    p_filesz = struct.unpack_from('<Q', data, off+32)[0]
    tname = {0:'NULL',1:'LOAD',4:'NOTE'}.get(p_type, hex(p_type))
    print(f'  PH[{i}]: type={tname} off=0x{p_offset:x} vaddr=0x{p_vaddr:x} sz=0x{p_filesz:x}')
# Find multiboot1 header
for i in range(0, min(len(data), 0x8000), 4):
    if struct.unpack_from('<I', data, i)[0] == 0x1BADB002:
        print(f'mb1 at file offset 0x{i:x}')
        break
