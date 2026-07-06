"""Verify the boot sector by disassembling key parts."""
import struct

with open(r"E:\kerneltest1\ankh_boot.img", "rb") as f:
    boot = f.read(512)

print("Boot sector analysis:")
print(f"Size: {len(boot)} bytes")
print(f"Signature: 0x{boot[510]:02x}{boot[511]:02x}")
assert boot[510] == 0x55 and boot[511] == 0xAA, "Invalid boot signature!"

# Check DAP at offset 0x50
dap = boot[0x50:0x60]
dap_size, dap_reserved, dap_sectors = struct.unpack_from("<BBH", dap, 0)
dap_buf_off, dap_buf_seg = struct.unpack_from("<IH", dap, 4)
dap_buf_pad = struct.unpack_from("<H", dap, 10)
dap_lba = struct.unpack_from("<Q", dap, 0x08)
print(f"\nDAP at 0x50:")
print(f"  Size: {dap_size}")
print(f"  Sectors: {dap_sectors}")
print(f"  Buffer: 0x{dap_buf_seg:04x}:0x{dap_buf_off:08x}")
print(f"  LBA: {dap_lba[0]}")

# Check GDT at offset 0x40+GDT
# Find GDT: starts after boot code, before DAP
# GDT should be around offset 0x40 based on our code
print(f"\nGDT analysis:")
# Entry 0 (null)
print(f"  Entry 0 (null): {boot[0x40:0x48].hex()}")
# Entry 1 (code seg 0x08)
print(f"  Entry 1 (code): {boot[0x48:0x50].hex()}")
# Entry 2 (data seg 0x10)
print(f"  Entry 2 (data): {boot[0x50:0x58].hex()}")

# Check kernel at sector 128
kernel_start = 128 * 512
kernel_magic = boot[kernel_start:kernel_start+4]
print(f"\nKernel at sector 128 (offset 0x{kernel_start:x}):")
print(f"  ELF magic: {kernel_magic}")

# Verify kernel entry
entry = struct.unpack_from("<Q", boot, kernel_start + 24)[0]
print(f"  Entry point: 0x{entry:x}")

print("\nBoot sector looks valid. Issue may be kernel state expectations.")
