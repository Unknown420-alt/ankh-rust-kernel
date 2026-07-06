#!/usr/bin/env python3
"""
Final working boot disk with proper BSS zeroing and debug markers.
"""
import struct
import os
import subprocess
import time

DISK_SIZE = 10 * 1024 * 1024
SECTOR_SIZE = 512
KERNEL_PATH = r"E:\kerneltest1\target\x86_64-unknown-none\release\ankh"
OUTPUT_PATH = r"E:\kerneltest1\ankh_boot.img"
QEMU_PATH = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
QEMU_LOG = r"E:\kerneltest1\qemu_boot.log"
KERNEL_START_SECTOR = 128


def serial_putchar_al():
    """Wait for serial TX empty, then output AL to port 0x3F8."""
    c = bytearray()
    c += b'\x8a\xd8'       # mov bl,al
    c += b'\xba\xfd\x03'   # mov dx,0x3fd
    c += b'\xec'           # in al,dx
    c += b'\xa8\x20'       # test al,0x20
    c += b'\x74\xfb'       # jz loop
    c += b'\x8a\xc3'       # mov al,bl
    c += b'\xba\xf8\x03'   # mov dx,0x3f8
    c += b'\xee'           # out dx,al
    return c


def main():
    with open(KERNEL_PATH, "rb") as f:
        kernel_data = f.read()

    entry = struct.unpack_from("<Q", kernel_data, 24)[0]
    e_phoff = struct.unpack_from("<Q", kernel_data, 32)[0]
    e_phentsize = struct.unpack_from("<H", kernel_data, 54)[0]
    e_phnum = struct.unpack_from("<H", kernel_data, 56)[0]
    
    segments = []
    for i in range(e_phnum):
        off = e_phoff + i * e_phentsize
        p_type = struct.unpack_from("<I", kernel_data, off)[0]
        p_vaddr = struct.unpack_from("<Q", kernel_data, off + 16)[0]
        p_filesz = struct.unpack_from("<Q", kernel_data, off + 32)[0]
        p_memsz = struct.unpack_from("<Q", kernel_data, off + 40)[0]
        if p_type == 1:
            segments.append((p_vaddr, p_filesz, p_memsz))

    sectors_needed = (len(kernel_data) + SECTOR_SIZE - 1) // SECTOR_SIZE
    
    # Compute total kernel memory needed (including BSS)
    kernel_total_mem = 0
    for vaddr, filesz, memsz in segments:
        end = vaddr + memsz
        if end > kernel_total_mem:
            kernel_total_mem = end
    
    # Find BSS region (filesz=0, memsz>0)
    bss_start = None
    bss_size = 0
    for vaddr, filesz, memsz in segments:
        if filesz == 0 and memsz > 0:
            bss_start = vaddr
            bss_size = memsz
            break
    
    GDTR_OFFSET = 0xC0
    GDT_OFFSET = 0xC6
    DAP_OFFSET = 0xE0
    
    code = bytearray()
    
    # === Real mode setup ===
    code += b'\x31\xc0\x8e\xd8\x8e\xc0\x8e\xd0\xbc\x00\x7c\xfc'
    
    # Serial init
    code += b'\xba\xf8\x03\xb0\x00\xee\xb0\x80\xee\xb0\x01\xee'
    code += b'\xb0\x00\xee\xb0\x03\xee\xb0\x07\xba\xfa\x03\xee'
    code += b'\xb0\x03\xba\xf8\x03\xee'
    
    # Print 'B'
    code += b'\xba\xf8\x03\xb0\x42' + serial_putchar_al()
    
    # Read kernel
    code += b'\xbe' + struct.pack("<H", 0x7C00 + DAP_OFFSET)
    code += b'\xb4\x42\xb2\x80\xcd\x13'
    
    # Print 'L'
    code += b'\xba\xf8\x03\xb0\x4c' + serial_putchar_al()
    
    # Zero BSS (if present)
    if bss_start is not None and bss_size > 0:
        # Zero BSS region at physical bss_start
        # mov edi, bss_start
        code += b'\xbf' + struct.pack("<I", bss_start)
        # xor eax, eax
        code += b'\x31\xc0'
        # mov ecx, bss_size / 4
        code += b'\xb9' + struct.pack("<I", bss_size // 4)
        # rep stosd
        code += b'\xf3\xab'
        # Print 'Z'
        code += b'\xba\xf8\x03\xb0\x5a' + serial_putchar_al()
    
    # Enter protected mode
    code += b'\xfa'
    code += b'\x0f\x01\x16' + struct.pack("<H", 0x7C00 + GDTR_OFFSET)
    code += b'\x0f\x20\xc0\x83\xc8\x01\x0f\x22\xc0'
    pm_start = len(code) + 7
    code += b'\xea' + struct.pack("<IH", pm_start, 0x08)
    
    # === 32-bit PM ===
    code += b'\xb8\x10\x00\x8e\xd8\x8e\xc0\x8e\xd0\x8e\xe0\x8e\xe8'
    code += b'\xbc\x00\x00\x09\x00'
    
    # Print 'P'
    code += b'\xba\xf8\x03\xb0\x50' + serial_putchar_al()
    
    # Zero page tables
    code += b'\xbf\x00\x80\x00\x00\x31\xc0\xb9\x00\x04\x00\x00\xf3\xab'
    code += b'\xbf\x00\x90\x00\x00\xb9\x00\x04\x00\x00\xf3\xab'
    code += b'\xbf\x00\xa0\x00\x00\xb9\x00\x04\x00\x00\xf3\xab'
    
    # Page tables
    code += b'\xc7\x05\x00\x80\x00\x00\x03\x90\x00\x00'
    code += b'\xc7\x05\x00\x90\x00\x00\x03\xa0\x00\x00'
    code += b'\xc7\x05\x00\xa0\x00\x00\x83\x00\x00\x00'
    code += b'\xc7\x05\x08\xa0\x00\x00\x83\x00\x20\x00'
    code += b'\xc7\x05\x10\xa0\x00\x00\x83\x00\x40\x00'
    
    # Long mode
    code += b'\xb8\x00\x80\x00\x00\x0f\x22\xd8'
    code += b'\x0f\x20\xe0\x83\xc8\x20\x0f\x22\xe0'
    code += b'\xb9\x80\x00\x00\xc0\x0f\x32\x0d\x00\x01\x00\x00\x0f\x30'
    code += b'\x0f\x20\xc0\x0d\x00\x00\x00\x80\x0f\x22\xc0'
    
    lm_start = len(code) + 7
    code += b'\xea' + struct.pack("<IH", lm_start, 0x08)
    
    # === 64-bit ===
    code += b'\x66\xb8\x10\x00\x66\x8e\xd8\x66\x8e\xc0\x66\x8e\xd0'
    code += b'\x66\x8e\xe0\x66\x8e\xe8'
    code += b'\x48\xbc\x00\x00\x09\x00\x00\x00\x00\x00'
    code += b'\x45\x31\xe4\x45\x31\xed\x45\x31\xf4\x45\x31\xff'
    code += b'\x31\xed\x31\xdb\x31\xc9\x31\xd2\x31\xf6\x31\xff\xfc'
    
    # Print '6'
    code += b'\xba\xf8\x03\xb0\x36\xee'
    
    # Jump to kernel
    code += b'\x48\xb8' + entry.to_bytes(8, 'little')
    code += b'\xff\xe0'
    code += b'\xf4\xeb\xfe'
    
    # Data section
    code += b'\x90' * (GDTR_OFFSET - len(code))
    code += struct.pack("<HI", 23, 0x7C00 + GDT_OFFSET)
    code += b'\x00\x00\x00\x00\x00\x00\x00\x00'
    code += b'\xff\xff\x00\x00\x00\x9a\xcf\x00'
    code += b'\xff\xff\x00\x00\x00\x92\xcf\x00'
    code += b'\x00' * (DAP_OFFSET - len(code))
    dap = struct.pack("<BBHHH", 0x10, 0x00, sectors_needed, 0x0010, 0xFFFF)
    dap += struct.pack("<Q", KERNEL_START_SECTOR)
    code += dap
    code += b'\x00' * (510 - len(code))
    code += b'\x55\xaa'
    
    assert len(code) == 512
    
    # Create disk
    disk = bytearray(DISK_SIZE)
    disk[0:512] = code
    disk[KERNEL_START_SECTOR * SECTOR_SIZE:KERNEL_START_SECTOR * SECTOR_SIZE + len(kernel_data)] = kernel_data
    
    with open(OUTPUT_PATH, "wb") as f:
        f.write(disk)
    
    print(f"Created: {OUTPUT_PATH} ({os.path.getsize(OUTPUT_PATH)} bytes)")
    
    # Test
    if os.path.exists(QEMU_LOG): os.remove(QEMU_LOG)
    cmd = [QEMU_PATH, "-drive", "file=%s,format=raw" % OUTPUT_PATH, "-m", "256M",
           "-nographic", "-no-reboot", "-serial", "file:%s" % QEMU_LOG,
           "-display", "none", "-no-shutdown"]
    
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    time.sleep(8)
    proc.terminate()
    proc.wait(timeout=5)
    
    with open(QEMU_LOG, "rb") as f:
        raw = f.read()
    
    text = raw.decode('ascii', errors='replace')
    idx = text.find("Booting from Hard Disk")
    if idx >= 0:
        result = text[idx+22:idx+60]
    else:
        result = text[-60:]
    
    print(f"Output: {repr(result)}")
    
    markers = {'B': 'Boot', 'L': 'Load', 'P': 'ProtMode', '6': 'LongMode', 'Z': 'BSS zeroed'}
    for ch, desc in markers.items():
        if ch in result:
            print(f"  [OK] {desc}")
        else:
            print(f"  [--] {desc}")


if __name__ == "__main__":
    main()
