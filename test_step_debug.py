"""Test protected mode entry with detailed QEMU debug."""
import subprocess, time, os

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
DISK = r"E:\kerneltest1\ankh_step.img"  # From step 3
LOG = r"E:\kerneltest1\qemu_step_debug.log"

if os.path.exists(LOG):
    os.remove(LOG)

cmd = [QEMU, "-drive", f"file={DISK},format=raw", "-m", "256M",
       "-nographic", "-display", "none", "-no-shutdown", "-no-reboot",
       "-d", "int,cpu_reset", "-D", LOG]

proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
time.sleep(3)
proc.terminate()
proc.wait(timeout=5)

with open(LOG, "r", errors="replace") as f:
    content = f.read()

# Show lines with exception or reset
for line in content.split("\n"):
    if "exception" in line.lower() or "triple" in line.lower() or "check_exception" in line.lower():
        print(line[:150])

# Show last CPU state before first exception
lines = content.split("\n")
for i, line in enumerate(lines):
    if "check_exception" in line:
        print(f"\n=== CPU state before exception (line {i}) ===")
        for j in range(max(0, i-20), i):
            print(lines[j][:120])
        break
