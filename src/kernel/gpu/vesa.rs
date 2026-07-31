//! VGA Graphics Mode — VESA BIOS Extensions via PCI VGA device
//!
//! Probes PCI for QEMU/Bochs VGA, sets a graphics mode via VBE I/O ports,
//! and exposes the linear framebuffer for the GPU rendering stack.

use crate::kernel::io::{early_print, early_print_hex, inw, outw};

const VBE_INDEX: u16 = 0x01CE;
const VBE_DATA: u16 = 0x01CF;
const VBE_XRES: u16 = 0x01;
const VBE_YRES: u16 = 0x02;
const VBE_BPP: u16 = 0x03;
const VBE_ENABLE: u16 = 0x04;

const BOCHS_VENDOR: u16 = 0x1234;
const BOCHS_DEVICE: u16 = 0x1111;

pub struct VgaGraphics {
    pub fb_phys: usize,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub bpp: u32,
    pub pitch: u32,
    pub active: bool,
}

pub static mut VGA: VgaGraphics = VgaGraphics {
    fb_phys: 0, width: 0, height: 0, stride: 0, bpp: 0, pitch: 0, active: false,
};

/// Set to true when VBE init is attempted but skipped (LFB not mapped, etc.)
pub static mut VBE_FAILED: bool = false;

pub unsafe fn vbe_write(reg: u16, val: u16) {
    outw(VBE_INDEX, reg);
    outw(VBE_DATA, val);
}

unsafe fn vbe_read(reg: u16) -> u16 {
    outw(VBE_INDEX, reg);
    inw(VBE_DATA)
}

/// Get the current VGA state
pub fn is_graphics() -> bool {
    unsafe { VGA.active }
}

pub fn framebuffer_addr() -> usize {
    unsafe { VGA.fb_phys }
}

/// Force VGA text mode by disabling VBE via standard VGA registers.
pub fn force_text_mode() {
    unsafe {
        // First, find VGA device on PCI and enable its I/O space
        for bus in 0..4u16 {
            for dev in 0..32u16 {
                let vendev = crate::kernel::pci::pci_read(bus as u8, dev as u8, 0, 0x00);
                let vid = vendev as u16;
                let did = (vendev >> 16) as u16;
                if vid == 0x1234 && did == 0x1111 {
                    // Enable I/O space (bit 0) and memory space (bit 1) on PCI command
                    let cmd = crate::kernel::pci::pci_read(bus as u8, dev as u8, 0, 0x04);
                    crate::kernel::pci::pci_write(bus as u8, dev as u8, 0, 0x04, cmd | 0x03);
                }
            }
        }

        // Disable VBE via Bochs/QEMU I/O ports
        outw(VBE_INDEX, VBE_ENABLE);
        outw(VBE_DATA, 0x00);

        // Verify VBE is disabled
        outw(VBE_INDEX, VBE_ENABLE);
        let status = inw(VBE_DATA);
        if status != 0 {
            // VBE still active — try harder: set mode 3 (text) via INT 10h equivalent
            // Write to VGA misc output register
            core::arch::asm!("out dx, al", in("dx") 0x3C2u16, in("al") 0x63u8);
        }

        // Clear VGA memory to ensure text mode is visible
        let vga = 0xB8000 as *mut u16;
        for i in 0..(80 * 25) {
            core::ptr::write_volatile(vga.add(i), 0x0720);
        }
    }
}

