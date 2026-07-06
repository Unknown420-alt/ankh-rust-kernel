#!/bin/bash
set -e

rm -rf /tmp/ankh_iso
mkdir -p /tmp/ankh_iso/boot/grub
cp /mnt/d/kerneltest1/target/x86_64-unknown-none/release/ankh /tmp/ankh_iso/boot/ankh

cat > /tmp/ankh_iso/boot/grub/grub.cfg << 'EOF'
set timeout=0
set default=0
menuentry "ANKH Kernel" {
    multiboot /boot/ankh
    boot
}
EOF

grub-mkrescue --modules="multiboot" \
    -o /mnt/d/kerneltest1/ankh_boot.iso /tmp/ankh_iso 2>&1

echo "ISO created"
