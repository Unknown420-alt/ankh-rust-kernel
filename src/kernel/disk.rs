//! ATA/IDE Disk Driver for ANKH Kernel
//! Supports PIO mode LBA28 and LBA48

fn u64_to_str(mut n: u64) -> &'static str {
    static mut BUF: [u8; 24] = [0u8; 24];
    if n == 0 {
        return "0";
    }
    unsafe {
        let mut len = 0;
        while n > 0 {
            BUF[22 - len] = b'0' + (n % 10) as u8;
            n /= 10;
            len += 1;
        }
        core::str::from_utf8_unchecked(&BUF[23 - len..23])
    }
}

// --- x86 port I/O helpers ---

#[inline(always)]
unsafe fn inb(port: u16) -> u8 {
    let val: u8;
    core::arch::asm!("in al, dx", out("al") val, in("dx") port, options(nomem, nostack));
    val
}

#[inline(always)]
unsafe fn inw(port: u16) -> u16 {
    let val: u16;
    core::arch::asm!("in ax, dx", out("ax") val, in("dx") port, options(nomem, nostack));
    val
}

#[inline(always)]
unsafe fn outb(port: u16, val: u8) {
    core::arch::asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack));
}

#[inline(always)]
unsafe fn outw(port: u16, val: u16) {
    core::arch::asm!("out dx, ax", in("dx") port, in("ax") val, options(nomem, nostack));
}

#[inline(always)]
unsafe fn read_tsc() -> u64 {
    let low: u32;
    let high: u32;
    core::arch::asm!("rdtsc", out("eax") low, out("edx") high, options(nomem, nostack));
    (high as u64) << 32 | low as u64
}

#[derive(Debug, Clone, Copy)]
pub struct DiskDevice {
    pub present: bool,
    pub is_lba48: bool,
    pub sectors: u64,
    pub model: [u8; 40],
    pub serial: [u8; 20],
}

impl DiskDevice {
    pub const fn new() -> Self {
        DiskDevice {
            present: false,
            is_lba48: false,
            sectors: 0,
            model: [0u8; 40],
            serial: [0u8; 20],
        }
    }
}

pub struct AtaChannel {
    pub base: u16,
    pub ctrl: u16,
    pub irq: u8,
    pub master: DiskDevice,
    pub slave: DiskDevice,
}

impl AtaChannel {
    pub const fn new(base: u16, ctrl: u16, irq: u8) -> Self {
        AtaChannel {
            base,
            ctrl,
            irq,
            master: DiskDevice::new(),
            slave: DiskDevice::new(),
        }
    }

    fn read_reg(&self, reg: u8) -> u8 {
        unsafe { inb(self.base + reg as u16) }
    }

    fn write_reg(&self, reg: u8, val: u8) {
        unsafe { outb(self.base + reg as u16, val); }
    }

    fn read_ctrl(&self, reg: u8) -> u8 {
        unsafe { inb(self.ctrl + reg as u16) }
    }

    fn write_ctrl(&self, reg: u8, val: u8) {
        unsafe { outb(self.ctrl + reg as u16, val); }
    }

    /// TSC timeout: ~1 second at 2 GHz = 2_000_000_000 cycles.
    /// Use a generous bound so that even deeply-pipelined CPUs or
    /// virtual machines have enough headroom.
    // H63: ~1 second at 2 GHz (was 10M = 5ms, too short for VMs)
    const TSC_TIMEOUT: u64 = 2_000_000_000;

    fn wait_ready(&self) -> bool {
        let deadline = unsafe { read_tsc().wrapping_add(Self::TSC_TIMEOUT) };
        loop {
            let status = self.read_reg(7);
            if status & 0x80 == 0 {
                return true;
            }
            if unsafe { read_tsc() } > deadline {
                return false;
            }
            core::hint::spin_loop();
        }
    }

    fn wait_drq(&self) -> bool {
        let deadline = unsafe { read_tsc().wrapping_add(Self::TSC_TIMEOUT) };
        loop {
            let status = self.read_reg(7);
            if status & 0x08 != 0 {
                return true;
            }
            if status & 0x01 != 0 {
                return false;
            }
            if unsafe { read_tsc() } > deadline {
                return false;
            }
            core::hint::spin_loop();
        }
    }

