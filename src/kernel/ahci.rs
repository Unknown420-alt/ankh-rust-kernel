//! AHCI (Advanced Host Controller Interface) SATA Driver
//!
//! Implements the `BlockDevice` trait for AHCI-connected SATA drives.
//! Supports DMA data transfers via polling mode (no interrupts).
//!
//! ## PCI Discovery
//! Scans for a controller with class=0x01, subclass=0x06, prog_if=0x01
//! using the existing PCI I/O-port config-space functions from `pci.rs`.
//!
//! ## HBA Initialization
//! Maps the AHCI memory BAR (BAR5 / ABAR), reads capabilities, resets,
//! enables AHCI mode, then scans ports for attached SATA devices.
//!
//! ## BlockDevice Trait
//! `AhciBlockDevice` wraps a detected SATA port and implements
//! `read_sectors` / `write_sectors` using READ/WRITE DMA EXT
//! (0x25 / 0x35) via HBA DMA.

use crate::kernel::blockdev::{BlockDevice, BLOCK_SIZE};
use crate::kernel::heap::{kmalloc_aligned, kfree};
use crate::kernel::io::early_print;
use core::ptr::{read_volatile, write_volatile};

// ═══════════════════════════════════════════════════════════════════
// Global HBA register offsets  (AHCI 1.3 §3.1)
// ═══════════════════════════════════════════════════════════════════

const HBA_CAP: usize = 0x00;
const HBA_GHC: usize = 0x04;
const HBA_IS: usize = 0x08;
const HBA_PI: usize = 0x0C;
const HBA_VS: usize = 0x10;
const HBA_CAP2: usize = 0x24;
const HBA_BOHC: usize = 0x28;

// ═══════════════════════════════════════════════════════════════════
// Port register offsets  (AHCI 1.3 §3.3)
// Each port: 0x80 bytes, base = 0x100 + port * 0x80
// ═══════════════════════════════════════════════════════════════════

const PORT_CLB: usize = 0x00;
const PORT_CLBU: usize = 0x04;
const PORT_FB: usize = 0x08;
const PORT_FBU: usize = 0x0C;
const PORT_IS: usize = 0x10;
const PORT_IE: usize = 0x14;
const PORT_CMD: usize = 0x18;
const PORT_TFD: usize = 0x20;
const PORT_SIG: usize = 0x24;
const PORT_SSTS: usize = 0x28;
const PORT_SCTL: usize = 0x2C;
const PORT_SERR: usize = 0x30;
const PORT_SACT: usize = 0x34;
const PORT_CI: usize = 0x38;
const PORT_SNTF: usize = 0x3C;

// ═══════════════════════════════════════════════════════════════════
// Bit-field constants
// ═══════════════════════════════════════════════════════════════════

// GHC
const GHC_AE: u32 = 1 << 31;
const GHC_IE: u32 = 1 << 1;
const GHC_HR: u32 = 1 << 0;

// PxCMD
const CMD_ST: u32 = 1 << 0;
const CMD_FRE: u32 = 1 << 4;
const CMD_FR: u32 = 1 << 14;
const CMD_CR: u32 = 1 << 15;
const CMD_POD: u32 = 1 << 2;
const CMD_SUD: u32 = 1 << 1;

// PxSSTS
const SSTS_DET_MASK: u32 = 0x0F;
const SSTS_DET_PRESENT: u32 = 3;
const SSTS_IPM_MASK: u32 = 0x0F00;
const SSTS_IPM_ACTIVE: u32 = 0x0100;

// PxSIG
const SIG_SATA: u32 = 0x00000101;

// ATA commands
const ATA_CMD_IDENTIFY: u8 = 0xEC;
const ATA_CMD_READ_DMA_EXT: u8 = 0x25;
const ATA_CMD_WRITE_DMA_EXT: u8 = 0x35;

// FIS types
const FIS_TYPE_H2D: u8 = 0x27;

// PRD
const PRD_IOC: u32 = 1 << 31;

