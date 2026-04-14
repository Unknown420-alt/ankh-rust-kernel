#!/usr/bin/env bash
# ANKH Kernel Build Script
# Builds and fixes the kernel for QEMU PVH boot

set -e

echo "[*] Building ANKH kernel..."
cargo build --release

KERNEL_PATH="target/x86_64-unknown-none/release/ankh"

if [ -f "$KERNEL_PATH" ]; then
    echo "[*] Running PVH fix..."
    python3 fix_pvh_postbuild.py "$KERNEL_PATH"
    echo "[+] Build complete: $KERNEL_PATH"
else
    echo "[!] Kernel not found at $KERNEL_PATH"
    exit 1
fi
