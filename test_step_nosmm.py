"""Test step 3 with SMM disabled."""
import subprocess, time, os

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
DISK = r"E:\kerneltest1\ankh_step.img"
LOG = r"E:\kerneltest1\qemu_step_nosmm.log"
DBG = r"E:\kerneltest1\qemu_step_nosmm_debug.log"

if os.path.exists(LOG): os.remove(LOG)
if os.path.exists(DBG): os.remove(DBG)

cmd = [QEMU, "-drive", f"file={DISK},format=raw", "-m", "256M",
       "-nographic", "-serial", f"file:{LOG}", "-display", "none",
       "-no-shutdown", "-no-reboot", "-machine", "smm=off",
       "-d", "int,cpu_reset", "-D", DBG]

print("Testing step 3 with SMM disabled...")
proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
time.sleep(3)
proc.terminate()
proc.wait(timeout=5)

with open(LOG) as f:
    log = f.read()
print(f"Serial: {repr(log[-200:])}")

# Check debug log for exceptions
with open(DBG, "r", errors="replace") as f:
    dbg = f.read()
exc_lines = [l for l in dbg.split("\n") if "exception" in l.lower() or "triple" in l.lower()]
print(f"Exceptions: {len(exc_lines)}")
for l in exc_lines[:5]:
    print(f"  {l[:120]}")
