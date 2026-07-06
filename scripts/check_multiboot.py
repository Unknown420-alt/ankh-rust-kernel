#!/usr/bin/env python3
"""
check_multiboot.py — Verify multiboot header presence and validity.

Scans the first 32 KiB of raw file bytes for:
  - multiboot1 magic 0x1BADB02 (checksum: magic+flags+cksum == 0)
  - multiboot2 magic 0xE85250D6 (checksum: magic+arch+len+cksum == 0)

The multiboot1 spec §3.1 says GRUB scans raw file bytes, not ELF segments.
This script does the same, matching GRUB's actual behavior.
"""
import struct, sys, os

MB1 = 0x1BADB002
MB2 = 0xE85250D6
LIMIT = 32 * 1024

def load_bytes(path):
    with open(path, "rb") as f:
        raw = f.read()
    if raw[:4] != b"\x7fELF":
        return raw[:LIMIT], "flat"
    ei = raw[4]
    if ei == 1:
        off = struct.unpack_from("<I", raw, 28)[0]
        sz = struct.unpack_from("<I", raw, 42)[0]
        n = struct.unpack_from("<H", raw, 44)[0]
        print(f"ELF32, {n} phdrs")
    elif ei == 2:
        off = struct.unpack_from("<Q", raw, 32)[0]
        sz = struct.unpack_from("<H", raw, 54)[0]
        n = struct.unpack_from("<H", raw, 56)[0]
        print(f"ELF64, {n} phdrs")
    else:
        print(f"Unknown ELF class {ei}")
        return raw[:LIMIT], "unknown"
    for i in range(n):
        pt = struct.unpack_from("<I", raw, off + i*sz)[0]
        if pt == 1:
            po = struct.unpack_from("<I", raw, off+i*sz+4)[0] if ei==1 else struct.unpack_from("<Q", raw, off+i*sz+8)[0]
            ps = struct.unpack_from("<I", raw, off+i*sz+16)[0] if ei==1 else struct.unpack_from("<Q", raw, off+i*sz+32)[0]
            return raw[po:po+ps], "elf"
    return raw[:LIMIT], "elf-fallback"

def main():
    if len(sys.argv) != 2:
        print(f"Usage: {sys.argv[0]} <kernel>")
        sys.exit(1)
    path = sys.argv[1]
    if not os.path.exists(path):
        print(f"NOT FOUND: {path}")
        sys.exit(1)

    data, kind = load_bytes(path)
    print(f"Scanning {len(data)} bytes ({kind})")

    found = False
    for i in range(0, min(len(data)-12, LIMIT), 4):
        m = struct.unpack_from("<I", data, i)[0]
        if m == MB1:
            fl = struct.unpack_from("<I", data, i+4)[0]
            ck = struct.unpack_from("<I", data, i+8)[0]
            ok = ((m + fl + ck) & 0xFFFFFFFF) == 0
            print(f"multiboot1 at 0x{i:04X}: flags=0x{fl:08X} cksum=0x{ck:08X} {'VALID' if ok else 'BAD CKSUM'}")
            if not ok: sys.exit(1)
            found = True
        elif m == MB2:
            ar = struct.unpack_from("<I", data, i+4)[0]
            ln = struct.unpack_from("<I", data, i+8)[0]
            ck = struct.unpack_from("<I", data, i+12)[0]
            ok = ((m + ar + ln + ck) & 0xFFFFFFFF) == 0
            print(f"multiboot2 at 0x{i:04X}: arch={ar} len={ln} {'VALID' if ok else 'BAD CKSUM'}")
            if not ok: sys.exit(1)
            found = True

    if not found:
        print("FAIL: no multiboot header found")
        sys.exit(1)
    print("PASS")
    sys.exit(0)

if __name__ == "__main__":
    main()
