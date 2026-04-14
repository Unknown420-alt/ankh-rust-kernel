#!/bin/bash
# ANKH Kernel Build Script - builds and fixes for QEMU PVH boot

set -e

KERNEL="target/x86_64-unknown-none/release/ankh"

echo "[*] Building ANKH kernel..."
cargo build --release 2>&1 | tail -5

echo "[*] Applying PVH fixes..."

python3 << 'PYEOF'
import sys

with open('target/x86_64-unknown-none/release/ankh', 'r+b') as f:
    # 1. Fix the PVH note at 0xb0
    f.seek(0x18)
    entry = int.from_bytes(f.read(8), 'little')
    print(f'    Entry point: {entry:#x}')
    
    f.seek(0xb0 + 20)
    f.write(entry.to_bytes(8, 'little'))
    
    f.seek(0xb0 + 4)
    f.write((8).to_bytes(4, 'little'))
    print('    Fixed PVH note at 0xb0')
    
    # 2. Copy PVH note to 0x200
    f.seek(0xb0)
    pvh_note = f.read(32)
    f.seek(0x200)
    f.write(pvh_note)
    print('    Copied PVH note to 0x200')
    
    # 3. Fix PT_NOTE program header
    phdr = 0x40
    f.seek(phdr + 0)
    f.write((0x200).to_bytes(8, 'little'))
    f.seek(phdr + 8)
    f.write((0).to_bytes(8, 'little'))
    f.seek(phdr + 16)
    f.write((0).to_bytes(8, 'little'))
    f.seek(phdr + 32)
    f.write((0x30).to_bytes(8, 'little'))
    f.seek(phdr + 40)
    f.write((0).to_bytes(8, 'little'))
    f.seek(phdr + 48)
    f.write((0).to_bytes(4, 'little'))
    f.seek(phdr + 56)
    f.write((0).to_bytes(8, 'little'))
    print('    Fixed PT_NOTE program header')
    
    # 4. Remove section headers
    f.seek(0x28)
    f.write((0).to_bytes(8, 'little'))
    f.seek(0x38)
    f.write((0).to_bytes(2, 'little'))
    f.seek(0x3a)
    f.write((0).to_bytes(2, 'little'))
    print('    Removed section headers')

print('[+] PVH fixes applied')
PYEOF
