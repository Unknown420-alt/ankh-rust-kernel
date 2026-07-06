with open(r"E:\kerneltest1\qemu_boot.log", "rb") as f:
    raw = f.read()
print(f"Raw ({len(raw)} bytes): {raw}")
idx = raw.find(b"Booting from Hard Disk")
if idx >= 0:
    after = raw[idx+22:idx+100]
    print(f"\nAfter boot msg ({len(after)} bytes): {after}")
    print(f"Hex: {after.hex()}")
    # Check each byte
    for i, b in enumerate(after):
        print(f"  +{i}: 0x{b:02x} = {chr(b) if 32 <= b < 127 else '?'}")
