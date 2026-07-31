//! FAT32 Filesystem Implementation for ANKH Kernel
//! Supports basic read/write of files and directories on FAT32 volumes

use crate::kernel::blockdev::{BlockDevice, BLOCK_SIZE};

/// FAT32 BIOS Parameter Block (BPB) - first 512 bytes of volume
#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct Fat32Bpb {
    pub jump: [u8; 3],           // 0x00: Jump instruction
    pub oem_id: [u8; 8],         // 0x03: OEM identifier
    pub bytes_per_sector: u16,   // 0x0B
    pub sectors_per_cluster: u8, // 0x0D
    pub reserved_sectors: u16,   // 0x0E
    pub num_fats: u8,            // 0x10
    pub root_dir_entries: u16,   // 0x11 (FAT12/16)
    pub total_sectors_16: u16,   // 0x13
    pub media_type: u8,          // 0x15
    pub fat_size_16: u16,        // 0x16 (FAT12/16)
    pub sectors_per_track: u16,  // 0x18
    pub num_heads: u16,          // 0x1A
    pub hidden_sectors: u32,     // 0x1C
    pub total_sectors_32: u32,   // 0x20
    pub fat_size_32: u32,        // 0x24 (FAT32)
    pub ext_flags: u16,          // 0x28
    pub fs_version: u16,         // 0x2A
    pub root_cluster: u32,       // 0x2C
    pub fs_info: u16,            // 0x30
    pub backup_boot: u16,        // 0x32
    pub _reserved: [u8; 12],     // 0x34
    pub drive_num: u8,           // 0x40
    pub _reserved2: u8,          // 0x41
    pub boot_sig: u8,            // 0x42
    pub volume_id: u32,          // 0x43
    pub volume_label: [u8; 11],  // 0x47
    pub fs_type: [u8; 8],        // 0x52
}

/// FAT32 directory entry (32 bytes)
#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct DirEntry {
    pub name: [u8; 8],           // 0x00: 8.3 name
    pub ext: [u8; 3],            // 0x08: extension
    pub attr: u8,                // 0x0B: attributes
    pub _reserved: u8,           // 0x0C
    pub create_tenth: u8,        // 0x0D
    pub create_time: u16,        // 0x0E
    pub create_date: u16,        // 0x10
    pub access_date: u16,        // 0x12
    pub cluster_hi: u16,         // 0x14
    pub modify_time: u16,        // 0x16
    pub modify_date: u16,        // 0x18
    pub cluster_lo: u16,         // 0x1A
    pub file_size: u32,          // 0x1C
}

impl DirEntry {
    /// Get the first cluster number
    pub fn first_cluster(&self) -> u32 {
        ((self.cluster_hi as u32) << 16) | (self.cluster_lo as u32)
    }

    /// Is this a directory?
    pub fn is_dir(&self) -> bool {
        self.attr & 0x10 != 0
    }

    /// Is this a regular file?
    pub fn is_file(&self) -> bool {
        self.attr & 0x10 == 0 && self.attr & 0x08 == 0
    }

    /// Get the 8.3 filename as a string
    pub fn name_str(&self) -> [u8; 12] {
        let mut buf = [0u8; 12];
        let mut pos = 0;
        for &c in &self.name {
            if c == b' ' { break; }
            buf[pos] = c;
            pos += 1;
        }
        if self.ext[0] != b' ' && self.ext[0] != 0 {
            buf[pos] = b'.';
            pos += 1;
            for &c in &self.ext {
                if c == b' ' || c == 0 { break; }
                buf[pos] = c;
                pos += 1;
            }
        }
        buf
    }

    /// Get long filename from LFN entries (simplified)
    pub fn is_lfn(&self) -> bool {
        self.attr == 0x0F
    }
}

/// FAT32 filesystem mounted on a block device
pub struct Fat32Fs {
    pub bpb: Fat32Bpb,
    pub fat_start_lba: u64,
    pub data_start_lba: u64,
    pub cluster_size: u32,
    pub cluster_size_bytes: u32,
    pub total_clusters: u32,
    pub fat_cache: [u32; 1024],  // First 4KB of FAT
}

impl Fat32Fs {
    /// Create a new FAT32 filesystem from a block device
    pub fn mount(device: &dyn BlockDevice) -> Option<Self> {
        let mut bpb_buf = [0u8; BLOCK_SIZE];
        if device.read_sectors(0, 1, &mut bpb_buf).is_err() {
            return None;
        }

        // Safety: bpb_buf is properly aligned for the packed struct
        let bpb = unsafe { core::ptr::read(bpb_buf.as_ptr() as *const Fat32Bpb) };

        // Validate FAT32 signature (0x29 at offset 0x42 for FAT32)
        if bpb.boot_sig != 0x29 {
            return None;
        }
        if bpb.fat_size_32 == 0 {
            return None; // Not FAT32
        }

        let fat_start_lba = bpb.reserved_sectors as u64;
        let cluster_size = bpb.sectors_per_cluster as u32;
        let cluster_size_bytes = cluster_size * BLOCK_SIZE as u32;
        let data_start_lba = fat_start_lba + (bpb.fat_size_32 as u64) * (bpb.num_fats as u64);
        let total_sectors = if bpb.total_sectors_32 > 0 {
            bpb.total_sectors_32 as u64
        } else {
            device.total_sectors()
        };
        let total_clusters = ((total_sectors - data_start_lba) / cluster_size as u64) as u32;

        // Cache first 4KB of FAT
        let mut fat_cache = [0u32; 1024];
        let mut fat_buf = [0u8; BLOCK_SIZE];
        if device.read_sectors(fat_start_lba, 1, &mut fat_buf).is_ok() {
            for i in 0..128 {
                let offset = i * 4;
                fat_cache[i] = u32::from_le_bytes([
                    fat_buf[offset], fat_buf[offset + 1],
                    fat_buf[offset + 2], fat_buf[offset + 3],
                ]);
            }
        }

        Some(Fat32Fs {
            bpb,
            fat_start_lba,
            data_start_lba,
            cluster_size,
            cluster_size_bytes,
            total_clusters,
            fat_cache,
        })
    }

