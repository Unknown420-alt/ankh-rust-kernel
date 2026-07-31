//! PCI Bus — configuration space access and device enumeration

use crate::kernel::io;

const PCI_CONFIG_ADDR: u16 = 0xCF8;
const PCI_CONFIG_DATA: u16 = 0xCFC;

/// Read a 32-bit value from PCI config space
pub unsafe fn pci_read(bus: u8, device: u8, function: u8, offset: u8) -> u32 {
    let addr = 0x80000000u32
        | ((bus as u32) << 16)
        | ((device as u32) << 11)
        | ((function as u32) << 8)
        | ((offset as u32) & 0xFC);
    io::outl(PCI_CONFIG_ADDR, addr);
    io::inl(PCI_CONFIG_DATA)
}

/// Write a 32-bit value to PCI config space
pub unsafe fn pci_write(bus: u8, device: u8, function: u8, offset: u8, value: u32) {
    let addr = 0x80000000u32
        | ((bus as u32) << 16)
        | ((device as u32) << 11)
        | ((function as u32) << 8)
        | ((offset as u32) & 0xFC);
    io::outl(PCI_CONFIG_ADDR, addr);
    io::outl(PCI_CONFIG_DATA, value);
}

/// PCI device info
#[derive(Debug, Clone, Copy)]
pub struct PciDevice {
    pub bus: u8,
    pub device: u8,
    pub function: u8,
    pub vendor_id: u16,
    pub device_id: u16,
    pub class: u8,
    pub subclass: u8,
    pub prog_if: u8,
    pub bar0: u32,
    pub bar1: u32,
    pub bar4: u32,
    pub bar5: u32,
    pub irq: u8,
}

/// Scan PCI bus and find all devices matching vendor/device ID (H62: scan all 8 functions)
pub fn pci_scan_device(vendor: u16, device: u16) -> Option<PciDevice> {
    use crate::kernel::io::{early_print, early_print_hex};
    for bus in 0..256u16 {
        for dev in 0..32u16 {
            for func in 0..8u8 {
                unsafe {
                    let vendev = pci_read(bus as u8, dev as u8, func, 0x00);
                    let vid = vendev as u16;
                    let did = (vendev >> 16) as u16;
                    if vid == 0xFFFF || vid == 0 {
                        // For function 0, if no device, skip entire slot
                        if func == 0 { break; }
                        continue;
                    }
                    if vid == vendor && did == device {
                        let class_rev = pci_read(bus as u8, dev as u8, func, 0x08);
                        let bar0 = pci_read(bus as u8, dev as u8, func, 0x10);
                        let bar1 = pci_read(bus as u8, dev as u8, func, 0x14);
                        let bar4 = pci_read(bus as u8, dev as u8, func, 0x20);
                        let bar5 = pci_read(bus as u8, dev as u8, func, 0x24);
                        let irq_line = pci_read(bus as u8, dev as u8, func, 0x3C) as u8;

                    // Enable bus mastering (bit 2), memory space (bit 1), I/O space (bit 0)
                    let cmd = pci_read(bus as u8, dev as u8, func, 0x04);
                    pci_write(bus as u8, dev as u8, func, 0x04, cmd | 0x07);

                    // Re-read BARs after enabling
                    let bar0 = pci_read(bus as u8, dev as u8, func, 0x10);
                    let bar1 = pci_read(bus as u8, dev as u8, func, 0x14);
                    let bar4 = pci_read(bus as u8, dev as u8, func, 0x20);
                    let bar5 = pci_read(bus as u8, dev as u8, func, 0x24);

                    // Size the BAR: write 0xFFFFFFFF, read back, mask to get size
                    pci_write(bus as u8, dev as u8, func, 0x10, 0xFFFFFFFF);
                    let bar0_size = !(pci_read(bus as u8, dev as u8, func, 0x10) & 0xFFFFFFF0) + 1;
                    pci_write(bus as u8, dev as u8, func, 0x10, bar0); // restore

                    early_print("[PCI] bus=");
                    early_print_hex(bus as usize);
                    early_print(" dev=");
                    early_print_hex(dev as usize);
                    early_print(" func=");
                    early_print_hex(func as usize);
                    early_print(" BAR0=0x");
                    early_print_hex(bar0 as usize);
                    early_print(" type=");
                    early_print_hex((bar0 & 1) as usize);
                    early_print(" size=0x");
                    early_print_hex(bar0_size as usize);
                    early_print(" BAR1=0x");
                    early_print_hex(bar1 as usize);
                    early_print(" type=");
                    early_print_hex((bar1 & 1) as usize);
                    early_print(" BAR4=0x");
                    early_print_hex(bar4 as usize);
                    early_print(" type=");
                    early_print_hex((bar4 & 1) as usize);
                    early_print("\n");

                    return Some(PciDevice {
                        bus: bus as u8,
                        device: dev as u8,
                        function: func,
                        vendor_id: vid,
                        device_id: did,
                        class: (class_rev >> 24) as u8,
                        subclass: (class_rev >> 16) as u8,
                        prog_if: (class_rev >> 8) as u8,
                        bar0,
                        bar1,
                        bar4,
                        bar5,
                        irq: irq_line,
                    });
                    }
                }
            }
        }
    }
    None
}

/// Scan all PCI devices and print info
pub fn pci_scan_all() {
    use crate::kernel::io::{early_print, early_print_hex};
    for bus in 0..256u16 {
        for dev in 0..32u16 {
            unsafe {
                let vendev = pci_read(bus as u8, dev as u8, 0, 0x00);
                let vid = vendev as u16;
                let did = (vendev >> 16) as u16;
                if vid == 0xFFFF || vid == 0 {
                    continue;
                }
                early_print("[PCI] ");
                early_print_hex(bus as usize);
                early_print(":");
                early_print_hex(dev as usize);
                early_print(" vendor=");
                early_print_hex(vid as usize);
                early_print(" device=");
                early_print_hex(did as usize);
                early_print("\n");
            }
        }
    }
}
