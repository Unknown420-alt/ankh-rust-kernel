"""Test protected mode entry - minimal version."""
import struct, subprocess, time, os

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
LOG = r"E:\kerneltest1\qemu_pm_test.log"

# Build boot sector
code = bytearray()

# === Real mode setup ===
# xor ax, ax
code += b'\x31\xc0'
# mov ds, ax
code += b'\x8e\xd8'
# mov es, ax
code += b'\x8e\xc0'
# mov ss, ax
code += b'\x8e\xd0'
# mov sp, 0x7c00
code += b'\xbc\x00\x7c'
# cld
code += b'\xfc'

# Print 'R' (real mode) via BIOS teletype
code += b'\xb4\x0e'       # mov ah, 0x0e
code += b'\xb0\x52'       # mov al, 'R'
code += b'\xcd\x10'       # int 0x10

# === Enter protected mode ===
# cli
code += b'\xfa'

# We need to disable interrupts and set PE bit
# But first, let's try writing 'P' to port 0xE9 BEFORE entering PM
# to confirm we reach this point
code += b'\xba\xe9\x00'   # mov dx, 0xe9
code += b'\xb0\x31'       # mov al, '1'
code += b'\xee'           # out dx, al

# lgdt [gdtr]
# GDT will be at offset 0x80, GDTR at 0x90
code += b'\x0f\x01\x16\x90\x7c'  # lgdt [0x7c90]

# Set PE bit
code += b'\x0f\x20\xc0'   # mov eax, cr0
code += b'\x83\xc8\x01'   # or eax, 1
code += b'\x0f\x22\xc0'   # mov cr0, eax

# Far jump to PM code
pm_here = len(code) + 7
code += b'\xea' + struct.pack("<IH", pm_here, 0x08)

# === 32-bit protected mode ===
# Write 'P' to port 0xE9
code += b'\xba\xe9\x00'   # mov dx, 0xe9
code += b'\xb0\x50'       # mov al, 'P'
code += b'\xee'           # out dx, al

# Write 'M' to port 0xE9
code += b'\xb0\x4d'       # mov al, 'M'
code += b'\xee'           # out dx, al

# Halt
code += b'\xf4'
code += b'\xeb\xfe'

# Pad to GDT offset
while len(code) < 0x80:
    code += b'\x90'

# GDT at 0x80
# Entry 0: null
code += b'\x00\x00\x00\x00\x00\x00\x00\x00'
# Entry 1 (0x08): 32-bit code segment, base=0, limit=4GB
code += b'\xff\xff\x00\x00\x00\x9a\xcf\x00'
# Entry 2 (0x10): 32-bit data segment
code += b'\xff\xff\x00\x00\x00\x92\xcf\x00'

# GDTR at 0x90
# limit=23 (3*8-1), base=0x7c80
code += struct.pack("<HI", 23, 0x7c80)

# Pad to 510
while len(code) < 510:
    code += b'\x00'
code += b'\x55\xaa'

print(f"Boot sector size: {len(code)} bytes")

# Create disk
disk = bytearray(10 * 1024 * 1024)
disk[0:512] = code
OUTPUT = r"E:\kerneltest1\ankh_pm_test.img"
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

with open(LOG) as f:
    log = f.read()

# Find output after "Booting from Hard Disk"
if "Booting from Hard Disk" in log:
    idx = log.index("Booting from Hard Disk") + len("Booting from Hard Disk")
    result = log[idx:idx+100]
    print(f"After boot: {repr(result)}")
    
    if "R" in result:
        print("  Real mode code executed")
    if "1" in result:
        print("  Before PM entry reached")
    if "P" in result:
        print("  Protected mode entered!")
    if "M" in result:
        print("  PM code continued!")
else:
    print(f"Full log: {repr(log[-200:])}")
