#!/bin/bash
# ANKH Kernel Build Script with Limine Bootloader
# Run this on Linux or WSL

set -e

echo "=== ANKH Kernel Build with Limine ==="

# Check for required tools
MISSING_TOOLS=()
for tool in curl xorriso; do
    if ! command -v $tool &> /dev/null; then
        MISSING_TOOLS+=($tool)
    fi
done

if [ ${#MISSING_TOOLS[@]} -gt 0 ]; then
    echo "ERROR: Missing tools: ${MISSING_TOOLS[*]}"
    echo "Install with: sudo apt-get install curl xorriso"
    exit 1
fi

# Download Limine
LIMINE_VERSION="v5.20241031.0"
LIMINE_URL="https://github.com/limine-bootloader/limine/releases/download/${LIMINE_VERSION}/limine-${LIMINE_VERSION#v}-bin.zip"

echo "[1/5] Downloading Limine..."
if [ ! -f limine.zip ]; then
    curl -L -o limine.zip "$LIMINE_URL" || exit 1
fi

# Extract Limine
echo "[2/5] Extracting Limine..."
rm -rf limine_bin limine_cfg
mkdir -p limine_bin limine_cfg
unzip -o limine.zip -d limine_bin/ 2>/dev/null || {
    # Try different archive format
    cd limine_bin
    if [ -f limine*.tar.gz ]; then
        tar -xzf limine*.tar.gz
    fi
    cd ..
}

# Find limine executables
LIMINE_ISO=$(find limine_bin -name "limine-iso*" -type f 2>/dev/null | head -1)
LIMINE_SYS=$(find limine_bin -name "limine-sys*" -type f 2>/dev/null | head -1)

if [ -z "$LIMINE_ISO" ] || [ -z "$LIMINE_SYS" ]; then
    echo "ERROR: Could not find limine executables"
    ls -la limine_bin/
    exit 1
fi

chmod +x "$LIMINE_ISO" "$LIMINE_SYS"

# Build kernel
echo "[3/5] Building kernel..."
cargo build --release --target x86_64-unknown-none

# Create ISO structure
echo "[4/5] Creating ISO structure..."
rm -rf iso_root
mkdir -p iso_root/boot

# Copy kernel
cp target/x86_64-unknown-none/release/ankh iso_root/boot/ankh

# Copy Limine files
cp limine_bin/limine-*.sys iso_root/boot/ || true
cp limine_bin/limine-*.efi iso_root/boot/ 2>/dev/null || true

# Copy config
cp limine.cfg iso_root/boot/

# Create ISO
echo "[5/5] Creating bootable ISO..."
"$LIMINE_ISO" -o ankh.iso iso_root/ || {
    # Fallback: create ISO without Limine
    echo "Trying alternate method..."
    xorriso -as mkisofs \
        -b boot/limine-*.sys \
        -no-emul-boot \
        -boot-load-size 4 \
        -boot-info-table \
        -eltorito-alt-boot \
        -e boot/limine-*.efi \
        -no-emul-boot \
        -o ankh.iso \
        iso_root/ 2>/dev/null || {
        # Simple ISO
        xorriso -as mkisofs -o ankh.iso iso_root/
    }
}

echo ""
echo "=== Build Complete ==="
echo ""
echo "Files created:"
ls -lh ankh.iso target/x86_64-unknown-none/release/ankh
echo ""
echo "To test:"
echo "  qemu-system-x86_64 -cdrom ankh.iso -m 256M -nographic"
echo ""
echo "Or use limine-deploy on a USB drive:"
echo "  sudo ./limine_bin/limine-sys-linux-x86_64 deploy /dev/sdX"
