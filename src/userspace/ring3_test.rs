//! Minimal ring 3 test — just VGA writes, no syscalls, no data references.
//! Tests: (1) iretq works, (2) code at 0x390000 executes, (3) memory access works.
//!
//! This is a hand-assembled x86_64 binary blob embedded as a byte array.
//! It writes "R3OK" to VGA memory and then loops forever.
//! No RIP-relative addressing, no syscalls — just absolute VGA writes.

/// Minimal ring 3 test blob. Hand-assembled x86_64:
///   mov rax, 0xB8000        ; 48 B8 0000 B800 00000000
///   mov word [rax],   0x0F52 ; 66 C7 00 52 0F        (R)
///   mov word [rax+2], 0x0F33 ; 66 C7 42 02 33 0F      (3)
///   mov word [rax+4], 0x0F4F ; 66 C7 44 04 00 4F 0F   (O)
///   mov word [rax+6], 0x0F4B ; 66 C7 44 06 00 4B 0F   (K)
///   .loop: jmp .loop            ; EB FE
pub const RING3_TEST_BLOB: [u8; 34] = [
    0x48, 0xB8, 0x00, 0x00, 0xB8, 0x00, 0x00, 0x00, 0x00, // mov rax, 0xB8000
    0x66, 0xC7, 0x00, 0x52, 0x0F,                           // mov word [rax], 0x0F52 'R'
    0x66, 0xC7, 0x40, 0x02, 0x33, 0x0F,                     // mov word [rax+2], 0x0F33 '3'
    0x66, 0xC7, 0x40, 0x04, 0x4F, 0x0F,                     // mov word [rax+4], 0x0F4F 'O'
    0x66, 0xC7, 0x40, 0x06, 0x4B, 0x0F,                     // mov word [rax+6], 0x0F4B 'K'
    0xEB, 0xFE,                                             // jmp $
];

pub fn ring3_test_blob() -> &'static [u8] {
    &RING3_TEST_BLOB
}
