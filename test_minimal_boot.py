#!/usr/bin/env python3
"""
Create a minimal test boot sector that prints to serial and halts.
This verifies that our disk image creation and QEMU boot work correctly.
"""
import struct
import subprocess
import time
import os

OUTPUT = r"E:\kerneltest1\ankh_test.img"
QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
LOG = r"E:\kerneltest1\qemu_test_serial.log"

# Create a boot sector that:
# 1. Prints "HELLO" to serial port 0x3F8
# 2. Halts

code = bytearray()

# xor ax, ax
code += b'\x31\xc0'
# mov ds, ax
code += b'\x8e\xd8'
# mov es, ax
code += b'\x8e\xc0'
# mov ss, ax  
code += b'\x8e\xd0'
# mov sp, 0x7C00
code += b'\xbc\x00\x7c'

# Print "HELLO" to serial
msg = b"HELLO FROM BOOT SECTOR!\r\n"
for ch in msg:
    # mov dx, 0x3F8 (COM1)
    code += b'\xba\xf8\x03'
    # mov al, <char>
    code += bytes([0xb0, ch])
    # out dx, al
    code += b'\xee'

# Print "DONE" and halt
code += b'\xf4'  # hlt
code += b'\xeb\xfe'  # jmp .

# Pad to 510
while len(code) < 510:
    code += b'\x00'

code += b'\x55\xaa'

assert len(code) == 512

# Write disk image
disk = bytearray(10 * 1024 * 1024)
disk[0:512] = code
with open(OUTPUT, "wb") as f:
    f.write(disk)

print(f"Test disk created: {OUTPUT}")

# Test in QEMU
if os.path.exists(LOG):
    os.remove(LOG)

cmd = [
    QEMU, "-drive", f"file={OUTPUT},format=raw", "-m", "256M",
    "-nographic", "-serial", f"file:{LOG}", "-display", "none",
    "-no-shutdown", "-no-reboot",
]

proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
time.sleep(3)
proc.terminate()
proc.wait(timeout=5)

if os.path.exists(LOG):
    with open(LOG) as f:
        log = f.read()
    print(f"\nSerial output:")
    print(log)
    if "HELLO" in log:
        print("\n✓ Boot sector executed successfully!")
    else:
        print("\n✗ Boot sector did not execute")
