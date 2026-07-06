import struct, sys

with open(sys.argv[1], 'rb') as f:
    data = f.read()

# Search for the Xen note: namesz=4, descsz=4, type=18, name='Xen'
idx = data.find(b'Xen\x00')
if idx >= 0:
    print('Found "Xen" at file offset 0x%x' % idx)
    note_start = idx - 12
    namesz, descsz, ntype = struct.unpack('<III', data[note_start:note_start+12])
    print('  namesz=%d, descsz=%d, type=%d' % (namesz, descsz, ntype))
    desc_offset = idx + 4  # name padded to 4 bytes
    entry = struct.unpack('<I', data[desc_offset:desc_offset+4])[0]
    print('  entry = 0x%08x' % entry)
else:
    print('No Xen note found')

# Also try readelf if available
import subprocess
try:
    result = subprocess.run(['llvm-readobj', '-n', sys.argv[1]], capture_output=True, text=True)
    if result.returncode == 0:
        print(result.stdout)
    else:
        # try readelf
        result = subprocess.run(['readelf', '-n', sys.argv[1]], capture_output=True, text=True)
        if result.returncode == 0:
            print(result.stdout)
except:
    pass
