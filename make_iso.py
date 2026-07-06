import subprocess

result = subprocess.run(["wsl", "bash", "-c", """
set -e
rm -rf /tmp/ankh_iso
mkdir -p /tmp/ankh_iso/boot/grub
cp /mnt/d/kerneltest1/target/x86_64-unknown-none/release/ankh /tmp/ankh_iso/boot/ankh
cp /mnt/d/kerneltest1/grub_wsl.cfg /tmp/ankh_iso/boot/grub/grub.cfg
cat /tmp/ankh_iso/boot/grub/grub.cfg
echo "---"
grub-mkrescue --modules="multiboot biosdisk part_msdos fat iso9660" \
    -o /mnt/d/kerneltest1/ankh_boot.iso /tmp/ankh_iso 2>&1
echo "ISO_SIZE=$(stat -c%s /mnt/d/kerneltest1/ankh_boot.iso 2>/dev/null)"
"""], capture_output=True, text=True, timeout=120)
print("STDOUT:", result.stdout[-500:] if result.stdout else "empty")
print("RC:", result.returncode)
