#!/bin/bash
set -e

KERNEL_SRC="/mnt/e/vmtest/kerneltest1/target/x86_64-unknown-none/release/ankh"
ISO_DIR="/tmp/ankh_iso_final"
OUT_ISO="/mnt/e/vmtest/kerneltest1/ankh_final_test.iso"

rm -rf "$ISO_DIR"
mkdir -p "$ISO_DIR/boot/grub/i386-pc"
cp "$KERNEL_SRC" "$ISO_DIR/boot/ankh"

cat > "$ISO_DIR/boot/grub/grub.cfg" << 'GRUBEOF'
set timeout=0
set default=0
menuentry "ANKH Kernel" {
    multiboot /boot/ankh
    boot
}
GRUBEOF

# Copy GRUB i386-pc boot modules needed for multiboot
cp /usr/lib/grub/i386-pc/eltorito_img.bin "$ISO_DIR/boot/grub/i386-pc/" 2>/dev/null || true
cp /usr/lib/grub/i386-pc/cdimage.img "$ISO_DIR/boot/grub/i386-pc/" 2>/dev/null || true
cp /usr/lib/grub/i386-pc/boot_hybrid.img "$ISO_DIR/boot/grub/i386-pc/" 2>/dev/null || true

# Generate core.img with multiboot support
grub-mkimage -O i386-pc \
    -o "$ISO_DIR/boot/grub/i386-pc/core.img" \
    -p '(hd0)/boot/grub' \
    biosdisk iso9660 multiboot 2>&1

# Create El Torito boot catalog
echo "Creating ISO with xorriso..."
xorriso -as mkisofs \
    -r -J \
    -c boot/grub/i386-pc/boot.cat \
    -b boot/grub/i386-pc/eltorito_img.bin \
    -no-emul-boot \
    -boot-load-size 4 \
    -boot-info-table \
    -eltorito-boot boot/grub/i386-pc/cdimage.img \
    -no-emul-boot \
    -boot-load-size 4 \
    -boot-load-size 4096 \
    -o "$OUT_ISO" \
    "$ISO_DIR" 2>&1

echo "ISO created: $(ls -la $OUT_ISO)"
