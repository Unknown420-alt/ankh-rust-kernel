#!/usr/bin/env python3
"""Post-build script to fix ANKH kernel for QEMU PVH boot."""
import sys
import os

def fix_kernel_pvh(kernel_path):
    with open(kernel_path, 'r+b') as f:
        header = bytearray(f.read(64))
        entry = int.from_bytes(header[0x18:0x20], 'little')
        print(f"[*] Kernel entry point: {entry:#x}")
        
        phoff = int.from_bytes(header[0x20:0x28], 'little')
        phentsize = int.from_bytes(header[0x36:0x38], 'little')
        phnum = int.from_bytes(header[0x38:0x3a], 'little')
        print(f"[*] Program headers at {phoff:#x}, {phnum} entries")
        
        f.seek(phoff)
        phdrs = bytearray(f.read(phentsize * phnum))
        
        for i in range(phnum):
            ph_start = i * phentsize
            ph_type = int.from_bytes(phdrs[ph_start:ph_start+4], 'little')
            if ph_type == 4:
                old_offset = int.from_bytes(phdrs[ph_start+8:ph_start+16], 'little')
                print(f"[*] Found PT_NOTE at header #{i}, p_offset: {old_offset:#x}")
                phdrs[ph_start+8:ph_start+16] = (0x80).to_bytes(8, 'little')
                print(f"[*] Fixed PT_NOTE p_offset to 0x80")
                break
        
        f.seek(phoff)
        f.write(phdrs)
        
        pvh_offset = 0xb0
        f.seek(pvh_offset)
        note_data = f.read(32)
        
        namesz = int.from_bytes(note_data[0:4], 'little')
        descsz = int.from_bytes(note_data[4:8], 'little')
        note_type = int.from_bytes(note_data[8:12], 'little')
        
        print(f"[*] Note: namesz={namesz}, descsz={descsz}, type={note_type:#x}")
        
        if namesz == 5 and note_type == 0x200:
            name = note_data[12:20]
            print(f"[*] Note name: {name}")
            
            if name[:5] == b'Linux':
                old_entry = int.from_bytes(note_data[20:28], 'little')
                print(f"[*] Old entry: {old_entry:#x}")
                
                if descsz == 16:
                    f.seek(pvh_offset + 4)
                    f.write((8).to_bytes(4, 'little'))
                    print(f"[*] Fixed descsz to 8")
                    f.seek(pvh_offset)
                    note_data = f.read(32)
                
                f.seek(0x80)
                f.write(note_data)
                print(f"[*] Moved PVH note to 0x80")
                
                f.seek(0x80 + 20)
                f.write(entry.to_bytes(8, 'little'))
                print(f"[*] Fixed entry to {entry:#x}")
        
        print("[*] PVH fix complete!")
        return True

if __name__ == "__main__":
    kernel_path = sys.argv[1] if len(sys.argv) > 1 else "target/x86_64-unknown-none/release/ankh"
    if not os.path.exists(kernel_path):
        print(f"[!] Kernel not found: {kernel_path}")
        sys.exit(1)
    print(f"[*] Fixing: {kernel_path}")
    fix_kernel_pvh(kernel_path)
    print("[+] Success!")