// PCI class codes
const AHCI_PCI_CLASS: u8 = 0x01;
const AHCI_PCI_SUBCLASS: u8 = 0x06;
const AHCI_PCI_PROG_IF: u8 = 0x01;

// Misc
const MAX_PORTS: usize = 32;
const PRD_ENTRIES: usize = 1;

// ═══════════════════════════════════════════════════════════════════
// Data structures
// ═══════════════════════════════════════════════════════════════════

/// Host-to-Device Register FIS (20 bytes).
#[repr(C, packed)]
struct H2dRegFis {
    fis_type: u8,         // 0x27
    pm_port_c: u8,        // [3:0] PM port, bit 7 = C (command)
    command: u8,          // ATA command
    features_low: u8,
    lba0: u8,
    lba1: u8,
    lba2: u8,
    device: u8,
    lba3: u8,
    lba4: u8,
    lba5: u8,
    features_high: u8,
    count_low: u8,
    count_high: u8,
    icc: u8,
    control: u8,
    _rsvd: [u8; 4],
}

/// Command Header (32 bytes per slot).
#[repr(C, packed)]
struct CmdHeader {
    cfl: u8,              // FIS length in DWORDS (bits 4:0)
    _pmp_flags: u8,       // [7]=ATAPI, [5]=Write, [0]=Prefetchable
    prdbc: u16,           // PRD byte count (updated by HBA)
    prdtl: u32,           // PRD table length (entries)
    ctba: u32,            // Command Table Base Address (low)
    ctbau: u32,           // Command Table Base Address (high)
    _rsvd: [u32; 4],
}

/// Physical Region Descriptor Entry (16 bytes).
#[repr(C, packed)]
struct PrdEntry {
    dba: u32,             // Data Base Address (low)
    dbau: u32,            // Data Base Address (high)
    _rsvd: u32,
    dbc: u32,             // [21:0] = count-1, [31] = IOC
}

/// Command Table (128-byte aligned).
#[repr(C)]
struct CmdTable {
    cfis: [u8; 64],
    _atapi: [u8; 16],
    _rsvd2: [u8; 48],
    prdt: [PrdEntry; PRD_ENTRIES],
}

// ═══════════════════════════════════════════════════════════════════
// Device state
// ═══════════════════════════════════════════════════════════════════

#[derive(Clone, Copy)]
pub struct AhciDriveInfo {
    pub present: bool,
    pub sectors: u64,
    pub model: [u8; 40],
}

impl AhciDriveInfo {
    const fn empty() -> Self {
        AhciDriveInfo { present: false, sectors: 0, model: [0u8; 40] }
    }
}

#[derive(Copy, Clone)]
struct PortMem {
    cmd_list: *mut u8,
    rx_fis: *mut u8,
    cmd_table: *mut u8,
    dma_buf: *mut u8,
}

pub struct AhciHba {
    abar: *mut u8,
    n_ports: usize,
    ports_impl: u32,
    drives: [AhciDriveInfo; MAX_PORTS],
    port_mem: [Option<PortMem>; MAX_PORTS],
}

/// Global AHCI HBA singleton.
pub static mut AHCI_HBA: Option<AhciHba> = None;

// ═══════════════════════════════════════════════════════════════════
// MMIO helpers
// ═══════════════════════════════════════════════════════════════════

#[inline(always)]
unsafe fn mmio_r32(addr: *mut u8, off: usize) -> u32 {
    read_volatile(addr.add(off) as *const u32)
}
#[inline(always)]
unsafe fn mmio_w32(addr: *mut u8, off: usize, v: u32) {
    write_volatile(addr.add(off) as *mut u32, v)
}
#[inline(always)]
fn port_base(port: usize) -> usize { 0x100 + port * 0x80 }
#[inline(always)]
unsafe fn port_r32(abar: *mut u8, port: usize, reg: usize) -> u32 {
    mmio_r32(abar, port_base(port) + reg)
}
#[inline(always)]
unsafe fn port_w32(abar: *mut u8, port: usize, reg: usize, v: u32) {
    mmio_w32(abar, port_base(port) + reg, v)
}