    /// Get the LBA of a cluster
    pub fn cluster_to_lba(&self, cluster: u32) -> u64 {
        self.data_start_lba + (cluster as u64 - 2) * self.cluster_size as u64
    }

    /// Read the FAT entry for a cluster
    pub fn read_fat_entry(&self, device: &dyn BlockDevice, cluster: u32) -> u32 {
        // Check cache first
        if (cluster as usize) < self.fat_cache.len() {
            return self.fat_cache[cluster as usize] & 0x0FFFFFFF;
        }

        // Read from disk
        let fat_offset = cluster as u64 * 4;
        let sector = self.fat_start_lba + fat_offset / BLOCK_SIZE as u64;
        let byte_in_sector = (fat_offset % BLOCK_SIZE as u64) as usize;

        let mut buf = [0u8; BLOCK_SIZE];
        if device.read_sectors(sector, 1, &mut buf).is_ok() {
            let val = u32::from_le_bytes([
                buf[byte_in_sector], buf[byte_in_sector + 1],
                buf[byte_in_sector + 2], buf[byte_in_sector + 3],
            ]);
            val & 0x0FFFFFFF
        } else {
            0x0FFFFFFF // Error = end of chain
        }
    }

    /// Read a cluster chain into a buffer
    pub fn read_chain(&self, device: &dyn BlockDevice, start_cluster: u32, buf: &mut [u8]) -> usize {
        let mut cluster = start_cluster;
        let mut offset = 0;
        let mut total_read = 0;

        loop {
            if cluster < 2 || cluster >= 0x0FFFFFF8 {
                break;
            }

            let lba = self.cluster_to_lba(cluster);
            let bytes_to_read = self.cluster_size_bytes as usize;
            let read_len = bytes_to_read.min(buf.len() - offset);

            let mut sector_buf = [0u8; BLOCK_SIZE];
            let sectors = self.cluster_size;
            for s in 0..sectors {
                if offset >= buf.len() { break; }
                if device.read_sectors(lba + s as u64, 1, &mut sector_buf).is_ok() {
                    let copy_len = BLOCK_SIZE.min(buf.len() - offset);
                    buf[offset..offset + copy_len].copy_from_slice(&sector_buf[..copy_len]);
                    offset += copy_len;
                    total_read += copy_len;
                }
            }

            cluster = self.read_fat_entry(device, cluster);
        }

        total_read
    }

    /// List files in a directory given its cluster
    pub fn list_dir(&self, device: &dyn BlockDevice, cluster: u32) -> [DirEntry; 64] {
        let mut entries = [DirEntry {
            name: [0u8; 8], ext: [0u8; 3], attr: 0, _reserved: 0,
            create_tenth: 0, create_time: 0, create_date: 0, access_date: 0,
            cluster_hi: 0, modify_time: 0, modify_date: 0, cluster_lo: 0, file_size: 0,
        }; 64];

        let mut buf = [0u8; 4096];
        let bytes_read = self.read_chain(device, cluster, &mut buf);

        let mut idx = 0;
        let mut offset = 0;
        while offset + 32 <= bytes_read && idx < 64 {
            let entry = unsafe { core::ptr::read(buf[offset..].as_ptr() as *const DirEntry) };

            // Skip deleted entries and LFN entries
            if entry.name[0] == 0xE5 || entry.name[0] == 0x00 {
                offset += 32;
                continue;
            }
            if entry.is_lfn() {
                offset += 32;
                continue;
            }
            // Skip volume label
            if entry.attr & 0x08 != 0 {
                offset += 32;
                continue;
            }

            entries[idx] = entry;
            idx += 1;
            offset += 32;
        }

        entries
    }

    /// Find a file by name in a directory
    pub fn find_file(&self, device: &dyn BlockDevice, dir_cluster: u32, name: &str) -> Option<DirEntry> {
        let entries = self.list_dir(device, dir_cluster);
        let name_upper = name.as_bytes();
        let mut name_buf = [0u8; 12];
        let mut pos = 0;

        for &ch in name_upper {
            if ch == b'.' {
                name_buf[pos] = b'.';
                pos += 1;
            } else if pos < 12 {
                name_buf[pos] = ch.to_ascii_uppercase();
                pos += 1;
            }
        }

        for entry in &entries {
            if entry.name[0] == 0 { break; }
            let entry_name = entry.name_str();
            if entry_name[..pos] == name_buf[..pos] {
                return Some(*entry);
            }
        }

        None
    }
}
