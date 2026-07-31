import subprocess, time, os, re

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
KERNEL = r"E:\kerneltest1\target\x86_64-unknown-none\release\ankh"
LOG = r"E:\kerneltest1\qemu_kdir.log"
DBG = r"E:\kerneltest1\qemu_kdir_debug.log"

if os.path.exists(LOG): os.remove(LOG)
if os.path.exists(DBG): os.remove(DBG)

cmd = [QEMU, "-kernel", KERNEL, "-m", "256M", "-nographic",
       "-no-reboot", "-serial", "file:%s" % LOG, "-display", "none",
       "-no-shutdown", "-d", "int,guest_errors", "-D", DBG]

print("QEMU -kernel direct boot...")
proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
time.sleep(5)
proc.terminate()
proc.wait(timeout=5)

with open(LOG, "rb") as f:
    raw = f.read()
print(f"Serial ({len(raw)} bytes): {raw[-200:]}")

with open(DBG, "r", errors="replace") as f:
    dbg = f.read()
exc = [l for l in dbg.split("\n") if "exception" in l.lower()]
print(f"Exceptions: {len(exc)}")

eips = re.findall(r"EIP=([0-9a-fA-F]+)", dbg)
kernel_eips = [e for e in eips if int(e, 16) >= 0x100000]
print(f"EIP >= 0x100000: {len(kernel_eips)}")
for e in sorted(set(kernel_eips))[:10]:
    print(f"  EIP=0x{e}")
