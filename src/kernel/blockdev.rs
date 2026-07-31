//! Block Device Abstraction Layer
//! Provides a common interface for all storage backends (ATA, VirtIO-blk, RAM disk)

/// Block size in bytes (standard 512)
pub const BLOCK_SIZE: usize = 512;

/// A block device that can read and write sectors
pub trait BlockDevice {
    /// Read sectors starting at LBA into buffer
    fn read_sectors(&self, lba: u64, count: u32, buf: &mut [u8]) -> Result<(), i32>;

    /// Write sectors from buffer starting at LBA
    fn write_sectors(&self, lba: u64, count: u32, buf: &[u8]) -> Result<(), i32>;

    /// Return total number of sectors
    fn total_sectors(&self) -> u64;

    /// Human-readable device name
    fn name(&self) -> &str;
}

/// ATA block device backed by the kernel's ATA PIO driver
pub struct AtaBlockDevice {
    pub drive: u8,      // 0 = primary master, 1 = primary slave
    pub total: u64,
}

impl AtaBlockDevice {
    pub fn new(drive: u8) -> Self {
        let total = unsafe { crate::kernel::disk::PRIMARY_CHANNEL.master.sectors };
        AtaBlockDevice { drive, total }
    }
}

impl BlockDevice for AtaBlockDevice {
    fn read_sectors(&self, lba: u64, count: u32, buf: &mut [u8]) -> Result<(), i32> {
        let mut sector = [0u8; BLOCK_SIZE];
        for i in 0..count {
            if !unsafe { crate::kernel::disk::read_sector(self.drive, lba + i as u64, &mut sector) } {
                return Err(-5); // EIO
            }
            let offset = (i as usize) * BLOCK_SIZE;
            let end = (offset + BLOCK_SIZE).min(buf.len());
            let copy_len = end - offset;
            buf[offset..end].copy_from_slice(&sector[..copy_len]);
        }
        Ok(())
    }

    fn write_sectors(&self, lba: u64, count: u32, buf: &[u8]) -> Result<(), i32> {
        let mut sector = [0u8; BLOCK_SIZE];
        for i in 0..count {
            let offset = (i as usize) * BLOCK_SIZE;
            let end = (offset + BLOCK_SIZE).min(buf.len());
            let copy_len = end - offset;
            sector[..copy_len].copy_from_slice(&buf[offset..end]);
            for j in copy_len..BLOCK_SIZE { sector[j] = 0; }
            if !unsafe { crate::kernel::disk::write_sector(self.drive, lba + i as u64, &sector) } {
                return Err(-5); // EIO
            }
        }
        Ok(())
    }

    fn total_sectors(&self) -> u64 { self.total }

    fn name(&self) -> &str {
        if self.drive == 0 { "ata0" } else { "ata1" }
    }
}

/// In-memory RAM block device for testing
pub struct RamBlockDevice {
    data: [u8; 1024 * BLOCK_SIZE], // 512KB
    size: u64,
}

impl RamBlockDevice {
    pub fn new(size_sectors: u64) -> Self {
        let mut dev = RamBlockDevice { data: [0u8; 1024 * BLOCK_SIZE], size: size_sectors };
        dev.size = size_sectors.min(1024);
        dev
    }
}

impl BlockDevice for RamBlockDevice {
    fn read_sectors(&self, lba: u64, count: u32, buf: &mut [u8]) -> Result<(), i32> {
        for i in 0..count {
            let sector = lba + i as u64;
            if sector >= self.size { return Err(-5); }
            let src_offset = (sector as usize) * BLOCK_SIZE;
            let dst_offset = (i as usize) * BLOCK_SIZE;
            let end = (dst_offset + BLOCK_SIZE).min(buf.len());
            buf[dst_offset..end].copy_from_slice(&self.data[src_offset..src_offset + (end - dst_offset)]);
        }
        Ok(())
    }

    fn write_sectors(&self, _lba: u64, _count: u32, _buf: &[u8]) -> Result<(), i32> {
        // RAM device is read-only for safety in this implementation
        Err(-1)
    }

    fn total_sectors(&self) -> u64 { self.size }

    fn name(&self) -> &str { "ram0" }
}