// ═══════════════════════════════════════════════════════════════════
// Timeout
// ═══════════════════════════════════════════════════════════════════

#[inline(always)]
fn rdtsc() -> u64 {
    let (lo, hi): (u32, u32);
    unsafe { core::arch::asm!("rdtsc", out("eax") lo, out("edx") hi, options(nomem, nostack)); }
    (hi as u64) << 32 | lo as u64
}

unsafe fn port_poll_set(abar: *mut u8, port: usize, reg: usize, mask: u32, us: u64) -> bool {
    let deadline = rdtsc().wrapping_add(us * 2000);
    while port_r32(abar, port, reg) & mask == 0 {
        if rdtsc() > deadline { return false; }
        core::hint::spin_loop();
    }
    true
}

unsafe fn port_poll_clr(abar: *mut u8, port: usize, reg: usize, mask: u32, us: u64) -> bool {
    let deadline = rdtsc().wrapping_add(us * 2000);
    while port_r32(abar, port, reg) & mask != 0 {
        if rdtsc() > deadline { return false; }
        core::hint::spin_loop();
    }
    true
}

// ═══════════════════════════════════════════════════════════════════
// HBA init
// ═══════════════════════════════════════════════════════════════════

unsafe fn hba_reset(abar: *mut u8) -> bool {
    let ghc = mmio_r32(abar, HBA_GHC);
    mmio_w32(abar, HBA_GHC, ghc & !GHC_AE);
    core::hint::spin_loop();
    mmio_w32(abar, HBA_GHC, GHC_HR);
    let deadline = rdtsc().wrapping_add(1_000_000 * 2000);
    while mmio_r32(abar, HBA_GHC) & GHC_HR != 0 {
        if rdtsc() > deadline { return false; }
        core::hint::spin_loop();
    }
    true
}

unsafe fn hba_init(abar: *mut u8) -> Result<AhciHba, &'static str> {
    if !hba_reset(abar) { return Err("HBA reset timeout"); }

    let ghc = mmio_r32(abar, HBA_GHC);
    mmio_w32(abar, HBA_GHC, ghc | GHC_AE);

    let cap = mmio_r32(abar, HBA_CAP);
    let n_ports = ((cap & 0x1F) + 1) as usize;
    let ports_impl = mmio_r32(abar, HBA_PI);

    early_print("[AHCI] CAP=0x");
    crate::kernel::io::early_print_hex(cap as usize);
    early_print(" PI=0x");
    crate::kernel::io::early_print_hex(ports_impl as usize);
    early_print(" ports=");
    crate::kernel::io::early_print_hex(n_ports);
    early_print("\n");

    Ok(AhciHba {
        abar,
        n_ports,
        ports_impl,
        drives: [AhciDriveInfo::empty(); MAX_PORTS],
        port_mem: [None::<PortMem>; MAX_PORTS],
    })
}

// ═══════════════════════════════════════════════════════════════════
// Port helpers
// ═══════════════════════════════════════════════════════════════════

unsafe fn alloc_port_mem() -> Option<PortMem> {
    let cmd_list = kmalloc_aligned(1024, 1024);
    let rx_fis = kmalloc_aligned(256, 256);
    let cmd_table = kmalloc_aligned(256, 128);
    let dma_buf = kmalloc_aligned(512, 128);

    if cmd_list.is_null() || rx_fis.is_null() || cmd_table.is_null() || dma_buf.is_null() {
        if !cmd_list.is_null() { kfree(cmd_list); }
        if !rx_fis.is_null() { kfree(rx_fis); }
        if !cmd_table.is_null() { kfree(cmd_table); }
        if !dma_buf.is_null() { kfree(dma_buf); }
        return None;
    }

    core::ptr::write_bytes(cmd_list, 0, 1024);
    core::ptr::write_bytes(rx_fis, 0, 256);
    core::ptr::write_bytes(cmd_table, 0, 256);
    core::ptr::write_bytes(dma_buf, 0, 512);

    Some(PortMem { cmd_list, rx_fis, cmd_table, dma_buf })
}

