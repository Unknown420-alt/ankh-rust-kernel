//! ACPI parser — finds RSDP, parses RSDT/XSDT, locates MADT and FADT.
//!
//! MADT provides Local APIC and I/O APIC entries for SMP.
//! FADT provides PM1a register block for proper ACPI shutdown.

use core::ptr::read_volatile;

// ── ACPI signature constants ───────────────────────────────────────────────
const RSDP_SIG: [u8; 8] = *b"RSD PTR ";
const RSDT_SIG: [u8; 4] = *b"RSDT";
const XSDT_SIG: [u8; 4] = *b"XSDT";
const MADT_SIG: [u8; 4] = *b"APIC";
const FADT_SIG: [u8; 4] = *b"FACP";

// ── MADT entry types ───────────────────────────────────────────────────────
const MADT_TYPE_LAPIC: u8 = 0;
const MADT_TYPE_IOAPIC: u8 = 1;
const MADT_TYPE_X2APIC: u8 = 9;

/// Maximum CPUs we track
pub const MAX_CPUS: usize = 8;

/// Per-CPU info discovered from MADT
#[derive(Debug, Clone, Copy)]
pub struct CpuInfo {
    pub apic_id: u32,
    pub enabled: bool,
    pub started: bool, // set to true after AP bring-up
}

/// MADT and FADT data gathered during ACPI init
pub static mut CPU_COUNT: usize = 0;
pub static mut CPUS: [CpuInfo; MAX_CPUS] = [CpuInfo {
    apic_id: 0,
    enabled: false,
    started: false,
}; MAX_CPUS];

/// I/O APIC info (we support up to 2)
pub static mut IOAPIC_COUNT: usize = 0;
pub static mut IOAPIC_ADDR: [usize; 2] = [0; 2];
pub static mut IOAPIC_GSI_BASE: [u32; 2] = [0; 2];

/// FADT PM1a register block for shutdown
pub static mut PM1A_CNT_BLK: u16 = 0;
pub static mut PM1A_CNT_LEN: u16 = 0;
pub static mut SLP_TYPA: u16 = 0; // SLP_TYP for S5 from \_S5
pub static mut SLP_TYPB: u16 = 0;

// ── RSDP (Root System Description Pointer) ─────────────────────────────────
#[repr(C, packed)]
struct Rsdp {
    signature: [u8; 8],
    checksum: u8,
    oem_id: [u8; 6],
    revision: u8,
    rsdt_addr: u32,
    // ACPI v2+ fields:
    length: u32,
    xsdt_addr: u64,
    ext_checksum: u8,
    reserved: [u8; 3],
}

// ── SDT (System Description Table) header ──────────────────────────────────
#[repr(C, packed)]
struct SdtHeader {
    signature: [u8; 4],
    length: u32,
    revision: u8,
    checksum: u8,
    oem_id: [u8; 6],
    oem_table_id: [u8; 8],
    oem_revision: u32,
    creator_id: [u32; 1],
    creator_revision: u32,
}

// ── MADT header ────────────────────────────────────────────────────────────
#[repr(C, packed)]
struct MadtHeader {
    header: SdtHeader,
    lapic_addr: u32,
    flags: u32,
    // entries follow ...
}

// ── MADT entry (common header) ─────────────────────────────────────────────
#[repr(C, packed)]
struct MadtEntryHeader {
    entry_type: u8,
    record_len: u8,
}

// ── FADT (Fixed ACPI Description Table) ────────────────────────────────────
#[repr(C, packed)]
struct Fadt {
    header: SdtHeader,
    firmware_ctrl: u32,
    dsdt_addr: u32,
    // field reserved in ACPI 2.0+
    _reserved: u8,
    preferred_pm_profile: u8,
    sci_int: u16,
    smi_cmd: u32,
    acpi_enable: u8,
    acpi_disable: u8,
    s4bios_req: u8,
    pstate_cnt: u8,
    pm1a_evt_blk: u32,
    pm1b_evt_blk: u32,
    pm1a_cnt_blk: u32,
    pm1b_cnt_blk: u32,
    pm2_cnt_blk: u32,
    pm_tmr_blk: u32,
    gpe0_blk: u32,
    gpe1_blk: u32,
    pm1_evt_len: u8,
    pm1_cnt_len: u8,
    pm2_cnt_len: u8,
    pm_tmr_len: u8,
    gpe0_blk_len: u8,
    gpe1_blk_len: u8,
    gpe1_base: u8,
    _cst_cnt: u8,
    p_lvl2_lat: u16,
    p_lvl3_lat: u16,
    flush_size: u16,
    flush_stride: u16,
    duty_offset: u8,
    duty_width: u8,
    day_alrm: u8,
    mon_alrm: u8,
    century: u8,
    ia_pc_flags: u16,
    _reserved2: u8,
    flags: u32,
    reset_reg: [u8; 12],
    reset_value: u8,
    _reserved3: [u8; 3],
    x_firmware_ctrl: u64,
    x_dsdt: u64,
    x_pm1a_cnt_blk: [u8; 12],
    x_pm1b_cnt_blk: [u8; 12],
}

