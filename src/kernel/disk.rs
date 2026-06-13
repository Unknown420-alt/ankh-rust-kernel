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
        unsafe { core::ptr::read_volatile((self.base + reg as u16) as *const u8) }
    }

    fn write_reg(&self, reg: u8, val: u8) {
        unsafe {
            core::ptr::write_volatile((self.base + reg as u16) as *mut u8, val);
        }
    }

    fn read_ctrl(&self, reg: u8) -> u8 {
        unsafe { core::ptr::read_volatile((self.ctrl + reg as u16) as *const u8) }
    }

    fn write_ctrl(&self, reg: u8, val: u8) {
        unsafe {
            core::ptr::write_volatile((self.ctrl + reg as u16) as *mut u8, val);
        }
    }

    fn wait_ready(&self) -> bool {
        for _ in 0..1000000 {
            let status = self.read_reg(7);
            if status & 0x80 == 0 {
                return true;
            }
        }
        false
    }

    fn wait_drq(&self) -> bool {
        for _ in 0..1000000 {
            let status = self.read_reg(7);
            if status & 0x08 != 0 {
                return true;
            }
            if status & 0x01 != 0 {
                return false;
            }
        }
        false
    }

    pub fn init(&mut self) {
        self.write_ctrl(2, 0x00);

        self.write_reg(6, 0xA0);
        if !self.wait_ready() {
            return;
        }

        self.write_reg(7, 0xEC);
        if !self.wait_ready() {
            return;
        }

        let status = self.read_reg(7);
        if status == 0 || status & 0x01 != 0 {
            return;
        }

        self.master.present = true;

        for i in 0..20 {
            let _ = self.read_reg(i);
        }

        for i in 0..40 {
            self.master.model[i] = self.read_reg((0x54 / 2 + i) as u8) as u8;
        }

        self.write_reg(6, 0xE0);
        self.write_reg(7, 0xEC);
        if !self.wait_ready() {
            return;
        }

        let status = self.read_reg(7);
        if status != 0 && status & 0x01 == 0 {
            self.slave.present = true;
        }

        self.master.sectors = 16_777_216;
        self.master.is_lba48 = true;
    }

    pub fn read_sector(&self, slave: bool, lba: u64, buffer: &mut [u8; 512]) -> bool {
        if !self.wait_ready() {
            return false;
        }

        let drive = if slave { 0xB0 } else { 0xE0 };

        if self.master.is_lba48 && lba > 0x0FFF_FFFF {
            self.write_reg(6, drive | ((lba >> 24) & 0x0F) as u8);
            self.write_reg(1, 0x00);
            self.write_reg(2, 0x00);
            self.write_reg(3, (lba & 0xFF) as u8);
            self.write_reg(4, ((lba >> 8) & 0xFF) as u8);
            self.write_reg(5, ((lba >> 16) & 0xFF) as u8);
            self.write_reg(7, 0x24);
        } else {
            self.write_reg(6, drive | ((lba >> 24) & 0x0F) as u8);
            self.write_reg(1, 0x00);
            self.write_reg(2, 1);
            self.write_reg(3, (lba & 0xFF) as u8);
            self.write_reg(4, ((lba >> 8) & 0xFF) as u8);
            self.write_reg(5, ((lba >> 16) & 0xFF) as u8);
            self.write_reg(7, 0x20);
        }

        if !self.wait_drq() {
            return false;
        }

        for i in 0..256 {
            let val = self.read_reg(0) as u16 | ((self.read_reg(1) as u16) << 8);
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

        let drive = if slave { 0xB0 } else { 0xE0 };

        if self.master.is_lba48 && lba > 0x0FFF_FFFF {
            self.write_reg(6, drive | ((lba >> 24) & 0x0F) as u8);
            self.write_reg(1, 0x00);
            self.write_reg(2, 0x00);
            self.write_reg(3, (lba & 0xFF) as u8);
            self.write_reg(4, ((lba >> 8) & 0xFF) as u8);
            self.write_reg(5, ((lba >> 16) & 0xFF) as u8);
            self.write_reg(7, 0x34);
        } else {
            self.write_reg(6, drive | ((lba >> 24) & 0x0F) as u8);
            self.write_reg(1, 0x00);
            self.write_reg(2, 1);
            self.write_reg(3, (lba & 0xFF) as u8);
            self.write_reg(4, ((lba >> 8) & 0xFF) as u8);
            self.write_reg(5, ((lba >> 16) & 0xFF) as u8);
            self.write_reg(7, 0x30);
        }

        if !self.wait_drq() {
            return false;
        }

        for i in 0..256 {
            let bytes = [buffer[i * 2], buffer.get(i * 2 + 1).copied().unwrap_or(0)];
            let val = u16::from_le_bytes(bytes);
            self.write_reg(0, val as u8);
            self.write_reg(1, (val >> 8) as u8);
        }

        self.write_reg(7, 0xE7);

        for _ in 0..100000 {
            let status = self.read_reg(7);
            if status & 0x80 == 0 {
                return true;
            }
        }
        false
    }
}

pub static mut PRIMARY_CHANNEL: AtaChannel = AtaChannel::new(0x1F0, 0x3F6, 14);

pub fn init() {
    use crate::kernel::io::early_print;

    unsafe {
        PRIMARY_CHANNEL.init();

        if PRIMARY_CHANNEL.master.present {
            let mut model_str = [0u8; 41];
            model_str[..40].copy_from_slice(&PRIMARY_CHANNEL.master.model);
            for b in model_str.iter_mut() {
                if *b == 0 {
                    *b = b' ';
                }
            }
            let model = core::str::from_utf8(&model_str).unwrap_or("Unknown");
            early_print("[ATA] Primary master: ");
            early_print(model.trim());
            early_print(" (");
            early_print(u64_to_str(PRIMARY_CHANNEL.master.sectors));
            early_print(" sectors)\n");
        }
    }

    early_print("[OK] ATA disk driver initialized\n");
}

pub fn read_sector(drive: u8, lba: u64, buffer: &mut [u8; 512]) -> bool {
    unsafe { PRIMARY_CHANNEL.read_sector(drive != 0, lba, buffer) }
}

pub fn write_sector(drive: u8, lba: u64, buffer: &[u8; 512]) -> bool {
    unsafe { PRIMARY_CHANNEL.write_sector(drive != 0, lba, buffer) }
}

/// Check if any disk is present
pub fn disk_present() -> bool {
    unsafe { PRIMARY_CHANNEL.master.present || PRIMARY_CHANNEL.slave.present }
}
