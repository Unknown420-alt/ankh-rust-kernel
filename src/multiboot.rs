// ANKH Kernel - Multiboot Header
// Placed at the beginning of the kernel for GRUB

#[repr(C)]
pub struct MultibootHeader {
    magic: u32,
    _architecture: u32,
    header_length: u32,
    checksum: u32,
}

const MAGIC: u32 = 0xE85250D6;
const ARCH: u32 = 0;
const HDRLEN: u32 = 12;

#[link_section = ".multiboot"]
#[no_mangle]
pub static MULTIBOOT_HEADER: MultibootHeader = MultibootHeader {
    magic: MAGIC,
    _architecture: ARCH,
    header_length: HDRLEN,
    checksum: (0xFFFFFFFF - (MAGIC + ARCH + HDRLEN)) + 1,
};
