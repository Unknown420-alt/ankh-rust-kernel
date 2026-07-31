"""Test PM entry using serial port I/O instead of BIOS."""
import struct, subprocess, time, os

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
OUTPUT = r"E:\kerneltest1\ankh_pm_test2.img"
LOG = r"E:\kerneltest1\qemu_pm_test2.log"

# Build boot sector - use serial port 0x3F8 for output
code = bytearray()

# === Real mode setup ===
code += b'\x31\xc0'       # xor ax,ax
code += b'\x8e\xd8'       # mov ds,ax
code += b'\x8e\xc0'       # mov es,ax
code += b'\x8e\xd0'       # mov ss,ax
code += b'\xbc\x00\x7c'   # mov sp,0x7c00
code += b'\xfc'           # cld

# Initialize serial port 0x3F8 (115200 8N1)
code += b'\xba\xf8\x03'   # mov dx,0x3f8
code += b'\xb0\x00'       # mov al,0 (disable interrupts)
code += b'\xee'           # out dx,al
code += b'\xb0\x80'       # mov al,0x80 (DLAB)
code += b'\xee'           # out dx,al
code += b'\xb0\x01'       # mov al,1 (divisor low, 115200 baud)
code += b'\xee'           # out dx,al
code += b'\xb0\x00'       # mov al,0 (divisor high)
code += b'\xee'           # out dx,al
code += b'\xb0\x03'       # mov al,3 (8N1)
code += b'\xee'           # out dx,al
code += b'\xb0\x07'       # mov al,7 (enable FIFO)
code += b'\xba\xfa\x03'   # mov dx,0x3fa
code += b'\xee'           # out dx,al
code += b'\xb0\x03'       # mov al,3 (disable DLAB)
code += b'\xba\xf8\x03'   # mov dx,0x3f8
code += b'\xee'           # out dx,al

# Print 'R' to serial
code += b'\xba\xf8\x03'   # mov dx,0x3f8
code += b'\xb0\x52'       # mov al,'R'

# Wait for TX empty
code += b'\xbb\xfd\x03'   # mov bx,0x3fd
code += b'\xec'           # in al,dx
code += b'\xa8\x20'       # test al,0x20
code += b'\x74\xfb'       # jz loop

code += b'\xba\xf8\x03'   # mov dx,0x3f8
code += b'\xb0\x52'       # mov al,'R'
code += b'\xee'           # out dx,al

# === Enter protected mode ===
code += b'\xfa'           # cli

# Print '1' to serial (before PM entry)
code += b'\xba\xf8\x03'   # mov dx,0x3f8
code += b'\xb0\x31'       # mov al,'1'
code += b'\xee'           # out dx,al

# lgdt [gdtr at 0x7c80]
code += b'\x0f\x01\x16\x80\x7c'  # lgdt [0x7c80]

# Set PE bit
code += b'\x0f\x20\xc0'   # mov eax,cr0
code += b'\x83\xc8\x01'   # or eax,1
code += b'\x0f\x22\xc0'   # mov cr0,eax

# Far jump to PM
pm_here = len(code) + 7
code += b'\xea' + struct.pack("<IH", pm_here, 0x08)

# === 32-bit protected mode ===
# Print 'P' to serial
code += b'\xba\xf8\x03'   # mov dx,0x3f8
code += b'\xb0\x50'       # mov al,'P'

# Wait for TX empty (simplified - no loop needed for single char)
code += b'\xbb\xfd\x03'   # mov bx,0x3fd
code += b'\xec'           # in al,dx
code += b'\xa8\x20'       # test al,0x20
code += b'\x74\xfb'       # jz loop

code += b'\xba\xf8\x03'   # mov dx,0x3f8
code += b'\xb0\x50'       # mov al,'P'
code += b'\xee'           # out dx,al

# Print 'M' to serial
code += b'\xba\xf8\x03'   # mov dx,0x3f8
code += b'\xb0\x4d'       # mov al,'M'
code += b'\xee'           # out dx,al

code += b'\xf4'           # hlt
code += b'\xeb\xfe'       # jmp .

# Pad to GDT at 0x80
while len(code) < 0x80:
    code += b'\x90'

# GDT at 0x80
code += b'\x00\x00\x00\x00\x00\x00\x00\x00'    # null
code += b'\xff\xff\x00\x00\x00\x9a\xcf\x00'    # code 0x08
code += b'\xff\xff\x00\x00\x00\x92\xcf\x00'    # data 0x10

# GDTR at 0x98
# Wait, I need GDTR at a specific location. lgdt references 0x7c80.
# But GDT is at offset 0x80. GDTR should be right after GDT.
# GDT: 3 entries * 8 = 24 bytes, at offset 0x80-0x97
# GDTR: at offset 0x98
# lgdt should reference 0x7c98, not 0x7c80!

# Let me fix: put GDTR at 0x98 and update lgdt
# Actually, let me put GDTR right before GDT to save space
# GDTR at 0x78, GDT at 0x80
# lgdt [0x7c78]

# But the code already has lgdt [0x7c80]. Let me put GDTR at 0x80 and GDT at 0x86.
# No wait, lgdt reads a pointer FROM the address, not the GDT itself.
# lgdt [0x7c80] reads 6 bytes from address 0x7c80: 2-byte limit + 4-byte base

# So I need:
# At 0x7c80: GDTR (6 bytes: limit + base address)
# The base address points to the GDT entries