    /// Send IDENTIFY DEVICE command (0xEC) and read 256 words of IDENTIFY data.
    /// Returns `None` if no device responds or an error occurs.
    fn identify_device(&self, slave: bool) -> Option<[u16; 256]> {
        let drive = if slave { 0xB0 } else { 0xA0 };
        self.write_reg(6, drive);
        if !self.wait_ready() {
            return None;
        }
        self.write_reg(7, 0xEC); // IDENTIFY DEVICE
        if !self.wait_ready() {
            return None;
        }
        let status = self.read_reg(7);
        if status == 0 || status & 0x01 != 0 {
            return None; // no device or error
        }
        // Read 256 words (512 bytes) from the DATA port
        let mut buf = [0u16; 256];
        for word in buf.iter_mut() {
            *word = unsafe { inw(self.base) };
        }
        Some(buf)
    }

    /// Parse IDENTIFY data into a DiskDevice.
    fn parse_identify(ident: &[u16; 256]) -> DiskDevice {
        let mut dev = DiskDevice::new();
        dev.present = true;

        // Extract serial number (words 10-19, 20 bytes, byte-swapped)
        for i in 0..20 {
            let w = ident[10 + i / 2];
            dev.serial[i] = if i % 2 == 0 {
                (w >> 8) as u8
            } else {
                (w & 0xFF) as u8
            };
        }

        // Extract model number (words 27-46, 40 bytes, byte-swapped)
        for i in 0..40 {
            let w = ident[27 + i / 2];
            dev.model[i] = if i % 2 == 0 {
                (w >> 8) as u8
            } else {
                (w & 0xFF) as u8
            };
        }

        // Check LBA48 support: word 83 bit 10 = 1 means LBA48 supported
        dev.is_lba48 = (ident[83] & (1 << 10)) != 0;

        // Get sector count
        if dev.is_lba48 {
            // Words 100-103: 64-bit LBA48 sector count (little-endian words)
            dev.sectors = ident[100] as u64
                | (ident[101] as u64) << 16
                | (ident[102] as u64) << 32
                | (ident[103] as u64) << 48;
        } else {
            // Words 60-61: 28-bit LBA28 sector count
            dev.sectors = ident[60] as u64 | (ident[61] as u64) << 16;
        }

        dev
    }

    pub fn init(&mut self) {
        self.write_ctrl(2, 0x04); // L28: Assert SRST (bit 2) then deassert

        // Identify master
        if let Some(ident) = self.identify_device(false) {
            self.master = Self::parse_identify(&ident);
        }

        // Identify slave
        if let Some(ident) = self.identify_device(true) {
            self.slave = Self::parse_identify(&ident);
        }
    }

    pub fn read_sector(&self, slave: bool, lba: u64, buffer: &mut [u8; 512]) -> bool {
        if !self.wait_ready() {
            return false;
        }

        // Device/Head register value: bit6=LBA, bit4=drive select
        let drive_lba = if slave { 0xF0 } else { 0xE0 };

        if (if slave { self.slave.is_lba48 } else { self.master.is_lba48 }) && lba > 0x0FFF_FFFF {
            // LBA48 READ SECTOR EXT (0x24)
            // Write high registers first, then low registers
            self.write_reg(6, drive_lba);
            self.write_reg(1, 0x00);                              // Features high
            self.write_reg(2, 0x00);                              // Sector count high
            self.write_reg(3, ((lba >> 24) & 0xFF) as u8);        // LBA3
            self.write_reg(4, ((lba >> 32) & 0xFF) as u8);        // LBA4
            self.write_reg(5, ((lba >> 40) & 0xFF) as u8);        // LBA5
            self.write_reg(1, 0x00);                              // Features low
            self.write_reg(2, 1);                                 // Sector count low
            self.write_reg(3, (lba & 0xFF) as u8);                // LBA0
            self.write_reg(4, ((lba >> 8) & 0xFF) as u8);         // LBA1
            self.write_reg(5, ((lba >> 16) & 0xFF) as u8);        // LBA2
            self.write_reg(7, 0x24);                              // READ SECTOR EXT
        } else {
            // LBA28 READ SECTOR (0x20)
            self.write_reg(6, drive_lba | ((lba >> 24) & 0x0F) as u8);
            self.write_reg(2, 1);
            self.write_reg(3, (lba & 0xFF) as u8);
            self.write_reg(4, ((lba >> 8) & 0xFF) as u8);
            self.write_reg(5, ((lba >> 16) & 0xFF) as u8);
            self.write_reg(7, 0x20);
        }

        if !self.wait_drq() {
            return false;
        }

        // Read 256 words (512 bytes) from the DATA port using 16-bit I/O
        for i in 0..256 {
            let val = unsafe { inw(self.base) };
            let bytes = val.to_le_bytes();
            if i * 2 < 512 {
                buffer[i * 2] = bytes[0];
                if i * 2 + 1 < 512 {
                    buffer[i * 2 + 1] = bytes[1];
                }
            }
        }

        let _ = self.read_reg(7);
        true
    }

