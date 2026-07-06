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

unsafe fn vbe_write(reg: u16, val: u16) {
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

/// Try to initialize VGA graphics mode, falling back to text mode.
pub fn try_init_graphics() {
    use super::display;

    early_print("[DISPLAY] Probing VGA graphics mode...\n");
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

                if !is_mmio {
                    early_print("[VGA] BAR0 is I/O space, using text mode\n");
                    display::draw_test_pattern();
                    return;
                }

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

                early_print("[VGA] Graphics mode ready\n");

                // Draw test pattern to prove framebuffer works
                let fb = fb_addr as *mut u8;
                let w = x as usize;
                let h = y as usize;
                let stride_us = stride as usize;

                for py in 0..h {
                    for px in 0..w {
                        let off = py * stride_us + px * 4;
                        let r = (px * 255 / w) as u8;
                        let g = (py * 255 / h) as u8;
                        let b = 128u8;
                        // BGRA format
                        core::ptr::write_volatile(fb.add(off), b);
                        core::ptr::write_volatile(fb.add(off + 1), g);
                        core::ptr::write_volatile(fb.add(off + 2), r);
                        core::ptr::write_volatile(fb.add(off + 3), 0xFF);
                    }
                }

                // Draw text using bitmap font
                use super::font::{draw_glyph, GLYPH_W, GLYPH_H};
                let msg = b"ANKH OS VGA";
                let text_x = (w - msg.len() * GLYPH_W as usize) / 2;
                let text_y = h / 2 - GLYPH_H as usize / 2;
                for (i, &ch) in msg.iter().enumerate() {
                    draw_glyph(
                        &mut super::framebuffer::Framebuffer::new(
                            fb, x, y, stride,
                            super::framebuffer::PixelFormat::Bgra8888),
                        ch, (text_x + i * GLYPH_W as usize) as u32,
                        text_y as u32,
                        super::color::Color::WHITE,
                        super::color::Color::rgb(0, 0, 80));
                }

                early_print("[VGA] Test pattern drawn\n");
                return;
            }
        }
    }

    early_print("[VGA] No VGA device found, using text mode\n");
    display::draw_test_pattern();
}
