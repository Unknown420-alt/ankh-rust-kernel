#!/usr/bin/env python3
"""
Step-by-step boot sector test to find the exact failure point.
"""
import struct
import subprocess
import time
import os

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
OUTPUT = r"E:\kerneltest1\ankh_step.img"
LOG = r"E:\kerneltest1\qemu_step.log"

def test_boot(code, label):
    """Test a boot sector and report results."""
    while len(code) < 510:
        code += b'\x00'
    code += b'\x55\xaa'
    assert len(code) == 512
    
    disk = bytearray(10 * 1024 * 1024)
    disk[0:512] = code
    with open(OUTPUT, "wb") as f:
        f.write(disk)
    
    if os.path.exists(LOG):
        os.remove(LOG)
    
    cmd = [QEMU, "-drive", f"file={OUTPUT},format=raw", "-m", "256M",
           "-nographic", "-serial", f"file:{LOG}", "-display", "none",
           "-no-shutdown", "-no-reboot"]
    
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    time.sleep(3)
    proc.terminate()
    proc.wait(timeout=5)
    
    log = ""
    if os.path.exists(LOG):
        with open(LOG) as f:
            log = f.read()
    
    # Get text after "Booting from Hard Disk"
    if "Booting from Hard Disk" in log:
        idx = log.index("Booting from Hard Disk") + len("Booting from Hard Disk")
        result = log[idx:idx+100].strip()
    else:
        result = "No boot message"
    
    print(f"  {label}: {repr(result[:60])}")
    return log

print("Testing boot sector steps...\n")

# Step 1: Just print A and halt
code = bytearray()
code += b'\x31\xc0'       # xor ax,ax
code += b'\x8e\xd8'       # mov ds,ax
code += b'\xb4\x0e'       # mov ah,0x0e (teletype)
code += b'\xb0\x41'       # mov al,'A'
code += b'\xcd\x10'       # int 0x10
code += b'\xf4'           # hlt
code += b'\xeb\xfe'       # jmp .
test_boot(code, "Step 1: Print 'A' via BIOS")

# Step 2: Print B, read disk, print C
code = bytearray()
code += b'\x31\xc0'       # xor ax,ax
code += b'\x8e\xd8'       # mov ds,ax
code += b'\x8e\xc0'       # mov es,ax
code += b'\xb4\x0e'       # mov ah,0x0e
code += b'\xb0\x42'       # mov al,'B'
code += b'\xcd\x10'       # int 0x10

# Read sector 128 to 0x8000 (physical 0x80000)
# DAP at 0x7C40
code += b'\xbe\x40\x7c'   # lea si,[0x7c40]
code += b'\xb4\x42'       # mov ah,0x42
code += b'\xb2\x80'       # mov dl,0x80
code += b'\xcd\x13'       # int 0x13

# Print C if success, E if error
code += b'\x72\x03'       # jc +3 (skip to 'E')
code += b'\xb0\x43'       # mov al,'C'
code += b'\xeb\x02'       # jmp +2
code += b'\xb0\x45'       # mov al,'E'
code += b'\xcd\x10'       # int 0x10

code += b'\xf4'           # hlt
code += b'\xeb\xfe'       # jmp .

# DAP at 0x40: size=16, reserved=0, count=1, offset=0x0000, segment=0x8000, LBA=128
while len(code) < 0x40:
    code += b'\x90'
code += struct.pack("<BBHHHQ", 16, 0, 1, 0x0000, 0x8000, 128)

test_boot(code, "Step 2: Read disk + print C/E")

# Step 3: Print D, enter protected mode, print via port 0xE9
code = bytearray()
code += b'\x31\xc0'       # xor ax,ax
code += b'\x8e\xd8'       # mov ds,ax
code += b'\x8e\xc0'       # mov es,ax
code += b'\xb4\x0e'       # mov ah,0x0e
code += b'\xb0\x44'       # mov al,'D'
code += b'\xcd\x10'       # int 0x10

# cli
code += b'\xfa'

# lgdt [gdtr]  (gdtr at 0x7C50)
code += b'\x0f\x01\x16\x50\x7c'

# Set PE bit
code += b'\x0f\x20\xc0'   # mov eax,cr0
code += b'\x83\xc8\x01'   # or eax,1
code += b'\x0f\x22\xc0'   # mov cr0,eax

# Far jump to protected mode (offset 0x5C)
pm_offset = len(code) + 7
code += b'\xea' + struct.pack("<IH", pm_offset, 0x08)

# Protected mode code: print to port 0xE9 (QEMU debug)
# mov ax, 0x08
code += b'\xb8\x08\x00'
code += b'\x8e\xd8'       # mov ds,ax
code += b'\x8e\xc0'       # mov es,ax

# Print 'P' to port 0xE9
code += b'\xba\xe9\x00'   # mov dx,0xe9
code += b'\xb0\x50'       # mov al,'P'
code += b'\xee'           # out dx,al

code += b'\xf4'
code += b'\xeb\xfe'

# GDT at 0x50
while len(code) < 0x50:
    code += b'\x90'
# Null
code += b'\x00\x00\x00\x00\x00\x00\x00\x00'
# Code: limit=0xFFFFF, base=0, access=0x9A, flags=0xCF (G=1,D=1)
code += b'\xff\xff\x00\x00\x00\x9a\xcf\x00'
# Data: limit=0xFFFFF, base=0, access=0x92, flags=0xCF
code += b'\xff\xff\x00\x00\x00\x92\xcf\x00'

# GDTR at 0x70
# limit=23 (3 entries - 1), base=0x7C50
code += struct.pack("<HI", 23, 0x7C50)

test_boot(code, "Step 3: Protected mode + port 0xE9")

print("\nDone!")
