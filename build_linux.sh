#!/bin/bash
# ANKH Kernel Build Script - Run on Linux or WSL with proper tools
# This script builds the kernel and creates a bootable image

set -e

echo "=== ANKH Kernel Build Script ==="

# Build kernel
echo "[1/5] Building kernel..."
cargo build --release --target x86_64-unknown-none

# Check for x86_64-linux-gnu tools
if command -v x86_64-linux-gnu-gcc &> /dev/null; then
    echo "[2/5] Found cross-compiler, building boot stub..."
    x86_64-linux-gnu-gcc -c -ffreestanding -fno-pie -m64 -o target/entry.o src/arch/boot/entry.S
    # This would require linking the object file properly
fi

# Create boot directory
echo "[3/5] Creating boot structure..."
mkdir -p iso/boot/grub

# Copy kernel
cp target/x86_64-unknown-none/release/ankh iso/boot/ankh

# Create GRUB config
cat > iso/boot/grub/grub.cfg << 'EOF'
set timeout=0
menuentry "ANKH Kernel" {
    multiboot2 /boot/ankh
    boot
}
EOF

# Create ISO if tools available
echo "[4/5] Creating bootable image..."
if command -v grub-mkrescue &> /dev/null; then
    grub-mkrescue -o ankh.iso iso
    echo "Created: ankh.iso"
elif command -v xorriso &> /dev/null; then
    # Alternative: use xorriso
    xorriso -as mkisofs -b boot/grub/i386-pc/eltorito.img -no-emul-boot \
        -boot-load-size 4 -boot-info-table \
        -o ankh.iso iso
    echo "Created: ankh.iso"
else
    echo "WARNING: No ISO creation tools (grub-mkrescue, xorriso)"
    echo "Kernel is at: iso/boot/ankh"
fi

# Also create a simple raw image for QEMU -kernel option
echo "[5/5] Creating raw kernel image..."
cp target/x86_64-unknown-none/release/ankh ankh_kernel.bin
echo "Created: ankh_kernel.bin"

echo ""
echo "=== Build Complete ==="
echo ""
echo "To test in QEMU:"
echo "  # With ISO (requires bootloader):"
echo "  qemu-system-x86_64 -cdrom ankh.iso -m 256M"
echo ""
echo "  # With raw kernel (PVH mode):"
echo "  qemu-system-x86_64 -kernel ankh_kernel.bin -m 256M -nographic"
echo ""
echo "  # Or try different machine type:"
echo "  qemu-system-x86_64 -machine type=pc-i440fx-3.1 -kernel ankh_kernel.bin -m 256M"
