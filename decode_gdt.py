with open(r"E:\kerneltest1\ankh_boot.img", "rb") as f:
    boot = f.read(512)

print("GDT at 0x190:")
for i in range(4):
    off = 0x190 + i * 8
    entry = boot[off:off+8]
    print(f"  Entry {i}: {entry.hex()}")

cs = boot[0x198:0x1A0]
limit_lo = int.from_bytes(cs[0:2], "little")
base_lo = int.from_bytes(cs[2:4], "little")
base_mid = cs[4]
access = cs[5]
flags = cs[6]
base_hi = cs[7]
limit_hi = flags & 0x0F
full_limit = (limit_hi << 16) | limit_lo
full_base = (base_hi << 24) | (base_mid << 16) | base_lo
g = (flags >> 7) & 1
d = (flags >> 6) & 1
l_val = (flags >> 5) & 1
print(f"\nCode segment decoded:")
print(f"  Base=0x{full_base:x}, Limit=0x{full_limit:x}")
print(f"  G={g}, D={d}, L={l_val}")
print(f"  Access=0x{access:02x}")
