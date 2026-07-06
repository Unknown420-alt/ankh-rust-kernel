import subprocess, time, os

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
DISK = r"E:\kerneltest1\ankh_boot.img"
LOG = r"E:\kerneltest1\qemu_full2.log"
DBG = r"E:\kerneltest1\qemu_full2_debug.log"

if os.path.exists(LOG): os.remove(LOG)
if os.path.exists(DBG): os.remove(DBG)

cmd = [QEMU, "-drive", "file=%s,format=raw" % DISK, "-m", "256M",
       "-nographic", "-no-reboot", "-serial", "file:%s" % LOG,
       "-display", "none", "-no-shutdown",
       "-d", "int,guest_errors", "-D", DBG]

print("Running QEMU with debug...")
proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
time.sleep(8)
proc.terminate()
proc.wait(timeout=5)

with open(LOG, "rb") as f:
    raw = f.read()
idx = raw.find(b"Booting from Hard Disk")
if idx >= 0:
    after = raw[idx+22:idx+60]
    print(f"After boot: {after}")

with open(DBG, "r", errors="replace") as f:
    dbg = f.read()
exc = [l for l in dbg.split("\n") if "exception" in l.lower() or "triple" in l.lower()]
print(f"Exceptions: {len(exc)}")
for l in exc[:5]:
    print(f"  {l[:100]}")

# Check for EIP near kernel
import re
eips = re.findall(r"EIP=([0-9a-fA-F]+)", dbg)
kernel_eips = [e for e in eips if int(e, 16) >= 0x100000]
print(f"EIP values >= 0x100000: {len(kernel_eips)}")
if kernel_eips:
    for e in kernel_eips[:5]:
        print(f"  EIP=0x{e}")
