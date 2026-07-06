import subprocess

with open(r"D:\kerneltest1\grub_test.cfg", "w") as f:
    f.write("""serial --speed=115200 --unit=0 --word=8 --parity=no --stop=1
terminal_input serial console
terminal_output serial console
set timeout=0
set default=0
set debug=all
menuentry "ANKH" {
    multiboot /boot/ankh
    boot
}
""")

result = subprocess.run(["wsl", "bash", "-c", """
set -e
rm -rf /tmp/test_iso
mkdir -p /tmp/test_iso/boot/grub
cp /mnt/d/kerneltest1/target/x86_64-unknown-none/release/ankh /tmp/test_iso/boot/ankh
cp /mnt/d/kerneltest1/grub_test.cfg /tmp/test_iso/boot/grub/grub.cfg
grub-mkrescue -o /mnt/d/kerneltest1/ankh_debug.iso /tmp/test_iso 2>&1
echo "DONE: $(stat -c%s /mnt/d/kerneltest1/ankh_debug.iso)"
"""], capture_output=True, text=True, timeout=120)
print("RC:", result.returncode)
print(result.stdout[-200:] if result.stdout else "")