    pub fn write_sector(&self, slave: bool, lba: u64, buffer: &[u8; 512]) -> bool {
        if !self.wait_ready() {
            return false;
        }

        let drive_lba = if slave { 0xF0 } else { 0xE0 };

        if (if slave { self.slave.is_lba48 } else { self.master.is_lba48 }) && lba > 0x0FFF_FFFF {
            // LBA48 WRITE SECTOR EXT (0x34)
            // Write high registers first, then low registers
            self.write_reg(6, drive_lba);
            self.write_reg(1, 0x00);                              // Features high
            self.write_reg(2, 0x00);                              // Sector count high
            self.write_reg(3, ((lba >> 24) & 0xFF) as u8);        // LBA3
            self.write_reg(4, ((lba >> 32) & 0xFF) as u8);        // LBA4
            self.write_reg(5, ((lba >> 40) & 0xFF) as u8);        // LBA5
            self.write_reg(1, 0x00);                              // Features low
            self.write_reg(2, 1);                                 // Sector count low
            self.write_reg(3, (lba & 0xFF) as u8);                // LBA0
            self.write_reg(4, ((lba >> 8) & 0xFF) as u8);         // LBA1
            self.write_reg(5, ((lba >> 16) & 0xFF) as u8);        // LBA2
            self.write_reg(7, 0x34);                              // WRITE SECTOR EXT
        } else {
            // LBA28 WRITE SECTOR (0x30)
            self.write_reg(6, drive_lba | ((lba >> 24) & 0x0F) as u8);
            self.write_reg(2, 1);
            self.write_reg(3, (lba & 0xFF) as u8);
            self.write_reg(4, ((lba >> 8) & 0xFF) as u8);
            self.write_reg(5, ((lba >> 16) & 0xFF) as u8);
            self.write_reg(7, 0x30);
        }

        if !self.wait_drq() {
            return false;
        }

        // Write 256 words to DATA port using 16-bit I/O (outw)
        for i in 0..256 {
            let low = buffer[i * 2];
            let high = buffer.get(i * 2 + 1).copied().unwrap_or(0);
            let val = low as u16 | (high as u16) << 8;
            unsafe { outw(self.base, val); }
        }

        // Cache flush (FLUSH CACHE command)
        {
            let deadline = unsafe { read_tsc().wrapping_add(Self::TSC_TIMEOUT) };
            self.write_reg(7, 0xE7);
            loop {
                let status = self.read_reg(7);
                if status & 0x80 == 0 {
                    break;
                }
                if unsafe { read_tsc() } > deadline {
                    return false;
                }
                core::hint::spin_loop();
            }
        }
        true
    }
}

pub static mut PRIMARY_CHANNEL: AtaChannel = AtaChannel::new(0x1F0, 0x3F6, 14);
pub static mut SECONDARY_CHANNEL: AtaChannel = AtaChannel::new(0x170, 0x376, 15);

/// Helper to format a raw byte-swapped ATA model/serial string.
fn ata_string(raw: &[u8]) -> &str {
    // Find end of string (first NUL or non-ASCII)
    let end = raw.iter().position(|&c| c == 0 || c < 0x20 || c > 0x7E).unwrap_or(raw.len());
    // Use a static buffer for the result
    fn trim_ata<'a>(buf: &'a mut [u8; 64], raw: &'a [u8], end: usize) -> &'a str {
        let out = &mut buf[..end];
        out.copy_from_slice(&raw[..end]);
        // Trim trailing spaces (ATA pads with spaces)
        let trimmed = out.iter().rposition(|&c| c != b' ').map(|p| p + 1).unwrap_or(0);
        let s = core::str::from_utf8(&out[..trimmed]).unwrap_or("");
        s
    }
    static mut BUF: [u8; 64] = [0u8; 64];
    unsafe { trim_ata(&mut BUF, raw, end) }
}

