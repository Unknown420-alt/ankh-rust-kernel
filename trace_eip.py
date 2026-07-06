with open(r"E:\kerneltest1\qemu_debug.log", "r", errors="replace") as f:
    content = f.read()

# Search for EIP near 0x7C00 (our boot sector)
import re

# Find all unique EIP values near boot sector
pattern = r"EIP=([0-9a-fA-F]+)"
matches = re.findall(pattern, content)

boot_sector_eips = []
for m in matches:
    val = int(m, 16)
    if 0x7000 <= val <= 0x8000:
        boot_sector_eips.append(val)

print(f"EIP values in boot sector range (0x7000-0x8000): {len(boot_sector_eips)} occurrences")
if boot_sector_eips:
    # Show unique values
    unique = sorted(set(boot_sector_eips))
    print(f"Unique EIPs: {[hex(x) for x in unique[:30]]}")
    if len(unique) > 30:
        print(f"... and {len(unique) - 30} more")

# Also look for CS=0008 (our protected mode selector)
cs_0008 = content.count("CS =0008 ")
cs_001b = content.count("CS =001B ")
print(f"\nCS=0x0008 occurrences: {cs_0008}")
print(f"CS=0x001B occurrences: {cs_001b}")

# Look for CR0 with PG bit set (long mode)
cr0_pg = content.count("CR0=8")
cr0_pe = content.count("CR0=00000011")
print(f"CR0 with PG bit (8xxxxxxx): {cr0_pg}")
print(f"CR0 PE only (00000011): {cr0_pe}")

# Check if we ever got to 0x100000 (kernel)
eip_100k = []
for m in matches:
    val = int(m, 16)
    if 0x100000 <= val <= 0x101000:
        eip_100k.append(val)
print(f"\nEIP near kernel (0x100000): {len(eip_100k)} occurrences")
if eip_100k:
    print(f"Values: {[hex(x) for x in sorted(set(eip_100k))[:10]]}")