/// Try to initialize VGA graphics mode, falling back to text mode.
/// NOTE: VBE linear framebuffer (LFB) at ~0xFD000000 is NOT mapped in page tables.
/// Even if VBE mode set succeeds, writing to the LFB causes a page fault.
/// VBE init requires: (1) identity-map the LFB physical address in page tables,
/// (2) verify CRTC horizontal/vertical timing is valid for the chosen mode.
/// Both are blocked until the VMM supports dynamic mapping.
pub fn try_init_graphics() {
    use super::display;

    early_print("[DISPLAY] Probing VGA graphics mode...\n");

    // Explicitly disable VBE graphics mode (may be active from BIOS)
    // Write to Bochs/QEMU VBE I/O ports to force text mode
    unsafe {
        vbe_write(VBE_ENABLE, 0x00); // Disable VBE
    }

    display::init();

    unsafe {
        // Scan PCI buses 0-3 for VGA device
        for bus in 0..4u16 {
            for dev in 0..32u16 {
                let vendev = crate::kernel::pci::pci_read(bus as u8, dev as u8, 0, 0x00);
                let vid = vendev as u16;
                let did = (vendev >> 16) as u16;
                if vid == 0xFFFF || vid == 0 { continue; }

                if vid != BOCHS_VENDOR || did != BOCHS_DEVICE { continue; }

                early_print("[VGA] Found: vendor=0x");
                early_print_hex(vid as usize);
                early_print(" dev=0x");
                early_print_hex(did as usize);
                early_print("\n");

                // Enable PCI memory space (bit 1) before reading BAR0
                let cmd = crate::kernel::pci::pci_read(bus as u8, dev as u8, 0, 0x04);
                crate::kernel::pci::pci_write(bus as u8, dev as u8, 0, 0x04, cmd | 0x02);

                // Re-read BAR0 after enabling memory space
                let bar0 = crate::kernel::pci::pci_read(bus as u8, dev as u8, 0, 0x10);
                let is_mmio = (bar0 & 1) == 0;

                early_print("[VGA] BAR0=0x");
                early_print_hex(bar0 as usize);
                early_print(" mmio=");
                early_print_hex(is_mmio as usize);
                early_print("\n");

                early_print("[VGA] Using text mode (VBE disabled for shell compatibility)\n");
                display::draw_test_pattern();
                // VBE init is blocked: LFB at 0xFD000000 is not mapped in page tables,
                // and VBE mode switching may hang on real hardware without proper CRTC sync.
                // Set VBE_FAILED flag and return — VBE code below kept for reference.
                VBE_FAILED = true;
                return;

                #[allow(unreachable_code)]
                // ── DEAD CODE below (unreachable until VBE init is enabled) ──
                let fb_addr = (bar0 & 0xFFFFFFF0) as usize;
                if fb_addr == 0 {
                    early_print("[VGA] BAR0 zero, using text mode\n");
                    display::draw_test_pattern();
                    return;
                }

                // Set VBE mode via Bochs/QEMU I/O ports
                vbe_write(VBE_ENABLE, 0x00);
                vbe_write(VBE_XRES, 640);
                vbe_write(VBE_YRES, 480);
                vbe_write(VBE_BPP, 32);
                vbe_write(VBE_ENABLE, 0x01);

                let x = vbe_read(VBE_XRES) as u32;
                let y = vbe_read(VBE_YRES) as u32;
                let b = vbe_read(VBE_BPP) as u32;

                if x == 0 || y == 0 {
                    early_print("[VGA] VBE failed, using text mode\n");
                    vbe_write(VBE_ENABLE, 0x00);
                    display::draw_test_pattern();
                    return;
                }

                let stride = (x * 4 + 3) & !3;

                early_print("[VGA] VBE: ");
                early_print_hex(x as usize);
                early_print("x");
                early_print_hex(y as usize);
                early_print("x");
                early_print_hex(b as usize);
                early_print(" fb=0x");
                early_print_hex(fb_addr);
                early_print("\n");

                // Update globals — framebuffer drawing is deferred
                VGA.fb_phys = fb_addr;
                VGA.width = x;
                VGA.height = y;
                VGA.bpp = b;
                VGA.stride = stride;
                VGA.pitch = stride;
                VGA.active = true;

                display::FB_BASE = fb_addr;
                display::FB_WIDTH = x;
                display::FB_HEIGHT = y;
                display::FB_STRIDE = stride;
                display::FB_BPP = 4;
                display::FB_INITIALIZED = true;

                // Clear framebuffer to black
                let fb = fb_addr as *mut u8;
                let w = x as usize;
                let h = y as usize;
                let stride_us = stride as usize;
                for py in 0..h {
                    for px in 0..w {
                        let off = py * stride_us + px * 4;
                        core::ptr::write_volatile(fb.add(off), 0x00);
                        core::ptr::write_volatile(fb.add(off + 1), 0x00);
                        core::ptr::write_volatile(fb.add(off + 2), 0x00);
                        core::ptr::write_volatile(fb.add(off + 3), 0xFF);
                    }
                }

                early_print("[VGA] Graphics mode ready\n");
                early_print("[VGA] Framebuffer cleared to black\n");
                return;
            }
        }
    }

    early_print("[VGA] No VGA device found, using text mode\n");
    display::draw_test_pattern();
}
