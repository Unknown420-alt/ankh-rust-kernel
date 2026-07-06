"""Verify boot sector layout."""
import struct

with open(r"E:\kerneltest1\ankh_boot.img", "rb") as f:
    boot = f.read(512)

print(f"Boot sector signature: 0x{boot[510]:02x}{boot[511]:02x}")

# GDT at 0x190
print(f"\nGDT at offset 0x190:")
for i in range(4):
    off = 0x190 + i * 8
    entry = boot[off:off+8]
    print(f"  Entry {i} (sel 0x{i*8:02x}): {entry.hex()}")

# GDTR at 0x1C0
gdtr_limit = struct.unpack_from("<H", boot, 0x1C0)[0]
gdtr_base = struct.unpack_from("<I", boot, 0x1C2)[0]
print(f"\nGDTR at 0x1C0:")
print(f"  Limit: {gdtr_limit}")
print(f"  Base: 0x{gdtr_base:x}")
print(f"  Expected base: 0x{0x7C00 + 0x190:x}")

# DAP at 0x1B0
print(f"\nDAP at 0x1B0:")
dap_size, dap_reserved, dap_sectors = struct.unpack_from("<BBH", boot, 0x1B0)
dap_buf_off = struct.unpack_from("<I", boot, 0x1B4)[0]
dap_buf_seg = struct.unpack_from("<H", boot, 0x1B8)[0]
dap_lba = struct.unpack_from("<Q", boot, 0x1B8)[0]
print(f"  Size: {dap_size}")
print(f"  Sectors: {dap_sectors}")
print(f"  Buffer: 0x{dap_buf_seg:04x}:0x{dap_buf_off:08x}")
print(f"  Physical: 0x{dap_buf_seg * 16 + dap_buf_off:x}")
print(f"  LBA: {dap_lba}")

# Show first 64 bytes of boot code
print(f"\nFirst 64 bytes of boot code:")
for i in range(0, 64, 16):
    hex_str = ' '.join(f'{b:02x}' for b in boot[i:i+16])
    print(f"  0x{i:02x}: {hex_str}")

# Disassemble the far jump at offset 0x26
print(f"\nFar jump at offset 0x26:")
jmp = boot[0x26:0x26+7]
selector = struct.unpack_from("<H", jmp, 5)[0]
offset = struct.unpack_from("<I", jmp, 1)[0]
print(f"  jmp 0x{selector:04x}:0x{offset:08x}")
