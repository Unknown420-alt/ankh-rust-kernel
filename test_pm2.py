import subprocess, time, os

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
OUTPUT = r"E:\kerneltest1\ankh_pm_test.img"
LOG = r"E:\kerneltest1\qemu_pm_test.log"

# Recreate the disk with the test code
import struct
code = bytearray()
code += b'\x31\xc0\x8e\xd8\x8e\xc0\x8e\xd0\xbc\x00\x7c\xfc'
code += b'\xb4\x0e\xb0\x52\xcd\x10'
code += b'\xfa'
code += b'\xba\xe9\x00\xb0\x31\xee'
code += b'\x0f\x01\x16\x90\x7c'
code += b'\x0f\x20\xc0\x83\xc8\x01\x0f\x22\xc0'
pm_here = len(code) + 7
code += b'\xea' + struct.pack("<IH", pm_here, 0x08)
code += b'\xba\xe9\x00\xb0\x50\xee'
code += b'\xb0\x4d\xee'
code += b'\xf4\xeb\xfe'
while len(code) < 0x80:
    code += b'\x90'
code += b'\x00\x00\x00\x00\x00\x00\x00\x00'
code += b'\xff\xff\x00\x00\x00\x9a\xcf\x00'
code += b'\xff\xff\x00\x00\x00\x92\xcf\x00'
code += struct.pack("<HI", 23, 0x7c80)
while len(code) < 510:
    code += b'\x00'
code += b'\x55\xaa'

disk = bytearray(10 * 1024 * 1024)
disk[0:512] = code
with open(OUTPUT, "wb") as f:
    f.write(disk)

if os.path.exists(LOG): os.remove(LOG)

cmd = [QEMU, "-drive", f"file={OUTPUT},format=raw", "-m", "256M",
       "-nographic", "-serial", f"file:{LOG}", "-display", "none",
       "-no-shutdown", "-no-reboot"]

proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
time.sleep(3)
proc.terminate()
proc.wait(timeout=5)

with open(LOG, "rb") as f:
    raw = f.read()

print(f"Raw log ({len(raw)} bytes):")
print(raw)
print(f"\nHex: {raw.hex()}")
