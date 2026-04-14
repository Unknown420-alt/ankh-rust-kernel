import sys

with open(sys.argv[1] if len(sys.argv) > 1 else "target/x86_64-unknown-none/release/ankh", "r+b") as f:
    # Zero out e_shoff (section header offset) at 0x28
    # Set e_shnum (number of section headers) to 0 at 0x38
    # Set e_shstrndx to 0 at 0x3a
    f.seek(0x28)
    f.write(b'\x00\x00\x00\x00\x00\x00\x00\x00')  # e_shoff = 0
    f.seek(0x38)
    f.write(b'\x00\x00')  # e_shnum = 0
    f.seek(0x3a)
    f.write(b'\x00\x00')  # e_shstrndx = 0
    print("[*] Removed section headers")

remove_sections.py
