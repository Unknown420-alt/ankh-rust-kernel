"""Examine kernel binary in detail."""
import struct

with open(r"E:\kerneltest1\target\x86_64-unknown-none\release\ankh", "rb") as f:
    data = f.read()

print(f"Kernel size: {len(data)} bytes")
print(f"\nELF Header:")
print(f"  Entry point: 0x{struct.unpack_from('<Q', data, 24)[0]:x}")

e_phoff = struct.unpack_from("<Q", data, 32)[0]
e_phentsize = struct.unpack_from("<H", data, 54)[0]
e_phnum = struct.unpack_from("<H", data, 56)[0]

print(f"\nProgram Headers ({e_phnum}):")
for i in range(e_phnum):
    off = e_phoff + i * e_phentsize
    p_type = struct.unpack_from("<I", data, off)[0]
    p_offset = struct.unpack_from("<Q", data, off + 8)[0]
    p_vaddr = struct.unpack_from("<Q", data, off + 16)[0]
    p_filesz = struct.unpack_from("<Q", data, off + 32)[0]
    p_memsz = struct.unpack_from("<Q", data, off + 40)[0]
    
    type_name = {1: "PT_LOAD", 2: "PT_DYNAMIC", 3: "PT_INTERP", 4: "PT_NOTE", 
                 6: "PT_PHDR", 7: "PT_TLS", 0x6474E550: "PT_GNU_EH_FRAME",
                 0x6474E551: "PT_GNU_STACK", 0x6474E552: "PT_GNU_RELRO",
                 0x6474E553: "PT_GNU_PROPERTY", 1685382481: "PT_GNU_PROPERTY"}.get(p_type, f"0x{p_type:x}")
    
    print(f"  [{i}] {type_name}: offset=0x{p_offset:x} vaddr=0x{p_vaddr:x} "
          f"filesz=0x{p_filesz:x} memsz=0x{p_memsz:x}")

# Show actual bytes at entry point
entry = struct.unpack_from("<Q", data, 24)[0]
# Find which segment contains the entry
for i in range(e_phnum):
    off = e_phoff + i * e_phentsize
    p_type = struct.unpack_from("<I", data, off)[0]
    p_offset = struct.unpack_from("<Q", data, off + 8)[0]
    p_vaddr = struct.unpack_from("<Q", data, off + 16)[0]
    p_filesz = struct.unpack_from("<Q", data, off + 32)[0]
    
    if p_type == 1 and p_vaddr <= entry < p_vaddr + p_filesz:
        file_offset = p_offset + (entry - p_vaddr)
        print(f"\nBytes at entry point (file offset 0x{file_offset:x}):")
        for j in range(min(64, p_filesz - (entry - p_vaddr))):
            if j % 16 == 0:
                print(f"  0x{entry + j:x}: ", end="")
            byte = data[file_offset + j]
            print(f"{byte:02x} ", end="")
            if j % 16 == 15:
                print()
        print()
        
        # Try to disassemble first few bytes (x86_64)
        print(f"\nFirst 32 bytes at entry (hex):")
        segment = data[file_offset:file_offset+32]
        print(f"  {segment.hex()}")
        break

# Show section headers
e_shoff = struct.unpack_from("<Q", data, 40)[0]
e_shentsize = struct.unpack_from("<H", data, 58)[0]
e_shnum = struct.unpack_from("<H", data, 60)[0]
e_shstrndx = struct.unpack_from("<H", data, 62)[0]

print(f"\nSection Headers ({e_shnum}):")
print(f"  Section offset: 0x{e_shoff:x}, entry size: {e_shentsize}")

# Read section header string table
if e_shoff > 0 and e_shstrndx < e_shnum:
    shstr_off = e_shoff + e_shstrndx * e_shentsize
    shstr_offset = struct.unpack_from("<Q", data, shstr_off + 24)[0]
    shstr_size = struct.unpack_from("<Q", data, shstr_off + 32)[0]
    strtab = data[shstr_offset:shstr_offset + shstr_size]
    
    for i in range(e_shnum):
        sh_off = e_shoff + i * e_shentsize
        sh_name_idx = struct.unpack_from("<I", data, sh_off)[0]
        sh_type = struct.unpack_from("<I", data, sh_off + 4)[0]
        sh_addr = struct.unpack_from("<Q", data, sh_off + 16)[0]
        sh_offset = struct.unpack_from("<Q", data, sh_off + 24)[0]
        sh_size = struct.unpack_from("<Q", data, sh_off + 32)[0]
        
        # Get section name
        name_end = strtab.find(b'\x00', sh_name_idx)
        if name_end >= 0:
            name = strtab[sh_name_idx:name_end].decode('ascii', errors='replace')
        else:
            name = f"idx={sh_name_idx}"
        
        type_names = {0: "NULL", 1: "PROGBITS", 2: "SYMTAB", 3: "STRTAB",
                      4: "RELA", 8: "NOBITS", 9: "REL", 11: "DYN", 14: "INIT_ARRAY",
                      15: "FINI_ARRAY", 16: "PREINIT_ARRAY", 17: "GROUP", 18: "SYMTAB_SHNDX"}
        type_name = type_names.get(sh_type, f"0x{sh_type:x}")
        
        if sh_size > 0:
            print(f"  [{i:2d}] {name:20s} {type_name:12s} addr=0x{sh_addr:08x} size=0x{sh_size:x}")
