with open(r'E:\kerneltest1\limine-bios-cd.bin', 'rb') as f:
    data = f.read()
print(f'limine-bios-cd.bin size: {len(data)} bytes')
print(f'First 100 bytes hex: {data[:100].hex()}')
if data[510:512] == b'\x55\xaa':
    print('Format: Boot sector (MBR)')
else:
    print('Format: NOT a boot sector')
idx = data.find(b'LIMINE')
if idx >= 0:
    print(f'Found LIMINE at offset {idx}')
idx2 = data.find(b'limine')
if idx2 >= 0:
    print(f'Found limine at offset {idx2}')
# Check if it's an ISO9660
if data[0x8001:0x8006] == b'CD001':
    print('Format: ISO9660 CD-ROM')
    vol_id = data[0x8028:0x8067].decode('ascii', errors='replace').strip()
    print(f'Volume ID: {vol_id}')
