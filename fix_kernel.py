#!/usr/bin/env python3
"""Fix kernel ELF to add PT_NOTE segment for QEMU PVH boot"""

import struct
import sys

def read_elf(filename):
    with open(filename, 'rb') as f:
        return f.read()

def write_elf(filename, data):
    with open(filename, 'wb') as f:
        f.write(data)

def parse_elf(data):
    """Parse ELF header and program headers"""
    # Check ELF magic
    if data[:4] != b'\x7fELF':
        raise ValueError("Not an ELF file")
    
    # ELF64 header
    e_type = struct.unpack('<H', data[16:18])[0]
    e_machine = struct.unpack('<H', data[18:20])[0]
    e_version = struct.unpack('<I', data[20:24])[0]
    e_entry = struct.unpack('<Q', data[24:32])[0]
    e_phoff = struct.unpack('<Q', data[32:40])[0]
    e_shoff = struct.unpack('<Q', data[40:48])[0]
    e_flags = struct.unpack('<I', data[48:52])[0]
    e_ehsize = struct.unpack('<H', data[52:54])[0]
    e_phentsize = struct.unpack('<H', data[54:56])[0]
    e_phnum = struct.unpack('<H', data[56:58])[0]
    e_shentsize = struct.unpack('<H', data[58:60])[0]
    e_shnum = struct.unpack('<H', data[60:62])[0]
    e_shstrndx = struct.unpack('<H', data[62:64])[0]
    
    return {
        'type': e_type,
        'machine': e_machine,
        'version': e_version,
        'entry': e_entry,
        'phoff': e_phoff,
        'shoff': e_shoff,
        'flags': e_flags,
        'ehsize': e_ehsize,
        'phentsize': e_phentsize,
        'phnum': e_phnum,
        'shentsize': e_shentsize,
        'shnum': e_shnum,
        'shstrndx': e_shstrndx,
    }

def main():
    if len(sys.argv) < 2:
        print("Usage: fix_pvh_note.py <kernel_file>")
        sys.exit(1)
    
    filename = sys.argv[1]
    data = read_elf(filename)
    
    # Parse ELF
    hdr = parse_elf(data)
    
    print(f"ELF Type: {hdr['type']} (DYN=3, EXEC=2)")
    print(f"Entry point: 0x{hdr['entry']:x}")
    print(f"Program headers: {hdr['phnum']} at offset {hdr['phoff']}")
    
    # For now, just print info
    print("\nThis script would add PT_NOTE segment for QEMU PVH boot.")
    print("For now, try using a bootloader instead.")

if __name__ == '__main__':
    main()
