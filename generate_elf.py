#!/usr/bin/env python3
"""Generate a minimal ELF64 user mode test program for ANKH kernel."""

import struct
import sys

# ELF64 constants
ELF_MAGIC = b"\x7fELF"
ELF_CLASS_64 = 2  # 64-bit
ELF_DATA_LSB = 1  # Little endian
ELF_VERSION = 1  # Current version
ELF_TYPE_EXEC = 2  # Executable
ELF_MACHINE_X86_64 = 0x3E  # AMD x86-64

# Program header types
PT_LOAD = 1

# Program header flags
PF_X = 1  # Executable
PF_W = 2  # Writable
PF_R = 4  # Readable

# Code for our user program
# This runs in ring 3, prints to serial port, halts
# Using NASM syntax converted to raw bytes
code = bytes(
    [
        # _start:
        0x48,
        0xC7,
        0xC4,
        0x00,
        0x00,
        0xFF,
        0x7F,  # mov rsp, 0x7fff0000
        # Save rbp
        0x55,  # push rbp
        0x48,
        0x89,
        0xE5,  # mov rbp, rsp
        # Load message address
        0x48,
        0x8D,
        0x35,
        0x1C,
        0x00,
        0x00,
        0x00,  # lea message(%rip), rsi
        # print_loop:
        # movb (%rsi), %al
        0x0A,
        0x44,
        0x00,
        0x00,  # This is wrong, need to fix
        # Let me rewrite with correct opcodes
    ]
)

# Simpler approach - write the code manually
# This is x86_64 assembly:
#   mov rsp, 0x7fff0000     ; Set up stack
#   lea rsi, [rel message]  ; Load message address
# print_char:
#   mov al, [rsi]          ; Load character
#   test al, al            ; Check if null
#   jz halt                ; If null, halt
#   call serial_putc        ; Print character
#   inc rsi                ; Next character
#   jmp print_char         ; Repeat
# halt:
#   cli
#   hlt
#   jmp halt
# serial_putc:
#   mov dx, 0x3fd          ; Line status register
# wait:
#   in al, dx
#   test al, 0x20          ; Check TX buffer empty
#   jz wait
#   mov dx, 0x3f8          ; Data register
#   out dx, al             ; Send character
#   ret

code = bytearray(
    [
        # _start: set up stack
        0x48,
        0xC7,
        0xC4,
        0x00,
        0x00,
        0xFF,
        0x7F,  # mov rsp, 0x7fff0000
        0x55,  # push rbp
        0x48,
        0x89,
        0xE5,  # mov rbp, rsp
        # lea message into rsi (relative addressing)
        0x48,
        0x8D,
        0x35,
        0x1F,
        0x00,
        0x00,
        0x00,  # lea 0x1f(%rip), rsi  (offset to be adjusted)
        # print_loop:
        0x0A,
        0x06,  # mov al, [rsi]
        0x84,
        0xC0,  # test al, al
        0x74,
        0x14,  # jz halt (to be fixed)
        0xE8,
        0x0C,
        0x00,
        0x00,
        0x00,  # call serial_putc (relative offset)
        0x48,
        0xFF,
        0xC6,  # inc rsi
        0xEB,
        0xF0,  # jmp print_loop
        # halt:
        0xFA,  # cli
        0xF4,  # hlt
        0xEB,
        0xFC,  # jmp halt
        # serial_putc:
        # Wait for TX buffer
        0x66,
        0xBA,
        0xFD,
        0x03,  # mov dx, 0x3fd
        0xEC,  # in al, dx
        0xA8,
        0x20,  # test al, 0x20
        0x75,
        0xF8,  # jnz wait (short -6)
        # Send character
        0x66,
        0xBA,
        0xF8,
        0x03,  # mov dx, 0x3f8
        0xEE,  # out dx, al
        0xC3,  # ret
        # Pad to alignment
        0x00,
        0x00,
        0x00,
        0x00,
    ]
)

message = b"Hello from user mode!\r\n\0"

# Align to page size (0x1000)
CODE_SIZE = len(code) + len(message)
ALIGN = 0x1000
p_align = ((CODE_SIZE + ALIGN - 1) // ALIGN) * ALIGN

# Virtual address where code will be loaded
VADDR = 0x400000


# Build the ELF file
def build_elf():
    # ELF Header (64 bytes)
    elf_header = bytearray(64)

    # Magic
    elf_header[0:4] = ELF_MAGIC
    # Class (64-bit)
    elf_header[4:5] = bytes([ELF_CLASS_64])
    # Endian (little)
    elf_header[5:6] = bytes([ELF_DATA_LSB])
    # ELF version
    elf_header[6:7] = bytes([ELF_VERSION])
    # OS ABI (UNIX - System V)
    elf_header[7:8] = bytes([0])
    # Padding (7 bytes)
    elf_header[8:16] = b"\x00" * 8
    # Type (EXEC)
    elf_header[16:18] = struct.pack("<H", ELF_TYPE_EXEC)
    # Machine (x86-64)
    elf_header[18:20] = struct.pack("<H", ELF_MACHINE_X86_64)
    # Version
    elf_header[20:24] = struct.pack("<I", ELF_VERSION)
    # Entry point
    elf_header[24:32] = struct.pack("<Q", VADDR + 64)  # After program headers
    # Program header offset
    elf_header[32:40] = struct.pack("<Q", 64)  # Right after ELF header
    # Section header offset (we don't have sections)
    elf_header[40:48] = struct.pack("<Q", 0)
    # Flags
    elf_header[48:52] = struct.pack("<I", 0)
    # ELF header size
    elf_header[52:54] = struct.pack("<H", 64)
    # Program header size
    elf_header[54:56] = struct.pack("<H", 56)  # One program header
    # Number of program headers
    elf_header[56:58] = struct.pack("<H", 1)
    # Section header size
    elf_header[58:60] = struct.pack("<H", 0)
    # Number of section headers
    elf_header[60:62] = struct.pack("<H", 0)
    # Section header string index
    elf_header[62:64] = struct.pack("<H", 0)

    # Program Header (56 bytes)
    # PT_LOAD
    phdr = bytearray(56)
    phdr[0:4] = struct.pack("<I", PT_LOAD)
    # Flags: readable + executable
    phdr[4:8] = struct.pack("<I", PF_R | PF_X)
    # Offset (file offset where segment starts)
    phdr[8:16] = struct.pack("<Q", 64 + 56)  # After ELF header + program header
    # Virtual address
    phdr[16:24] = struct.pack("<Q", VADDR)
    # Physical address (same for our purposes)
    phdr[24:32] = struct.pack("<Q", VADDR)
    # File size
    phdr[32:40] = struct.pack("<Q", len(code) + len(message))
    # Memory size
    phdr[40:48] = struct.pack("<Q", len(code) + len(message))
    # Alignment
    phdr[48:56] = struct.pack("<Q", 0x1000)

    # Build the file
    elf = bytes(elf_header) + bytes(phdr) + code + message

    return elf


if __name__ == "__main__":
    elf_data = build_elf()
    output_file = "user_test.elf"
    with open(output_file, "wb") as f:
        f.write(elf_data)
    print(f"Created {output_file}: {len(elf_data)} bytes")
    print(f"Entry point: 0x{VADDR + 64:x}")
