import subprocess

# Write grub.cfg for test
with open(r"D:\kerneltest1\grub_test.cfg", "w") as f:
    f.write("""serial --speed=115200 --unit=0 --word=8 --parity=no --stop=1
terminal_input serial console
terminal_output serial console

set timeout=0
set default=0
set debug=all

menuentry "Test" {
    multiboot /boot/test_mb1.bin
    boot
}
""")

result = subprocess.run(["wsl", "bash", "-c", """
set -e
rm -rf /tmp/test_iso
mkdir -p /tmp/test_iso/boot/grub
cp /mnt/d/kerneltest1/test_mb1.bin /tmp/test_iso/boot/test_mb1.bin
cp /mnt/d/kerneltest1/grub_test.cfg /tmp/test_iso/boot/grub/grub.cfg

grub-mkrescue -o /mnt/d/kerneltest1/test_boot.iso /tmp/test_iso 2>&1
echo "DONE"

# Verify the kernel file is in the ISO
isoinfo -l -i /mnt/d/kerneltest1/test_boot.iso 2>/dev/null | grep -i "test_mb1" || echo "Kernel NOT found in ISO!"
"""], capture_output=True, text=True, timeout=60)
print("STDOUT:", result.stdout[-500:] if result.stdout else "empty")
print("STDERR:", result.stderr[-500:] if result.stderr else "empty")
print("RC:", result.returncode)