unsafe fn port_has_device(abar: *mut u8, port: usize) -> bool {
    let ssts = port_r32(abar, port, PORT_SSTS);
    let det = ssts & SSTS_DET_MASK;
    let ipm = (ssts & SSTS_IPM_MASK) >> 8;
    det == SSTS_DET_PRESENT && ipm == 1
}

unsafe fn port_init(abar: *mut u8, port: usize, mem: &PortMem) -> Result<(), &'static str> {
    let cmd = port_r32(abar, port, PORT_CMD);
    if cmd & (CMD_ST | CMD_CR | CMD_FR) != 0 {
        port_w32(abar, port, PORT_CMD, cmd & !(CMD_ST | CMD_FRE));
        if !port_poll_clr(abar, port, PORT_CMD, CMD_CR | CMD_FR, 100_000) {
            return Err("port not idle");
        }
    }

    port_w32(abar, port, PORT_SERR, 0xFFFFFFFF);
    port_w32(abar, port, PORT_CLB, mem.cmd_list as u32);
    port_w32(abar, port, PORT_CLBU, (mem.cmd_list as u64 >> 32) as u32);
    port_w32(abar, port, PORT_FB, mem.rx_fis as u32);
    port_w32(abar, port, PORT_FBU, (mem.rx_fis as u64 >> 32) as u32);
    port_w32(abar, port, PORT_IS, 0xFFFFFFFF);

    let v = CMD_FRE | CMD_POD | CMD_SUD | CMD_ST;
    port_w32(abar, port, PORT_CMD, v);

    if !port_poll_set(abar, port, PORT_CMD, CMD_FR, 100_000) {
        return Err("FR not set");
    }
    Ok(())
}

// ═══════════════════════════════════════════════════════════════════
// Command submission
// ═══════════════════════════════════════════════════════════════════

unsafe fn submit_cmd(
    abar: *mut u8,
    port: usize,
    mem: &PortMem,
    fis: &H2dRegFis,
    write: bool,
    buf: *mut u8,
    nbytes: u32,
) -> bool {
    if !port_poll_clr(abar, port, PORT_CI, 1, 500_000) {
        early_print("[AHCI] CI stuck\n");
        return false;
    }

    let hdr = mem.cmd_list as *mut CmdHeader;
    core::ptr::write_bytes(hdr, 0, core::mem::size_of::<CmdHeader>());

    let fis_dwords = (core::mem::size_of::<H2dRegFis>() / 4) as u8;
    (*hdr).cfl = fis_dwords;
    if write { (*hdr)._pmp_flags |= 1 << 5; }
    (*hdr).prdtl = PRD_ENTRIES as u32;
    (*hdr).ctba = mem.cmd_table as u32;
    (*hdr).ctbau = (mem.cmd_table as u64 >> 32) as u32;

    let ct = mem.cmd_table as *mut CmdTable;
    let fis_src = fis as *const H2dRegFis as *const u8;
    core::ptr::copy_nonoverlapping(fis_src, (*ct).cfis.as_mut_ptr(), core::mem::size_of::<H2dRegFis>());

    let prd = &mut (*ct).prdt[0];
    // BUGFIX: HBA DMA requires physical, not virtual address
    // Kernel uses identity mapping for low 16MB, so virt_addr == phys_addr there
    let paddr = if (buf as usize) < 0x1000000 { buf as usize } else { (buf as usize) & 0xFFFFFF }; // crude identity conversion
    prd.dba = paddr as u32;
    prd.dbau = (paddr as u64 >> 32) as u32;
    prd.dbc = (nbytes - 1) | PRD_IOC;

    port_w32(abar, port, PORT_IS, 0xFFFFFFFF);
    port_w32(abar, port, PORT_CI, 1);

    if !port_poll_clr(abar, port, PORT_CI, 1, 5_000_000) {
        early_print("[AHCI] Cmd timeout\n");
        return false;
    }

    if port_r32(abar, port, PORT_TFD) & 0x01 != 0 {
        let serr = port_r32(abar, port, PORT_SERR);
        let is = port_r32(abar, port, PORT_IS);
        early_print("[AHCI] ERR TFD=0x");
        crate::kernel::io::early_print_hex(port_r32(abar, port, PORT_TFD) as usize);
        early_print(" SERR=0x");
        crate::kernel::io::early_print_hex(serr as usize);
        early_print("\n");
        port_w32(abar, port, PORT_SERR, serr);
        port_w32(abar, port, PORT_IS, is);
        return false;
    }

    let is = port_r32(abar, port, PORT_IS);
    if is != 0 { port_w32(abar, port, PORT_IS, is); }
    true
}

