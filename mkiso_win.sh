#!/bin/bash
set -e
cd /mnt/e/vmtest/kerneltest1

rm -rf /tmp/ankh_iso
mkdir -p /tmp/ankh_iso/boot/grub
cp target/x86_64-unknown-none/release/ankh /tmp/ankh_iso/boot/ankh

cat > /tmp/ankh_iso/boot/grub/grub.cfg << 'GRUBEOF'
set timeout=0
set default=0
menuentry "ANKH Kernel" {
    multiboot /boot/ankh
    boot
}
GRUBEOF

grub-mkrescue --modules="multiboot" -o /mnt/e/vmtest/kerneltest1/ankh_gp_fix.iso /tmp/ankh_iso 2>&1
echo "ISO created: $(ls -la /mnt/e/vmtest/kerneltest1/ankh_gp_fix.iso)"
