#!/bin/bash
# Build and test ANKH Kernel using Docker
# This script creates a container with all needed tools

set -e

# Build the kernel
echo "=== Building ANKH Kernel ==="
cd /workspace

# Install build dependencies
apt-get update -qq
apt-get install -y -qq build-essential rustup grub-common xorriso > /dev/null 2>&1

# Add Rust target
rustup target add x86_64-unknown-none

# Build kernel
cargo build --release

# Create bootable ISO with GRUB
mkdir -p iso/boot/grub
cp target/release/ankh iso/boot/ankh

cat > iso/boot/grub/grub.cfg << 'EOF'
set timeout=0
menuentry "ANKH Kernel" {
    multiboot2 /boot/ankh
    boot
}
EOF

# Create ISO
xorriso -as mkisofs \
    -boot-load-size 4 \
    -boot-info-table \
    -r \
    -J \
    -o ankh.iso \
    iso

echo "=== ISO created: ankh.iso ==="

# Test with QEMU (if available)
if command -v qemu-system-x86_64 &> /dev/null; then
    echo "=== Testing with QEMU ==="
    qemu-system-x86_64 \
        -cdrom ankh.iso \
        -m 512 \
        -nographic \
        -no-reboot \
        -serial stdio || true
fi