// ═══════════════════════════════════════════════════════════════════
// IDENTIFY DEVICE
// ═══════════════════════════════════════════════════════════════════

unsafe fn identify_device(abar: *mut u8, port: usize, mem: &PortMem) -> Option<AhciDriveInfo> {
    let fis = H2dRegFis {
        fis_type: FIS_TYPE_H2D,
        pm_port_c: 0x80,
        command: ATA_CMD_IDENTIFY,
        features_low: 0,
        lba0: 0, lba1: 0, lba2: 0,
        device: 0,
        lba3: 0, lba4: 0, lba5: 0,
        features_high: 0,
        count_low: 0, count_high: 0,
        icc: 0, control: 0,
        _rsvd: [0u8; 4],
    };

    if !submit_cmd(abar, port, mem, &fis, false, mem.dma_buf, 512) {
        return None;
    }

    let ident = mem.dma_buf as *const u16;
    let mut info = AhciDriveInfo::empty();
    info.present = true;

    // Model string: words 27–46 (40 bytes, byte-swapped)
    for i in 0..40 {
        let w = *ident.add(27 + i / 2);
        info.model[i] = if i & 1 == 0 { (w >> 8) as u8 } else { (w & 0xFF) as u8 };
    }

    // Sector count
    if *ident.add(83) & (1 << 10) != 0 {
        info.sectors = *ident.add(100) as u64
            | (*ident.add(101) as u64) << 16
            | (*ident.add(102) as u64) << 32
            | (*ident.add(103) as u64) << 48;
    } else {
        info.sectors = *ident.add(60) as u64 | (*ident.add(61) as u64) << 16;
    }

    Some(info)
}

// ═══════════════════════════════════════════════════════════════════
// BlockDevice implementation
// ═══════════════════════════════════════════════════════════════════

pub struct AhciBlockDevice {
    port: usize,
    total_sectors: u64,
}

impl AhciBlockDevice {
    pub fn new(port: usize) -> Self {
        unsafe {
            let sectors = match AHCI_HBA.as_ref() {
                Some(hba) if port < MAX_PORTS && hba.drives[port].present => hba.drives[port].sectors,
                _ => 0,
            };
            AhciBlockDevice { port, total_sectors: sectors }
        }
    }
}

impl BlockDevice for AhciBlockDevice {
    fn read_sectors(&self, lba: u64, count: u32, buf: &mut [u8]) -> Result<(), i32> {
        unsafe {
            let hba = match AHCI_HBA.as_mut() {
                Some(h) => h,
                None => return Err(-19),
            };
            let mem = match hba.port_mem[self.port].as_ref() {
                Some(m) => m,
                None => return Err(-19),
            };

            for i in 0..count {
                let slba = lba + i as u64;
                let fis = H2dRegFis {
                    fis_type: FIS_TYPE_H2D,
                    pm_port_c: 0x80,
                    command: ATA_CMD_READ_DMA_EXT,
                    features_low: 0,
                    lba0: slba as u8, lba1: (slba >> 8) as u8, lba2: (slba >> 16) as u8,
                    device: 0x40,
                    lba3: (slba >> 24) as u8, lba4: (slba >> 32) as u8, lba5: (slba >> 40) as u8,
                    features_high: 0,
                    count_low: 1, count_high: 0,
                    icc: 0, control: 0,
                    _rsvd: [0u8; 4],
                };
                if !submit_cmd(hba.abar, self.port, mem, &fis, false, mem.dma_buf, 512) {
                    return Err(-5);
                }
                let dst = i as usize * BLOCK_SIZE;
                let end = (dst + BLOCK_SIZE).min(buf.len());
                core::ptr::copy_nonoverlapping(mem.dma_buf, buf.as_mut_ptr().add(dst), end - dst);
            }
        }
        Ok(())
    }

