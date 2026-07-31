//! Block Cache for ANKH Kernel
//!
//! Generic block-level cache between VFS and block device drivers.
//! Cache block size = 1024 bytes (ext2 default).
//! LRU eviction using generation counter.
//! Write-back with dirty block tracking.

use crate::kernel::blockdev::BlockDevice;

/// Number of 1024-byte cache entries
const CACHE_ENTRIES: usize = 64;

/// Device sector size (512 bytes)
const SECTOR_SIZE: usize = 512;

/// Block cache block size (1024 bytes = 2 sectors)
pub const CACHE_BLOCK_SIZE: usize = 1024;

/// Invalid block number marker (used for empty cache slots)
const INVALID_BLOCK: u64 = u64::MAX;

/// A single cache entry
struct CacheEntry {
    /// Disk block number (INVALID_BLOCK if slot is free)
    block_num: u64,
    /// Whether this block has been modified since last sync
    dirty: bool,
    /// Generation counter for LRU eviction
    access_time: u64,
    /// Cached data
    data: [u8; CACHE_BLOCK_SIZE],
}

impl CacheEntry {
    const fn new() -> Self {
        CacheEntry {
            block_num: INVALID_BLOCK,
            dirty: false,
            access_time: 0,
            data: [0u8; CACHE_BLOCK_SIZE],
        }
    }
}

/// Block cache layer between filesystem and block device.
///
/// Translates 1024-byte filesystem blocks to/from 512-byte device sectors.
/// Provides LRU eviction and write-back dirty block tracking.
pub struct BlockCache {
    /// Block device to read/write through (stored as raw pointer for no_std)
    device: *const dyn BlockDevice,
    /// Cache entries
    entries: [CacheEntry; CACHE_ENTRIES],
    /// Monotonic access counter for LRU
    access_counter: u64,
}

impl BlockCache {
    /// Create a new block cache backed by the given block device.
    ///
    /// # Safety
    /// `device` must point to a valid, alive BlockDevice for the lifetime of this cache.
    pub fn new(device: *const dyn BlockDevice) -> Self {
        BlockCache {
            device,
            entries: [
                CacheEntry::new(), CacheEntry::new(), CacheEntry::new(), CacheEntry::new(),
                CacheEntry::new(), CacheEntry::new(), CacheEntry::new(), CacheEntry::new(),
                CacheEntry::new(), CacheEntry::new(), CacheEntry::new(), CacheEntry::new(),
                CacheEntry::new(), CacheEntry::new(), CacheEntry::new(), CacheEntry::new(),
                CacheEntry::new(), CacheEntry::new(), CacheEntry::new(), CacheEntry::new(),
                CacheEntry::new(), CacheEntry::new(), CacheEntry::new(), CacheEntry::new(),
                CacheEntry::new(), CacheEntry::new(), CacheEntry::new(), CacheEntry::new(),
                CacheEntry::new(), CacheEntry::new(), CacheEntry::new(), CacheEntry::new(),
                CacheEntry::new(), CacheEntry::new(), CacheEntry::new(), CacheEntry::new(),
                CacheEntry::new(), CacheEntry::new(), CacheEntry::new(), CacheEntry::new(),
                CacheEntry::new(), CacheEntry::new(), CacheEntry::new(), CacheEntry::new(),
                CacheEntry::new(), CacheEntry::new(), CacheEntry::new(), CacheEntry::new(),
                CacheEntry::new(), CacheEntry::new(), CacheEntry::new(), CacheEntry::new(),
                CacheEntry::new(), CacheEntry::new(), CacheEntry::new(), CacheEntry::new(),
                CacheEntry::new(), CacheEntry::new(), CacheEntry::new(), CacheEntry::new(),
                CacheEntry::new(), CacheEntry::new(), CacheEntry::new(), CacheEntry::new(),
            ],
            access_counter: 0,
        }
    }

    /// Find existing entry index by block number, or None.
    fn find_cached_idx(&self, block_num: u64) -> Option<usize> {
        for i in 0..CACHE_ENTRIES {
            if self.entries[i].block_num == block_num {
                return Some(i);
            }
        }
        None
    }