# Let me restructure:
# Offset 0x80: GDTR (6 bytes)
# Offset 0x86-0x9F: GDT entries (3 * 8 = 24 bytes)

# But the GDT entries are currently at 0x80. I need to move them.

# Actually, let me just restructure properly. The issue is that
# `lgdt [0x7c80]` reads the GDTR from memory at 0x7c80.
# The GDTR contains the GDT base and limit.
# I can put the GDT anywhere and have the GDTR point to it.

# Simpler: put GDTR and GDT at the end, where I control the layout.

# Let me rebuild this more carefully...
# Actually, the current code already has bytes at 0x80 for GDT.
# The lgdt [0x7c80] reads from 0x7c80 which IS offset 0x80 in our boot sector.
# At offset 0x80, we have the GDT entries, NOT the GDTR!

# This is the bug! lgdt expects a pointer (limit+base), not the GDT itself.

# Fix: swap GDT and GDTR positions.
# GDTR at 0x80 (6 bytes): limit=23, base=0x7c86
# GDT at 0x86 (24 bytes)

# But the code is already built. Let me just rebuild with correct layout.

print("Found bug: lgdt reads GDTR but we put GDT at that address!")
print("Rebuilding with correct layout...")

# REBUILD with correct layout
code2 = bytearray()

# === Real mode setup ===
code2 += b'\x31\xc0'       # xor ax,ax
code2 += b'\x8e\xd8'       # mov ds,ax
code2 += b'\x8e\xc0'       # mov es,ax
code2 += b'\x8e\xd0'       # mov ss,ax
code2 += b'\xbc\x00\x7c'   # mov sp,0x7c00
code2 += b'\xfc'           # cld

# Initialize serial (inline)
def serial_init():
    c = bytearray()
    c += b'\xba\xf8\x03'   # mov dx,0x3f8
    c += b'\xb0\x00'; c += b'\xee'  # out 0, disable ints
    c += b'\xb0\x80'; c += b'\xee'  # out DLAB
    c += b'\xb0\x01'; c += b'\xee'  # divisor low
    c += b'\xb0\x00'; c += b'\xee'  # divisor high
    c += b'\xb0\x03'; c += b'\xee'  # 8N1
    c += b'\xb0\x07'       # mov al,7 (FIFO)
    c += b'\xba\xfa\x03'   # mov dx,0x3fa
    c += b'\xee'           # out FIFO
    c += b'\xb0\x03'; c += b'\xee'  # clear DLAB
    c += b'\xba\xf8\x03'   # mov dx,0x3f8
    c += b'\xee'           # out (final LCR)
    return c

def serial_putchar(reg_al):
    """Output char in al to serial. dx must already be 0x3f8."""
    c = bytearray()
    # Wait loop
    c += b'\xbb\xfd\x03'   # mov bx,0x3fd
    c += b'\xec'           # in al,dx
    c += b'\xa8\x20'       # test al,0x20
    c += b'\x74\xfb'       # jz loop
    c += b'\xee'           # out dx,al
    return c

code2 += serial_init()

# Print 'R'
code2 += b'\xba\xf8\x03'
code2 += b'\xb0\x52'
code2 += serial_putchar('al')

# cli
code2 += b'\xfa'

# Print '1'
code2 += b'\xba\xf8\x03'
code2 += b'\xb0\x31'
code2 += serial_putchar('al')

# lgdt [gdtr] - GDTR at offset 0xC0
code2 += b'\x0f\x01\x16\xc0\x7c'

# Set PE bit
code2 += b'\x0f\x20\xc0'
code2 += b'\x83\xc8\x01'
code2 += b'\x0f\x22\xc0'

# Far jump to PM
pm_here = len(code2) + 7
code2 += b'\xea' + struct.pack("<IH", pm_here, 0x08)

# === 32-bit PM ===
# Set data segments
code2 += b'\xb8\x10\x00'   # mov ax,0x10
code2 += b'\x8e\xd8'       # mov ds,ax
code2 += b'\x8e\xc0'       # mov es,ax
code2 += b'\x8e\xd0'       # mov ss,ax

# Print 'P'
code2 += b'\xba\xf8\x03'
code2 += b'\xb0\x50'
code2 += serial_putchar('al')

# Print 'M'
code2 += b'\xba\xf8\x03'
code2 += b'\xb0\x4d'
code2 += serial_putchar('al')

code2 += b'\xf4'
code2 += b'\xeb\xfe'

# GDTR at 0xC0: limit=23, base=0x7cC6
code2 += b'\x90' * (0xC0 - len(code2))
code2 += struct.pack("<HI", 23, 0x7cC6)

# GDT at 0xC6
code2 += b'\x00\x00\x00\x00\x00\x00\x00\x00'    # null
code2 += b'\xff\xff\x00\x00\x00\x9a\xcf\x00'    # code 0x08
code2 += b'\xff\xff\x00\x00\x00\x92\xcf\x00'    # data 0x10

# Pad
while len(code2) < 510:
    code2 += b'\x00'
code2 += b'\x55\xaa'

print(f"Boot sector size: {len(code2)}")

disk = bytearray(10 * 1024 * 1024)
disk[0:512] = code2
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

# Find our output
text = raw.decode('ascii', errors='replace')
print(f"\nSerial output: {repr(text[-200:])}")

# Check for our markers
for ch in ['R', '1', 'P', 'M']:
    if ch.encode() in raw:
        print(f"  Found '{ch}'!")
    else:
        print(f"  Missing '{ch}'")