    fn write_sectors(&self, lba: u64, count: u32, buf: &[u8]) -> Result<(), i32> {
        unsafe {
            let hba = match AHCI_HBA.as_mut() {
                Some(h) => h,
                None => return Err(-19),
            };
            let mem = match hba.port_mem[self.port].as_ref() {
                Some(m) => m,
                None => return Err(-19),
            };

            for i in 0..count {
                let slba = lba + i as u64;
                let src = i as usize * BLOCK_SIZE;
                let end = (src + BLOCK_SIZE).min(buf.len());
                core::ptr::copy_nonoverlapping(buf.as_ptr().add(src), mem.dma_buf, end - src);

                let fis = H2dRegFis {
                    fis_type: FIS_TYPE_H2D,
                    pm_port_c: 0x80,
                    command: ATA_CMD_WRITE_DMA_EXT,
                    features_low: 0,
                    lba0: slba as u8, lba1: (slba >> 8) as u8, lba2: (slba >> 16) as u8,
                    device: 0x40,
                    lba3: (slba >> 24) as u8, lba4: (slba >> 32) as u8, lba5: (slba >> 40) as u8,
                    features_high: 0,
                    count_low: 1, count_high: 0,
                    icc: 0, control: 0,
                    _rsvd: [0u8; 4],
                };
                if !submit_cmd(hba.abar, self.port, mem, &fis, true, mem.dma_buf, 512) {
                    return Err(-5);
                }
            }
        }
        Ok(())
    }

    fn total_sectors(&self) -> u64 { self.total_sectors }

    fn name(&self) -> &str {
        static NAMES: [&str; 8] = [
            "ahci0", "ahci1", "ahci2", "ahci3",
            "ahci4", "ahci5", "ahci6", "ahci7",
        ];
        if self.port < 8 { NAMES[self.port] } else { "ahci" }
    }
}

// ═══════════════════════════════════════════════════════════════════
// Public init
// ═══════════════════════════════════════════════════════════════════

