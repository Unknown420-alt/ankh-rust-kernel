//! VGA Graphics Mode — VESA BIOS Extensions via PCI VGA device
//!
//! Probes PCI for QEMU/Bochs VGA, sets a graphics mode via VBE I/O ports,
//! and exposes the linear framebuffer for the GPU rendering stack.

use crate::kernel::io::{early_print, early_print_hex, inw, outw};

/// VBE I/O ports (Bochs/QEMU VGA)
const VBE_INDEX: u16 = 0x01CE;
const VBE_DATA: u16 = 0x01CF;

/// VBE register indices
const VBE_XRES: u16 = 0x01;
const VBE_YRES: u16 = 0x02;
const VBE_BPP: u16 = 0x03;
const VBE_ENABLE: u16 = 0x04;
const VBE_BANK: u16 = 0x05;

/// QEMU/Bochs VGA PCI IDs
const BOCHS_VENDOR: u16 = 0x1234;
const BOCHS_DEVICE: u16 = 0x1111;

/// Cirrus Logic VGA (also common in QEMU)
const CIRRUS_VENDOR: u16 = 0x1013;
const CIRRUS_DEVICE: u16 = 0x00B8;

/// VGA graphics state
pub struct VgaGraphics {
    pub fb_phys: usize,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub bpp: u32,
    pub pitch: u32,
    pub active: bool,
}

/// Global VGA graphics state
pub static mut VGA: VgaGraphics = VgaGraphics {
    fb_phys: 0, width: 0, height: 0, stride: 0, bpp: 0, pitch: 0, active: false,
};

/// Write a VBE register
unsafe fn vbe_write(reg: u16, val: u16) {
    outw(VBE_INDEX, reg);
    outw(VBE_DATA, val);
}

/// Read a VBE register
unsafe fn vbe_read(reg: u16) -> u16 {
    outw(VBE_INDEX, reg);
    inw(VBE_DATA)
}

/// Find the VGA device on PCI and return its BAR0 (framebuffer address)
fn find_vga_bar0() -> Option<u32> {
    unsafe {
        for bus in 0..4u16 {
            for dev in 0..32u16 {
                let vendev = crate::kernel::pci::pci_read(bus as u8, dev as u8, 0, 0x00);
                let vid = vendev as u16;
                let did = (vendev >> 16) as u16;
                if vid == 0xFFFF || vid == 0 { continue; }

                // Match Bochs VGA or Cirrus Logic VGA
                if (vid == BOCHS_VENDOR && did == BOCHS_DEVICE) ||
                   (vid == CIRRUS_VENDOR && did == CIRRUS_DEVICE) {
                    // Enable memory space access
                    let cmd = crate::kernel::pci::pci_read(bus as u8, dev as u8, 0, 0x04);
                    crate::kernel::pci::pci_write(bus as u8, dev as u8, 0, 0x04, cmd | 0x02);

                    let bar0 = crate::kernel::pci::pci_read(bus as u8, dev as u8, 0, 0x10);
                    early_print("[VGA] Found PCI VGA: vendor=0x");
                    early_print_hex(vid as usize);
                    early_print(" device=0x");
                    early_print_hex(did as usize);
                    early_print(" BAR0=0x");
                    early_print_hex(bar0 as usize);
                    early_print("\n");
                    return Some(bar0);
                }
            }
        }
    }
    None
}

/// Initialize VGA graphics mode.
///
/// Tries to set mode via VBE (Bochs/QEMU), falls back to VGA text mode.
/// Returns true if graphics mode was set successfully.
pub fn init_graphics(width: u32, height: u32, bpp: u32) -> bool {
    unsafe {
        early_print("[VGA] Probing PCI for VGA device...\n");

        let bar0 = match find_vga_bar0() {
            Some(addr) => addr,
            None => {
                early_print("[VGA] No PCI VGA found, staying in text mode\n");
                return false;
            }
        };

        // Try to enable VBE mode via Bochs/QEMU VBE I/O ports
        // First, disable VBE to reset
        vbe_write(VBE_ENABLE, 0x00);

        // Set resolution
        vbe_write(VBE_XRES, width as u16);
        vbe_write(VBE_YRES, height as u16);
        vbe_write(VBE_BPP, bpp as u16);

        // Enable VBE
        vbe_write(VBE_ENABLE, 0x01);

        // Verify the mode was set
        let actual_x = vbe_read(VBE_XRES);
        let actual_y = vbe_read(VBE_YRES);
        let actual_bpp = vbe_read(VBE_BPP);

        if actual_x == 0 || actual_y == 0 {
            early_print("[VGA] VBE mode set failed, trying VGA mode 0x12 (640x480x4)\n");
            // Fall back to standard VGA mode 0x12 (640x480, 4bpp planar)
            // via BIOS INT 0x10 — but we're in protected mode, so skip
            early_print("[VGA] Cannot set VGA mode from protected mode\n");
            early_print("[VGA] Staying in text mode\n");
            return false;
        }

        let framebuffer_addr = (bar0 & 0xFFFFFFF0) as usize;

        early_print("[VGA] VBE mode set: ");
        early_print_hex(actual_x as usize);
        early_print("x");
        early_print_hex(actual_y as usize);
        early_print("x");
        early_print_hex(actual_bpp as usize);
        early_print("\n");

        early_print("[VGA] Linear framebuffer at 0x");
        early_print_hex(framebuffer_addr);
        early_print("\n");

        // Compute stride (bytes per row, aligned to 4)
        let bytes_pp = (actual_bpp as u32 + 7) / 8;
        let stride = ((actual_x as u32 * bytes_pp + 3) & !3);

        VGA.fb_phys = framebuffer_addr;
        VGA.width = actual_x as u32;
        VGA.height = actual_y as u32;
        VGA.bpp = actual_bpp as u32;
        VGA.stride = stride;
        VGA.pitch = stride;
        VGA.active = true;

        // Update global framebuffer pointers in display module
        super::display::FB_BASE = framebuffer_addr;
        super::display::FB_WIDTH = VGA.width;
        super::display::FB_HEIGHT = VGA.height;
        super::display::FB_STRIDE = stride;
        super::display::FB_BPP = bytes_pp;
        super::display::FB_INITIALIZED = true;

        // Map the framebuffer into virtual memory if needed
        // For identity-mapped VGA memory (below 4MB), it should work directly
        early_print("[VGA] Graphics mode active\n");
        true
    }
}

