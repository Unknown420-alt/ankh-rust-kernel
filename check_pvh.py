import struct

with open(r'D:\kerneltest1\ankh_pvh.bin', 'rb') as f:
    data = f.read()

e_phoff = struct.unpack_from('<Q', data, 32)[0]
e_phnum = struct.unpack_from('<H', data, 56)[0]
e_machine = struct.unpack_from('<H', data, 18)[0]
e_entry = struct.unpack_from('<Q', data, 24)[0]
print(f'e_phoff: 0x{e_phoff:x}, e_phnum: {e_phnum}')
print(f'e_machine: {e_machine} (3=EM_386)')
print(f'e_entry: 0x{e_entry:x}')

for i in range(e_phnum):
    off = e_phoff + i * 56
    p_type = struct.unpack_from('<I', data, off)[0]
    tname = {1:'LOAD',4:'NOTE'}.get(p_type, hex(p_type))
    p_offset = struct.unpack_from('<Q', data, off+8)[0]
    p_vaddr = struct.unpack_from('<Q', data, off+16)[0]
    p_filesz = struct.unpack_from('<Q', data, off+32)[0]
    print(f'  PHDR[{i}]: {tname} offset=0x{p_offset:x} vaddr=0x{p_vaddr:x} filesz=0x{p_filesz:x}')
    if p_type == 1:
        print(f'  First 16 bytes: {data[p_offset:p_offset+16].hex()}')

# Check original kernel
with open(r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh', 'rb') as f:
    orig = f.read()
e_phoff2 = struct.unpack_from('<Q', orig, 32)[0]
for i in range(struct.unpack_from('<H', orig, 56)[0]):
    off2 = e_phoff2 + i * 56
    if struct.unpack_from('<I', orig, off2)[0] == 1:
        p_off2 = struct.unpack_from('<Q', orig, off2+8)[0]
        print(f'Original LOAD first 16: {orig[p_off2:p_off2+16].hex()}')
        break
