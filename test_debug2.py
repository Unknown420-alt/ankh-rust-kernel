"""Test with QEMU debug to see what's happening at CPU level."""
import subprocess
import time
import os

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
DISK = r"E:\kerneltest1\ankh_boot.img"
LOG = r"E:\kerneltest1\qemu_debug3.log"

if os.path.exists(LOG):
    os.remove(LOG)

# Use -d to trace everything
SERIAL_LOG = r"E:\kerneltest1\qemu_boot.log"

cmd = [
    QEMU,
    "-drive", f"file={DISK},format=raw",
    "-m", "256M",
    "-nographic",
    "-no-reboot",
    "-serial", f"file:{SERIAL_LOG}",
    "-display", "none",
    "-no-shutdown",
    "-d", "int,guest_errors",
    "-D", LOG,
]

print(f"Running with debug logging...")
proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
time.sleep(3)

proc.terminate()
proc.wait(timeout=5)

# Read the debug log
with open(LOG, "r", errors="replace") as f:
    content = f.read()

# Find exception entries
lines = content.split("\n")
exception_lines = [l for l in lines if "exception" in l.lower() or "check_exception" in l.lower()]
print(f"\nException lines: {len(exception_lines)}")
for l in exception_lines[:10]:
    print(f"  {l[:120]}")

# Find EIP values near kernel
import re
eip_pattern = r"EIP=([0-9a-fA-F]{8,16})"
eips = re.findall(eip_pattern, content)
unique_eips = sorted(set(int(e, 16) for e in eips))

print(f"\nUnique EIP values ({len(unique_eips)}):")
for eip in unique_eips[:20]:
    region = "boot sector" if 0x7000 <= eip < 0x8000 else \
             "kernel" if 0x100000 <= eip < 0x200000 else \
             "SeaBIOS" if eip < 0x100000 else "unknown"
    print(f"  0x{eip:x} ({region})")

# Check CR0 values
cr0_pattern = r"CR0=([0-9a-fA-F]{8})"
cr0s = re.findall(cr0_pattern, content)
unique_cr0 = sorted(set(cr0s))
print(f"\nUnique CR0 values:")
for cr0 in unique_cr0[:10]:
    val = int(cr0, 16)
    flags = []
    if val & 1: flags.append("PE")
    if val & 2: flags.append("MP")
    if val & 4: flags.append("EM")
    if val & 8: flags.append("TS")
    if val & 0x80000000: flags.append("PG")
    print(f"  0x{cr0} ({', '.join(flags)})")