/// Get the current VGA state
pub fn is_graphics() -> bool {
    unsafe { VGA.active }
}

/// Get the framebuffer physical address
pub fn framebuffer_addr() -> usize {
    unsafe { VGA.fb_phys }
}

/// Try to initialize VGA graphics mode, falling back to text mode.
/// This is the safe entry point called from main.rs.
pub fn try_init_graphics() {
    use super::display;

    early_print("[DISPLAY] Probing VGA graphics mode...\n");

    // First ensure text mode is initialized (fallback target)
    display::init();

    // Scan a small range of PCI for VGA device (avoid slow full scan)
    unsafe {
        for bus in 0..4u16 {
            for dev in 0..32u16 {
                let vendev = crate::kernel::pci::pci_read(bus as u8, dev as u8, 0, 0x00);
                let vid = vendev as u16;
                let did = (vendev >> 16) as u16;
                if vid == 0xFFFF || vid == 0 { continue; }

                if (vid == BOCHS_VENDOR && did == BOCHS_DEVICE) ||
                   (vid == CIRRUS_VENDOR && did == CIRRUS_DEVICE) {

                    early_print("[VGA] Found VGA: vendor=0x");
                    early_print_hex(vid as usize);
                    early_print(" device=0x");
                    early_print_hex(did as usize);
                    early_print("\n");

                    // Read BAR0 for framebuffer address
                    let bar0 = crate::kernel::pci::pci_read(bus as u8, dev as u8, 0, 0x10);
                    let fb_addr = (bar0 & 0xFFFFFFF0) as usize;

                    if fb_addr == 0 || fb_addr > 0x1000_0000 {
                        early_print("[VGA] BAR0 invalid, using text mode\n");
                        display::draw_test_pattern();
                        return;
                    }

                    early_print("[VGA] BAR0=0x");
                    early_print_hex(fb_addr);
                    early_print("\n");

                    // Try VBE mode set
                    vbe_write(VBE_ENABLE, 0x00);
                    vbe_write(VBE_XRES, 640);
                    vbe_write(VBE_YRES, 480);
                    vbe_write(VBE_BPP, 32);
                    vbe_write(VBE_ENABLE, 0x01);

                    let x = vbe_read(VBE_XRES);
                    let y = vbe_read(VBE_YRES);
                    let b = vbe_read(VBE_BPP);

                    if x == 0 || y == 0 {
                        early_print("[VGA] VBE mode set failed (returned 0), using text mode\n");
                        // Reset VBE
                        vbe_write(VBE_ENABLE, 0x00);
                        display::draw_test_pattern();
                        return;
                    }

                    let bytes_pp = 4u32; // BGRA
                    let stride = (x as u32 * bytes_pp + 3) & !3;

                    early_print("[VGA] VBE mode: ");
                    early_print_hex(x as usize);
                    early_print("x");
                    early_print_hex(y as usize);
                    early_print("x");
                    early_print_hex(b as usize);
                    early_print("\n");

                    // Update globals
                    VGA.fb_phys = fb_addr;
                    VGA.width = x as u32;
                    VGA.height = y as u32;
                    VGA.bpp = b as u32;
                    VGA.stride = stride;
                    VGA.pitch = stride;
                    VGA.active = true;

                    display::FB_BASE = fb_addr;
                    display::FB_WIDTH = VGA.width;
                    display::FB_HEIGHT = VGA.height;
                    display::FB_STRIDE = stride;
                    display::FB_BPP = bytes_pp;
                    display::FB_INITIALIZED = true;

                    early_print("[VGA] Graphics mode active at 0x");
                    early_print_hex(fb_addr);
                    early_print("\n");
                    return;
                }
            }
        }
    }

    early_print("[VGA] No VGA device found, using text mode\n");
    display::draw_test_pattern();
}
