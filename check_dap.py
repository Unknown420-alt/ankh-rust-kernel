import struct

with open(r"E:\kerneltest1\ankh_boot.img", "rb") as f:
    boot = f.read(512)

dap = boot[0x1B0:0x1C0]
print(f"DAP bytes: {dap.hex()}")
size, reserved, count = struct.unpack_from("<BBH", dap, 0)
buf_off, buf_seg = struct.unpack_from("<HH", dap, 4)
lba = struct.unpack_from("<Q", dap, 8)[0]
print(f"Size={size}, Reserved={reserved}, Count={count}")
print(f"Buffer offset=0x{buf_off:04x}, segment=0x{buf_seg:04x}")
print(f"Physical=0x{buf_seg * 16 + buf_off:x}")
print(f"LBA={lba}")

# Check GDTR
gdtr_limit = struct.unpack_from("<H", boot, 0x1C0)[0]
gdtr_base = struct.unpack_from("<I", boot, 0x1C2)[0]
print(f"\nGDTR: limit={gdtr_limit}, base=0x{gdtr_base:x}")
print(f"Expected base: 0x{0x7C00 + 0x190:x}")

# Check GDT
print(f"\nGDT entry 1 (code): {boot[0x198:0x1A0].hex()}")
print(f"GDT entry 2 (data): {boot[0x1A0:0x1A8].hex()}")