/// Checksum: sum of all bytes in `data` must == 0 (mod 256).
fn checksum_valid(data: &[u8]) -> bool {
    data.iter().fold(0u8, |a, b| a.wrapping_add(*b)) == 0
}

/// Read a u8 from a physical address (identity-mapped).
unsafe fn read8(addr: usize) -> u8 {
    read_volatile(addr as *const u8)
}
unsafe fn read16(addr: usize) -> u16 {
    read_volatile(addr as *const u16)
}
unsafe fn read32(addr: usize) -> u32 {
    read_volatile(addr as *const u32)
}
unsafe fn read64(addr: usize) -> u64 {
    read_volatile(addr as *const u64)
}

/// Scan EBDA range for RSDP signature.
fn find_rsdp() -> Option<usize> {
    // Standard BIOS scan area for RSDP
    let mut addr = 0xE_0000usize;
    while addr < 0x1_00000 {
        unsafe {
            let ptr = addr as *const u8;
            let mut ok = true;
            for i in 0..8 {
                if read_volatile(ptr.add(i)) != RSDP_SIG[i] {
                    ok = false;
                    break;
                }
            }
            if ok {
                return Some(addr);
            }
        }
        addr += 16;
    }

    // Also try EBDA (0x40:0x0E)
    unsafe {
        let ebda_seg = read16(0x40E) as usize;
        if ebda_seg != 0 {
            let ebda_base = ebda_seg * 16;
            let mut addr = ebda_base;
            let end = ebda_base + 1024;
            while addr < end {
                let ptr = addr as *const u8;
                let mut ok = true;
                for i in 0..8 {
                    if read_volatile(ptr.add(i)) != RSDP_SIG[i] {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    return Some(addr);
                }
                addr += 16;
            }
        }
    }

    None
}

/// Parse the MADT to discover CPUs and I/O APICs.
unsafe fn parse_madt(madt_addr: usize) {
    let entries_offset = madt_addr + core::mem::size_of::<MadtHeader>();
    let madt_len = (*(madt_addr as *const MadtHeader)).header.length as usize;
    let total = madt_len - core::mem::size_of::<MadtHeader>() - 8; // -8 for reserved area fluctuation

    let mut cpu_idx = 0usize;
    let mut offset = 0usize;

    // First, initialize the BSP
    let bsp_lapic = crate::arch::apic::lapic::get_id() as u32;

    while offset < total && cpu_idx < MAX_CPUS {
        let entry_addr = entries_offset + offset;
        let entry_type = read8(entry_addr);
        let record_len = read8(entry_addr + 1) as usize;
        if record_len < 2 {
            break;
        }

        match entry_type {
            MADT_TYPE_LAPIC => {
                // struct: type(1) len(1) acpi_id(1) apic_id(1) flags(4)
                if record_len >= 8 {
                    let acpi_processor_id = read8(entry_addr + 2);
                    let apic_id = read8(entry_addr + 3) as u32;
                    let flags = read32(entry_addr + 4);
                    let enabled = (flags & 1) != 0;

                    if enabled {
                        CPUS[cpu_idx] = CpuInfo {
                            apic_id: apic_id as u32,
                            enabled: true,
                            started: apic_id == bsp_lapic, // BSP is already running
                        };
                        cpu_idx += 1;
                    }
                }
            }
            MADT_TYPE_X2APIC => {
                // struct: type(1) len(1) reserved(2) apic_id(4) flags(4) acpi_id(4)
                if record_len >= 12 {
                    let apic_id = read32(entry_addr + 4);
                    let flags = read32(entry_addr + 8);
                    let enabled = (flags & 1) != 0;

                    if enabled {
                        CPUS[cpu_idx] = CpuInfo {
                            apic_id,
                            enabled: true,
                            started: apic_id == bsp_lapic,
                        };
                        cpu_idx += 1;
                    }
                }
            }
            MADT_TYPE_IOAPIC => {
                // struct: type(1) len(1) id(1) reserved(1) addr(4) gsi_base(4)
                if record_len >= 12 && IOAPIC_COUNT < 2 {
                    let ioapic_addr = read32(entry_addr + 4) as usize;
                    let gsi_base = read32(entry_addr + 8);
                    IOAPIC_ADDR[IOAPIC_COUNT] = ioapic_addr;
                    IOAPIC_GSI_BASE[IOAPIC_COUNT] = gsi_base;
                    IOAPIC_COUNT += 1;
                }
            }
            _ => {} // skip unknown types
        }

        offset += record_len;
    }

    CPU_COUNT = if cpu_idx > 0 { cpu_idx } else { 1 };
}

/// Parse FADT to find PM1a register block for proper ACPI shutdown.
unsafe fn parse_fadt(fadt_addr: usize) {
    let fadt = &*(fadt_addr as *const Fadt);
    PM1A_CNT_BLK = (fadt.pm1a_cnt_blk & 0xFFFF) as u16;
    PM1A_CNT_LEN = fadt.pm1_cnt_len as u16;

    // If the 32-bit pm1a_cnt_blk is 0, try the 64-bit extended one
    if PM1A_CNT_BLK == 0 {
        // x_pm1a_cnt_blk is a 12-byte Generic Address Structure:
        // space_id(1), bit_width(1), bit_offset(1), access_size(1), address(8)
        let x_addr = fadt_addr + core::mem::offset_of!(Fadt, x_pm1a_cnt_blk);
        let addr_space = read8(x_addr); // 0 = system memory, 1 = system I/O
        if addr_space == 1 {
            PM1A_CNT_BLK = read64(x_addr + 4) as u16;
            PM1A_CNT_LEN = read8(x_addr + 1) as u16;
        }
    }
}

/// Walk RSDT (32-bit pointers) to find a table with the given signature.
unsafe fn find_table_rsdt(rsdt_addr: usize, sig: [u8; 4]) -> Option<usize> {
    let rsdt_len = (*(rsdt_addr as *const SdtHeader)).length as usize;
    let entry_count = (rsdt_len - core::mem::size_of::<SdtHeader>()) / 4;
    for i in 0..entry_count {
        let entry_addr = read32(rsdt_addr + core::mem::size_of::<SdtHeader>() + i * 4) as usize;
        let ptr = entry_addr as *const u32;
        if read_volatile(ptr) == u32::from_ne_bytes(sig) {
            return Some(entry_addr);
        }
    }
    None
}

/// Walk XSDT (64-bit pointers) to find a table with the given signature.
unsafe fn find_table_xsdt(xsdt_addr: usize, sig: [u8; 4]) -> Option<usize> {
    let xsdt_len = (*(xsdt_addr as *const SdtHeader)).length as usize;
    let entry_count = (xsdt_len - core::mem::size_of::<SdtHeader>()) / 8;
    for i in 0..entry_count {
        let entry_addr = read64(xsdt_addr + core::mem::size_of::<SdtHeader>() + i * 8) as usize;
        let ptr = entry_addr as *const u32;
        if read_volatile(ptr) == u32::from_ne_bytes(sig) {
            return Some(entry_addr);
        }
    }
    None
}

/// Initialize the ACPI subsystem: find RSDP, parse RSDT/XSDT, locate
/// MADT and FADT, then extract CPU and I/O APIC info.
pub fn init() {
    use crate::kernel::io::{early_print, early_print_hex};

    early_print("[ACPI] Scanning for RSDP...");

    let rsdp_phys = match find_rsdp() {
        Some(a) => {
            early_print(" found at 0x");
            early_print_hex(a);
            early_print("\n");
            a
        }
        None => {
            early_print(" not found\n");
            return;
        }
    };

    unsafe {
        let rsdp = &*(rsdp_phys as *const Rsdp);
        let revision = rsdp.revision;

        // Prefer XSDT (ACPI v2+) for 64-bit addresses
        let xsdt_addr = if revision >= 2 && rsdp.xsdt_addr != 0 {
            let addr = rsdp.xsdt_addr as usize;
            early_print("[ACPI] XSDT at 0x");
            early_print_hex(addr);
            early_print("\n");
            Some(addr)
        } else {
            None
        };

        let rsdt_addr = rsdp.rsdt_addr as usize;
        early_print("[ACPI] RSDT at 0x");
        early_print_hex(rsdt_addr);
        early_print("\n");

        // Try to find MADT
        let madt_addr = if let Some(xsdt) = xsdt_addr {
            find_table_xsdt(xsdt, MADT_SIG)
                .or_else(|| find_table_rsdt(rsdt_addr, MADT_SIG))
        } else {
            find_table_rsdt(rsdt_addr, MADT_SIG)
        };

        if let Some(madt) = madt_addr {
            early_print("[ACPI] MADT at 0x");
            early_print_hex(madt);
            early_print("\n");
            parse_madt(madt);
            early_print("[ACPI] MADT: ");
            early_print_hex(CPU_COUNT);
            early_print(" CPU(s), ");
            early_print_hex(IOAPIC_COUNT);
            early_print(" I/O APIC(s)\n");

            // Print each CPU
            for i in 0..CPU_COUNT {
                early_print("  CPU ");
                early_print_hex(i);
                early_print(": LAPIC ");
                early_print_hex(CPUS[i].apic_id as usize);
                if CPUS[i].started {
                    early_print(" (BSP)\n");
                } else {
                    early_print(" (AP)\n");
                }
            }
        } else {
            early_print("[ACPI] MADT not found — single core only\n");
            unsafe { CPU_COUNT = 1; }
            unsafe { CPUS[0] = CpuInfo {
                apic_id: crate::arch::apic::lapic::get_id() as u32,
                enabled: true,
                started: true,
            }; }
        }

        // Try to find FADT for proper shutdown
        let fadt_addr = if let Some(xsdt) = xsdt_addr {
            find_table_xsdt(xsdt, FADT_SIG)
                .or_else(|| find_table_rsdt(rsdt_addr, FADT_SIG))
        } else {
            find_table_rsdt(rsdt_addr, FADT_SIG)
        };

        if let Some(fadt) = fadt_addr {
            early_print("[ACPI] FADT at 0x");
            early_print_hex(fadt);
            early_print("\n");
            parse_fadt(fadt);
            early_print("[ACPI] PM1a CNT BLK: 0x");
            early_print_hex(PM1A_CNT_BLK as usize);
            early_print(" len=");
            early_print_hex(PM1A_CNT_LEN as usize);
            early_print("\n");
        } else {
            early_print("[ACPI] FADT not found\n");
        }
    }
}

/// ACPI shutdown using PM1a control register.
/// Falls back to QEMU hardcoded ports if FADT info is not available.
pub fn shutdown() {
    unsafe {
        let pm1a = PM1A_CNT_BLK;
        if pm1a != 0 {
            // SLP_TYP for S5 (soft-off) — typically SLP_TYP = 7 for S5 on modern HW
            let slp_typ = 7u16;
            // SLP_EN (bit 13) must be set
            let pm1a_val: u16 = crate::kernel::io::inw(pm1a);
            let sleep_val = (pm1a_val & !0x2000) | (slp_typ << 10) | (1 << 13);
            crate::kernel::io::outw(pm1a, sleep_val);

            // If PM1b exists, write there too
            // For now just fall through to QEMU fallback on timeout
        }

        // Fallback: QEMU-compatible shutdown
        crate::kernel::io::outw(0x2004, 0x1C00);
        crate::kernel::io::outw(0x604, 0x2000);
    }
    loop {
        unsafe { core::arch::asm!("hlt"); }
    }
}

/// Reboot the system (unchanged from original).
pub fn reboot() {
    unsafe {
        crate::kernel::io::outb(0x64, 0xFE);
        crate::kernel::io::outb(0xCF9, 0x06);
    }
    loop {
        unsafe { core::arch::asm!("hlt"); }
    }
}
