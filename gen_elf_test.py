#!/usr/bin/env python3
"""Generate a minimal ELF64 binary that tests sys_write and sys_exit."""
import struct

# ── Machine code (x86_64) ──────────────────────────────────────────
# This program:
#   1. sys_write(1, "Hello from userspace!\n", 22)
#   2. sys_write(1, "Syscalls work from ring 3!\n", 27)
#   3. sys_exit(0)
code = bytearray()

def mov_rax_imm(val):
    code.extend([0x48, 0xC7, 0xC0])
    code.extend(struct.pack('<i', val))

def mov_rdi_imm(val):
    code.extend([0x48, 0xBF])
    code.extend(struct.pack('<Q', val))

def mov_rsi_imm(val):
    code.extend([0x48, 0xC7, 0xC6])
    code.extend(struct.pack('<i', val))

def mov_rdx_imm(val):
    code.extend([0x48, 0xC7, 0xC2])
    code.extend(struct.pack('<i', val))

def syscall_inst():
    code.extend([0x0F, 0x05])

# ── Code ────────────────────────────────────────────────────────────
# Entry point will be at offset 0x800000 (vaddr in ELF)

# sys_write(1, msg1, 22)
mov_rdi_imm(1)           # fd = stdout
mov_rsi_imm(0x80080)     # msg1 address (0x800000 + 0x80 code size)
mov_rdx_imm(22)          # length
mov_rax_imm(1)           # SYS_WRITE
syscall_inst()

# sys_write(1, msg2, 27)
mov_rdi_imm(1)           # fd = stdout
mov_rsi_imm(0x80096)     # msg2 address (0x800000 + 0x96)
mov_rdx_imm(27)          # length
mov_rax_imm(1)           # SYS_WRITE
syscall_inst()

# sys_exit(0)
mov_rdi_imm(0)           # exit code 0
mov_rax_imm(60)          # SYS_EXIT
syscall_inst()

# Infinite loop (should not reach here)
code.extend([0xEB, 0xFE])  # jmp $

code_size = len(code)

# Pad code to 0x80 bytes for alignment
while len(code) < 0x80:
    code.append(0x90)  # nop

# ── Data (strings) ──────────────────────────────────────────────────
msg1 = b"Hello from userspace!\n"
msg2 = b"Syscalls work from ring 3!\n"

# Pad data to align
data = bytearray()
data.extend(msg1)
data.extend(msg2)

total_size = len(code) + len(data)

# ── ELF64 Header (64 bytes) ────────────────────────────────────────
elf_header = bytearray(64)
elf_header[0:4] = b'\x7fELF'     # magic
elf_header[4] = 2                  # class: ELFCLASS64
elf_header[5] = 1                  # data: ELFDATA2LSB
elf_header[6] = 1                  # version
elf_header[7] = 0                  # osabi
struct.pack_into('<H', elf_header, 16, 2)     # e_type: ET_EXEC
struct.pack_into('<H', elf_header, 18, 0x3E)  # e_machine: AMD64
struct.pack_into('<I', elf_header, 20, 1)     # e_version
struct.pack_into('<Q', elf_header, 24, 0x800000)  # e_entry
struct.pack_into('<Q', elf_header, 32, 64)    # e_phoff (program headers right after ELF header)
struct.pack_into('<Q', elf_header, 40, 0)     # e_shoff (no section headers)
struct.pack_into('<I', elf_header, 48, 0)     # e_flags
struct.pack_into('<H', elf_header, 52, 64)    # e_ehsize
struct.pack_into('<H', elf_header, 54, 56)    # e_phentsize (program header entry size)
struct.pack_into('<H', elf_header, 56, 1)     # e_phnum (1 program header)
struct.pack_into('<H', elf_header, 58, 0)     # e_shentsize
struct.pack_into('<H', elf_header, 60, 0)     # e_shnum
struct.pack_into('<H', elf_header, 62, 0)     # e_shstrndx

# ── Program Header (56 bytes) ───────────────────────────────────────
# Single PT_LOAD segment covering code + data at vaddr 0x800000
prog_header = bytearray(56)
struct.pack_into('<I', prog_header, 0, 1)     # p_type: PT_LOAD
struct.pack_into('<I', prog_header, 4, 7)     # p_flags: PF_R | PF_W | PF_X
struct.pack_into('<Q', prog_header, 8, 64)    # p_offset (right after program header)
struct.pack_into('<Q', prog_header, 16, 0x800000)  # p_vaddr
struct.pack_into('<Q', prog_header, 24, 0x800000)  # p_paddr
struct.pack_into('<Q', prog_header, 32, total_size) # p_filesz
struct.pack_into('<Q', prog_header, 40, total_size) # p_memsz
struct.pack_into('<Q', prog_header, 48, 0x1000)    # p_align

# ── Assemble the ELF ────────────────────────────────────────────────
elf = bytearray()
elf.extend(elf_header)     # offset 0
elf.extend(prog_header)    # offset 64
elf.extend(code)           # offset 128
elf.extend(data)           # offset 128 + code_size

# Print as Rust byte array
print(f"// Minimal ELF64 binary: sys_write + sys_exit test")
print(f"// Entry point: 0x800000, code size: {code_size}, data size: {len(data)}, total: {len(elf)}")
print(f"pub const USER_TEST_ELF: [u8; {len(elf)}] = [")
for i in range(0, len(elf), 16):
    chunk = elf[i:i+16]
    hex_str = ", ".join(f"0x{b:02X}" for b in chunk)
    print(f"    {hex_str},")
print("];")
