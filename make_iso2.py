import subprocess

# Write grub.cfg
with open(r"D:\kerneltest1\grub_wsl.cfg", "w") as f:
    f.write("""set timeout=0
set default=0
serial --speed=115200 --unit=0 --word=8 --parity=no --stop=1
terminal_input serial console
terminal_output serial console
menuentry "ANKH Kernel" {
    multiboot2 /boot/ankh
    boot
}
""")

result = subprocess.run(["wsl", "bash", "-c", """
set -e
rm -rf /tmp/ankh_iso
mkdir -p /tmp/ankh_iso/boot/grub
cp /mnt/d/kerneltest1/target/x86_64-unknown-none/release/ankh /tmp/ankh_iso/boot/ankh
cp /mnt/d/kerneltest1/grub_wsl.cfg /tmp/ankh_iso/boot/grub/grub.cfg

# First create with grub-mkrescue
grub-mkrescue --modules="multiboot2 biosdisk part_msdos fat iso9660" \
    -o /mnt/d/kerneltest1/ankh_boot.iso /tmp/ankh_iso 2>&1

# Verify El Torito boot record (should be at sector 17)
python3 -c "
with open('/mnt/d/kerneltest1/ankh_boot.iso', 'rb') as f:
    # El Torito Boot Catalog is at LBA 17
    f.seek(17 * 2048)
    catalog = f.read(32)
    print(f'El Torito catalog: {catalog.hex()}')
    # Check for boot catalog validation entry
    if catalog[0] == 0x01:
        print('Boot catalog validation entry found')
    else:
        print(f'First byte: 0x{catalog[0]:02x} (expected 0x01)')
"

echo "ISO_SIZE=$(stat -c%s /mnt/d/kerneltest1/ankh_boot.iso 2>/dev/null)"
"""], capture_output=True, text=True, timeout=120)
print("STDOUT:", result.stdout[-1000:] if result.stdout else "empty")
print("STDERR:", result.stderr[-500:] if result.stderr else "empty")
print("RC:", result.returncode)
