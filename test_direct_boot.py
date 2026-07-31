"""Test QEMU -kernel direct boot."""
import subprocess
import time
import os

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
KERNEL = r"E:\kerneltest1\target\x86_64-unknown-none\release\ankh"
LOG = r"E:\kerneltest1\qemu_direct.log"

if os.path.exists(LOG):
    os.remove(LOG)

cmd = [
    QEMU,
    "-kernel", KERNEL,
    "-m", "256M",
    "-nographic",
    "-no-reboot",
    "-serial", f"file:{LOG}",
    "-display", "none",
    "-no-shutdown",
]

print(f"Testing QEMU -kernel direct boot...")
print(f"Command: {' '.join(cmd)}")

proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
time.sleep(5)

if proc.poll() is None:
    print(f"QEMU still running (good)")
    proc.terminate()
    proc.wait(timeout=5)
else:
    print(f"QEMU exited: code {proc.returncode}")

if os.path.exists(LOG):
    with open(LOG, "r", errors="replace") as f:
        log = f.read()
    print(f"\nSerial log ({len(log)} bytes):")
    print("=" * 50)
    for line in log.split("\n"):
        if line.strip():
            print(f"  {line}")
    print("=" * 50)