/// Initialize the AHCI driver: scan PCI, init HBA, detect devices.
/// Returns true if at least one SATA device was found.
pub fn init() -> bool {
    unsafe {
        early_print("[AHCI] Scanning PCI for SATA controller...\n");

        let dev = match find_ahci_pci() {
            Some(d) => d,
            None => {
                early_print("[AHCI] No AHCI controller found\n");
                return false;
            }
        };

        early_print("[AHCI] Found vendor=0x");
        crate::kernel::io::early_print_hex(dev.vendor_id as usize);
        early_print(" device=0x");
        crate::kernel::io::early_print_hex(dev.device_id as usize);
        early_print(" (");
        crate::kernel::io::early_print_hex(dev.bus as usize);
        early_print(":");
        crate::kernel::io::early_print_hex(dev.device as usize);
        early_print(".");
        crate::kernel::io::early_print_hex(dev.function as usize);
        early_print(")\n");

        let abar_phys = (dev.bar5 & 0xFFFFFFF0) as usize;
        if abar_phys == 0 {
            early_print("[AHCI] BAR5 is zero\n");
            return false;
        }

        early_print("[AHCI] ABAR @ phys 0x");
        crate::kernel::io::early_print_hex(abar_phys);
        early_print("\n");

        let abar = abar_phys as *mut u8;

        let mut hba = match hba_init(abar) {
            Ok(h) => h,
            Err(e) => { early_print("[AHCI] "); early_print(e); early_print("\n"); return false; }
        };

        let mut found = false;

        for port in 0..hba.n_ports.min(MAX_PORTS) {
            if (hba.ports_impl >> port) & 1 == 0 { continue; }
            if !port_has_device(abar, port) { continue; }

            let sig = port_r32(abar, port, PORT_SIG);
            if sig != SIG_SATA {
                early_print("[AHCI] Port ");
                crate::kernel::io::early_print_hex(port);
                early_print(": sig 0x");
                crate::kernel::io::early_print_hex(sig as usize);
                early_print(" (non-SATA)\n");
                continue;
            }

            early_print("[AHCI] Port ");
            crate::kernel::io::early_print_hex(port);
            early_print(": SATA detected\n");

            let mem = match alloc_port_mem() {
                Some(m) => m,
                None => { early_print("[AHCI] OOM\n"); continue; }
            };

            if let Err(e) = port_init(abar, port, &mem) {
                early_print("[AHCI] Port init: "); early_print(e); early_print("\n");
                kfree(mem.cmd_list); kfree(mem.rx_fis); kfree(mem.cmd_table); kfree(mem.dma_buf);
                continue;
            }

            let info = match identify_device(abar, port, &mem) {
                Some(i) => i,
                None => {
                    early_print("[AHCI] IDENTIFY failed\n");
                    kfree(mem.cmd_list); kfree(mem.rx_fis); kfree(mem.cmd_table); kfree(mem.dma_buf);
                    continue;
                }
            };

            hba.drives[port] = info;
            hba.port_mem[port] = Some(mem);
            found = true;

            early_print("[AHCI]   Model: ");
            print_model(&info.model);
            early_print("\n");
            let mb = info.sectors * 512 / (1024 * 1024);
            early_print("[AHCI]   Sectors: ");
            crate::kernel::io::early_print_hex(info.sectors as usize);
            early_print(" (");
            crate::kernel::io::early_print_hex(mb as usize);
            early_print(" MB)\n");
        }

        AHCI_HBA = Some(hba);

        if found { early_print("[OK] AHCI driver initialized\n"); }
        else { early_print("[AHCI] No SATA devices found\n"); }

        found
    }
}

/// Scan PCI buses for AHCI controller (class=0x01, subclass=0x06, prog_if=0x01).
unsafe fn find_ahci_pci() -> Option<crate::kernel::pci::PciDevice> {
    use crate::kernel::pci::{pci_read, pci_write};

    for bus in 0..256u16 {
        for dev in 0..32u16 {
            for func in 0..8u8 {
                let vd = pci_read(bus as u8, dev as u8, func, 0x00);
                let vid = vd as u16;
                let did = (vd >> 16) as u16;
                if vid == 0xFFFF || vid == 0 { if func == 0 { break; } continue; }

                let cr = pci_read(bus as u8, dev as u8, func, 0x08);
                let cls = (cr >> 24) as u8;
                let scl = (cr >> 16) as u8;
                let pif = (cr >> 8) as u8;

                if cls == AHCI_PCI_CLASS && scl == AHCI_PCI_SUBCLASS && pif == AHCI_PCI_PROG_IF {
                    let bar5 = pci_read(bus as u8, dev as u8, func, 0x24);
                    let irq = pci_read(bus as u8, dev as u8, func, 0x3C) as u8;

                    let cmd = pci_read(bus as u8, dev as u8, func, 0x04);
                    pci_write(bus as u8, dev as u8, func, 0x04, cmd | 0x06);

                    let bar5 = pci_read(bus as u8, dev as u8, func, 0x24);

                    return Some(crate::kernel::pci::PciDevice {
                        bus: bus as u8, device: dev as u8, function: func,
                        vendor_id: vid, device_id: did,
                        class: cls, subclass: scl, prog_if: pif,
                        bar0: 0, bar1: 0, bar4: 0, bar5, irq,
                    });
                }
            }
        }
    }
    None
}

/// Print an ATA model string (byte-swapped, space-padded).
fn print_model(model: &[u8; 40]) {
    let end = model.iter()
        .rposition(|&c| c != b' ' && c != 0)
        .map(|p| p + 1)
        .unwrap_or(0);
    if end > 0 {
        early_print(core::str::from_utf8(&model[..end]).unwrap_or("?"));
    }
}