pub fn init() {
    use crate::kernel::io::early_print;

    unsafe {
        PRIMARY_CHANNEL.init();
        SECONDARY_CHANNEL.init();

        if PRIMARY_CHANNEL.master.present {
            let model = ata_string(&PRIMARY_CHANNEL.master.model);
            early_print("[ATA] Primary master: ");
            early_print(model);
            early_print(" (");
            early_print(u64_to_str(PRIMARY_CHANNEL.master.sectors));
            early_print(" sectors, ");
            if PRIMARY_CHANNEL.master.is_lba48 {
                early_print("LBA48)\n");
            } else {
                early_print("LBA28)\n");
            }
        }
        if PRIMARY_CHANNEL.slave.present {
            let model = ata_string(&PRIMARY_CHANNEL.slave.model);
            early_print("[ATA] Primary slave: ");
            early_print(model);
            early_print(" (");
            early_print(u64_to_str(PRIMARY_CHANNEL.slave.sectors));
            early_print(" sectors, ");
            if PRIMARY_CHANNEL.slave.is_lba48 {
                early_print("LBA48)\n");
            } else {
                early_print("LBA28)\n");
            }
        }
        if SECONDARY_CHANNEL.master.present {
            let model = ata_string(&SECONDARY_CHANNEL.master.model);
            early_print("[ATA] Secondary master: ");
            early_print(model);
            early_print("\n");
        }
        if SECONDARY_CHANNEL.slave.present {
            let model = ata_string(&SECONDARY_CHANNEL.slave.model);
            early_print("[ATA] Secondary slave: ");
            early_print(model);
            early_print("\n");
        }
    }

    early_print("[OK] ATA disk driver initialized\n");
}

pub fn read_sector(drive: u8, lba: u64, buffer: &mut [u8; 512]) -> bool {
    unsafe {
        if drive < 2 { PRIMARY_CHANNEL.read_sector(drive != 0, lba, buffer) }
        else { SECONDARY_CHANNEL.read_sector(drive != 2, lba, buffer) }
    }
}

pub fn write_sector(drive: u8, lba: u64, buffer: &[u8; 512]) -> bool {
    unsafe {
        if drive < 2 { PRIMARY_CHANNEL.write_sector(drive != 0, lba, buffer) }
        else { SECONDARY_CHANNEL.write_sector(drive != 2, lba, buffer) }
    }
}

/// Check if any disk is present
pub fn disk_present() -> bool {
    unsafe { PRIMARY_CHANNEL.master.present || PRIMARY_CHANNEL.slave.present || SECONDARY_CHANNEL.master.present || SECONDARY_CHANNEL.slave.present }
}

/// Handle a `DeviceRequest` by performing actual ATA PIO I/O.
/// This replaces the validation-only stub in `device.rs::handle_request`.
pub fn handle_request(request: &crate::kernel::device::DeviceRequest) -> crate::kernel::device::DeviceResponse {
    use crate::kernel::device::{DeviceOperation, DeviceResponse};

    // Determine drive number from device_id (0 = master, 1 = slave)
    let drive = if request.device_id == 0 { 0u8 } else { 1u8 };

    // Calculate LBA from byte offset (512 bytes/sector)
    let lba = request.offset / 512;

    match request.operation {
        DeviceOperation::Read => {
            let mut sector = [0u8; 512];
            if unsafe { PRIMARY_CHANNEL.read_sector(drive != 0, lba, &mut sector) } {
                // Copy sector data to the caller's buffer
                let copy_len = sector.len().min(request.buffer_size);
                unsafe {
                    core::ptr::copy_nonoverlapping(
                        sector.as_ptr(),
                        request.buffer_addr as *mut u8,
                        copy_len,
                    );
                }
                DeviceResponse {
                    success: true,
                    bytes_transferred: copy_len,
                    error_code: 0,
                }
            } else {
                DeviceResponse {
                    success: false,
                    bytes_transferred: 0,
                    error_code: -5,
                }
            }
        }
        DeviceOperation::Write => {
            let mut sector = [0u8; 512];
            // Copy from caller's buffer to our sector buffer
            let copy_len = sector.len().min(request.buffer_size);
            unsafe {
                core::ptr::copy_nonoverlapping(
                    request.buffer_addr as *const u8,
                    sector.as_mut_ptr(),
                    copy_len,
                );
            }
            if unsafe { PRIMARY_CHANNEL.write_sector(drive != 0, lba, &sector) } {
                DeviceResponse {
                    success: true,
                    bytes_transferred: copy_len,
                    error_code: 0,
                }
            } else {
                DeviceResponse {
                    success: false,
                    bytes_transferred: 0,
                    error_code: -5,
                }
            }
        }
        _ => DeviceResponse {
            success: false,
            bytes_transferred: 0,
            error_code: -1,
        },
    }
}