    /// Read a 1024-byte block into the given buffer.
    /// Returns true on success, false on I/O error.
    pub fn read_block(&mut self, block_num: u64, buf: &mut [u8]) -> bool {
        if buf.len() < CACHE_BLOCK_SIZE {
            return false;
        }

        // Check cache for a hit — use index to avoid borrow conflict
        if let Some(idx) = self.find_cached_idx(block_num) {
            self.access_counter += 1;
            self.entries[idx].access_time = self.access_counter;
            buf[..CACHE_BLOCK_SIZE].copy_from_slice(&self.entries[idx].data);
            return true;
        }

        // Cache miss — find an eviction candidate
        let evict_idx = self.find_evict();

        // Flush if dirty (need to flush BEFORE we get entry ref)
        if self.entries[evict_idx].dirty {
            self.flush_entry(evict_idx);
        }

        // Read from device (2 sectors = 1024 bytes)
        let sector_lba = block_num * 2;
        let mut sector_buf = [0u8; CACHE_BLOCK_SIZE];
        if !self.read_device_sectors(sector_lba, &mut sector_buf) {
            return false;
        }

        // Fill cache entry
        self.entries[evict_idx].block_num = block_num;
        self.entries[evict_idx].dirty = false;
        self.entries[evict_idx].data.copy_from_slice(&sector_buf);
        self.access_counter += 1;
        self.entries[evict_idx].access_time = self.access_counter;

        buf[..CACHE_BLOCK_SIZE].copy_from_slice(&self.entries[evict_idx].data);
        true
    }

    /// Write data to a block. Marks the block dirty (write-back).
    /// Returns true on success.
    pub fn write_block(&mut self, block_num: u64, data: &[u8]) -> bool {
        if data.len() < CACHE_BLOCK_SIZE {
            return false;
        }

        // Try to find the block in cache — index-based
        if let Some(idx) = self.find_cached_idx(block_num) {
            self.entries[idx].data.copy_from_slice(&data[..CACHE_BLOCK_SIZE]);
            self.entries[idx].dirty = true;
            self.access_counter += 1;
            self.entries[idx].access_time = self.access_counter;
            return true;
        }

        // Cache miss — find an eviction candidate
        let evict_idx = self.find_evict();

        // Flush if dirty
        if self.entries[evict_idx].dirty {
            self.flush_entry(evict_idx);
        }

        // Fill cache entry
        self.entries[evict_idx].block_num = block_num;
        self.entries[evict_idx].dirty = true;
        self.entries[evict_idx].data.copy_from_slice(&data[..CACHE_BLOCK_SIZE]);
        self.access_counter += 1;
        self.entries[evict_idx].access_time = self.access_counter;
        true
    }

    /// Flush all dirty blocks to the device.
    pub fn sync(&mut self) {
        for i in 0..CACHE_ENTRIES {
            if self.entries[i].dirty {
                self.flush_entry(i);
            }
        }
    }

    /// Return the block device total sectors
    pub fn device_total_sectors(&self) -> u64 {
        unsafe {
            if let Some(dev) = self.device.as_ref() {
                dev.total_sectors()
            } else {
                0
            }
        }
    }

    // ---- Internal helpers ----

    /// Find the best eviction candidate (oldest access_time)
    fn find_evict(&self) -> usize {
        let mut oldest_idx = 0;
        let mut oldest_time = self.entries[0].access_time;
        for i in 1..CACHE_ENTRIES {
            if self.entries[i].access_time < oldest_time {
                oldest_time = self.entries[i].access_time;
                oldest_idx = i;
            }
        }
        oldest_idx
    }

    /// Flush a single dirty cache entry to the device
    fn flush_entry(&mut self, idx: usize) {
        let dirty = self.entries[idx].dirty;
        let bnum = self.entries[idx].block_num;
        if !dirty || bnum == INVALID_BLOCK {
            return;
        }
        let sector_lba = bnum * 2;

        // Copy data out of entry before releasing the borrow
        let data_copy = self.entries[idx].data;

        let mut sector0 = [0u8; SECTOR_SIZE];
        let mut sector1 = [0u8; SECTOR_SIZE];
        sector0.copy_from_slice(&data_copy[..SECTOR_SIZE]);
        sector1.copy_from_slice(&data_copy[SECTOR_SIZE..]);

        unsafe {
            if let Some(dev) = self.device.as_ref() {
                let _ = dev.write_sectors(sector_lba, 1, &sector0);
                let _ = dev.write_sectors(sector_lba + 1, 1, &sector1);
            }
        }

        self.entries[idx].dirty = false;
    }

    /// Read 1024 bytes from device (2 sectors) into buffer
    fn read_device_sectors(&self, sector_lba: u64, buf: &mut [u8]) -> bool {
        unsafe {
            if let Some(dev) = self.device.as_ref() {
                let mut sector0 = [0u8; SECTOR_SIZE];
                let mut sector1 = [0u8; SECTOR_SIZE];
                if dev.read_sectors(sector_lba, 1, &mut sector0).is_err() {
                    return false;
                }
                if dev.read_sectors(sector_lba + 1, 1, &mut sector1).is_err() {
                    return false;
                }
                buf[..SECTOR_SIZE].copy_from_slice(&sector0);
                buf[SECTOR_SIZE..CACHE_BLOCK_SIZE].copy_from_slice(&sector1);
                true
            } else {
                false
            }
        }
    }
}

impl Drop for BlockCache {
    fn drop(&mut self) {
        self.sync();
    }
}
