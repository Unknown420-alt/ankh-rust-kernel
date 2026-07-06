import struct, sys

# Read the ANKH kernel ELF
with open(r"D:\kerneltest1\target\x86_64-unknown-none\release\ankh", "rb") as f:
    data = bytearray(f.read())

# Parse ELF header
e_phoff = struct.unpack_from("<Q", data, 32)[0]
e_phnum = struct.unpack_from("<H", data, 56)[0]

print(f"Original: {len(data)} bytes, phoff=0x{e_phoff:x}, phnum={e_phnum}")

# Find the LOAD segment and PVH note
load_seg = None
note_seg = None
for i in range(e_phnum):
    off = e_phoff + i * 56
    p_type = struct.unpack_from("<I", data, off)[0]
    p_offset = struct.unpack_from("<Q", data, off + 8)[0]
    p_vaddr = struct.unpack_from("<Q", data, off + 16)[0]
    p_filesz = struct.unpack_from("<Q", data, off + 32)[0]
    p_memsz = struct.unpack_from("<Q", data, off + 40)[0]
    p_align = struct.unpack_from("<Q", data, off + 48)[0]
    tname = {0: "NULL", 1: "LOAD", 4: "NOTE"}.get(p_type, hex(p_type))
    print(f"  PHDR[{i}]: type={tname} offset=0x{p_offset:x} vaddr=0x{p_vaddr:x} filesz=0x{p_filesz:x} memsz=0x{p_memsz:x}")
    if p_type == 1:
        load_seg = (off, p_offset, p_vaddr, p_filesz, p_memsz)
    elif p_type == 4:
        note_seg = (off, p_offset, p_vaddr, p_filesz)

if load_seg is None:
    print("ERROR: No LOAD segment found!")
    sys.exit(1)

ph_off, p_offset, p_vaddr, p_filesz, p_memsz = load_seg

# The LOAD segment starts at file offset 0x1000.
# We need to shift everything so it starts at offset 0.
# But the ELF header and program headers are BEFORE the LOAD segment.
# Solution: Create a new binary where the LOAD content is at offset 0,
# and the ELF headers + program headers follow.

# New layout:
# 0x0000: LOAD content (code + data)
# after LOAD: ELF header + program headers + padding

# Extract LOAD content
load_content = data[p_offset:p_offset + p_filesz]

# Pad to page boundary
load_content += b'\x00' * (0x1000 - len(load_content) % 0x1000) if len(load_content) % 0x1000 else b''

# Create new binary
new_data = bytearray()

# LOAD content first
new_data.extend(load_content)

# Pad to next page boundary for ELF headers
while len(new_data) % 0x1000:
    new_data.append(0)

# ELF header + program headers go here
elf_and_phdr_offset = len(new_data)

# Copy original ELF header
new_data.extend(data[0:64])

# Update ELF header: phoff points to where program headers are
struct.pack_into("<Q", new_data, elf_and_phdr_offset + 32, elf_and_phdr_offset + 64)

# Copy and fix program headers
new_phdr_offset = elf_and_phdr_offset + 64
for i in range(e_phnum):
    old_off = e_phoff + i * 56
    new_off = new_phdr_offset + i * 56

    p_type = struct.unpack_from("<I", data, old_off)[0]
    p_offset_orig = struct.unpack_from("<Q", data, old_off + 8)[0]
    p_vaddr = struct.unpack_from("<Q", data, old_off + 16)[0]
    p_filesz = struct.unpack_from("<Q", data, old_off + 32)[0]
    p_memsz = struct.unpack_from("<Q", data, old_off + 40)[0]
    p_align = struct.unpack_from("<Q", data, old_off + 48)[0]

    # Copy the original program header
    new_data.extend(data[old_off:old_off + 56])

    if p_type == 1:  # LOAD
        # Change offset to 0 (LOAD content starts at beginning of file)
        struct.pack_into("<Q", new_data, new_off + 8, 0)
        print(f"  Fixed LOAD offset: 0x{p_offset_orig:x} -> 0x0")
    elif p_type == 4:  # NOTE
        # Note segment offset needs to be recalculated relative to new file layout
        # Find the PVH note in the LOAD content
        linux_idx = load_content.find(b"Linux")
        if linux_idx >= 0:
            # The note starts 12 bytes before the "Linux" string
            note_start_in_load = linux_idx - 12
            struct.pack_into("<Q", new_data, new_off + 8, note_start_in_load)
            print(f"  Fixed NOTE offset -> 0x{note_start_in_load:x}")

out_path = r"D:\kerneltest1\ankh_pvh.bin"
with open(out_path, "wb") as f:
    f.write(new_data)

print(f"\nCreated PVH-bootable binary: {len(new_data)} bytes")

# Verify
with open(out_path, "rb") as f:
    verify = f.read()
v_phoff = struct.unpack_from("<Q", verify, 32)[0]
v_phnum = struct.unpack_from("<H", verify, 56)[0]
print(f"Verification: entry=0x{struct.unpack_from('<Q', verify, 24)[0]:x}")
for i in range(v_phnum):
    off = v_phoff + i * 56
    p_type = struct.unpack_from("<I", verify, off)[0]
    p_offset = struct.unpack_from("<Q", verify, off + 8)[0]
    p_vaddr = struct.unpack_from("<Q", verify, off + 16)[0]
    tname = {0: "NULL", 1: "LOAD", 4: "NOTE"}.get(p_type, hex(p_type))
    print(f"  PHDR[{i}]: type={tname} offset=0x{p_offset:x} vaddr=0x{p_vaddr:x}")
print(f"  First 2 bytes: {verify[0:2].hex()} (should be 891d for boot32)")
