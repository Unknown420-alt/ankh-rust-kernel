// ANKH Kernel - Multiboot Header
// The multiboot1 header is in boot32.S (the single source of truth).
// The multiboot2 header is in main.rs (MULTIBOOT2_HEADER).
// This file is retained for structural compatibility only.

#[repr(C)]
pub struct MultibootHeader {
    magic: u32,
    _architecture: u32,
    header_length: u32,
    checksum: u32,
}
