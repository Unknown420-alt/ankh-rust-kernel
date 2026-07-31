//! ext2 Filesystem for ANKH Kernel
//!
//! Implements the FileSystem trait for ext2 rev 0 and rev 1.
//! Read-only (writes return false/None).
//! Supports: superblock parsing, inode read, directory listing,
//! file data via direct + single indirect block pointers, fast symlinks.

use core::cell::{Cell, UnsafeCell};

use crate::kernel::block_cache::BlockCache;
use crate::kernel::vfs::{FileSystem, FileType, INode, Permissions};

// ---- Constants ----

/// ext2 magic signature
const EXT2_MAGIC: u16 = 0xEF53;

/// Root inode number
const EXT2_ROOT_INO: u32 = 2;

/// Number of direct block pointers in an inode (i_block[0..11])
const EXT2_NDIR_BLOCKS: usize = 12;

/// Total block pointers per inode (12 dir + 1 sing ind + 1 dbl ind + 1 trip ind)
const EXT2_N_BLOCKS: usize = 15;

/// Pointers that fit in one 1024-byte indirect block
const PTRS_PER_BLOCK: usize = 256;

/// Fast symlink threshold: target string stored in i_block[] if file_size < this
const FAST_SYMLINK_MAX: u32 = 60;

/// Scratch buffer size (64 KB)
const SCRATCH_SIZE: usize = 65536;

// ---- On-disk structures (must match ext2 spec exactly) ----

#[repr(C)]
#[derive(Clone, Copy)]
struct Ext2Superblock {
    s_inodes_count: u32,
    s_blocks_count: u32,
    s_r_blocks_count: u32,
    s_free_blocks_count: u32,
    s_free_inodes_count: u32,
    s_first_data_block: u32,
    s_log_block_size: u32,
    s_log_frag_size: u32,
    s_blocks_per_group: u32,
    s_frags_per_group: u32,
    s_inodes_per_group: u32,
    s_mtime: u32,
    s_wtime: u32,
    s_mnt_count: u16,
    s_max_mnt_count: u16,
    s_magic: u16,
    s_state: u16,
    s_errors: u16,
    s_minor_rev_level: u16,
    s_lastcheck: u32,
    s_checkinterval: u32,
    s_creator_os: u32,
    s_rev_level: u32,
    s_def_resuid: u16,
    s_def_resgid: u16,
    s_first_ino: u32,
    s_inode_size: u16,
    s_block_group_nr: u16,
    s_feature_compat: u32,
    s_feature_incompat: u32,
    s_feature_ro_compat: u32,
    s_uuid: [u8; 16],
    s_volume_name: [u8; 16],
    s_last_mounted: [u8; 64],
    s_algo_bitmap: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Ext2BGD {
    bg_block_bitmap: u32,
    bg_inode_bitmap: u32,
    bg_inode_table: u32,
    bg_free_blocks_count: u16,
    bg_free_inodes_count: u16,
    bg_used_dirs_count: u16,
    bg_pad: u16,
    bg_reserved: [u8; 12],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Ext2Inode {
    i_mode: u16,
    i_uid: u16,
    i_size: u32,
    i_atime: u32,
    i_ctime: u32,
    i_mtime: u32,
    i_dtime: u32,
    i_gid: u16,
    i_links_count: u16,
    i_blocks: u32,
    i_flags: u32,
    i_osd1: u32,
    i_block: [u32; EXT2_N_BLOCKS],
    i_generation: u32,
    i_file_acl: u32,
    i_size_high: u32,
    i_faddr: u32,
    i_osd2: [u8; 12],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Ext2DirEntry {
    inode: u32,
    rec_len: u16,
    name_len: u8,
    file_type: u8,
}

// ---- Inode format flags (i_mode) ----

const EXT2_S_IFMT: u16 = 0xF000;
const EXT2_S_IFSOCK: u16 = 0xC000;
const EXT2_S_IFLNK: u16 = 0xA000;
const EXT2_S_IFREG: u16 = 0x8000;
const EXT2_S_IFBLK: u16 = 0x6000;
const EXT2_S_IFDIR: u16 = 0x4000;
const EXT2_S_IFCHR: u16 = 0x2000;
const EXT2_S_IFIFO: u16 = 0x1000;

// ---- DirEntry ----

/// A directory entry returned by readdir
pub struct DirEntry {
    pub inode: u32,
    pub name: [u8; 256],
    pub name_len: u8,
    pub file_type: u8,
}

// ---- Ext2FileSystem ----

pub struct Ext2FileSystem {
    cache: *mut BlockCache,
    block_size: u32,
    log_block_size: u32,
    num_groups: u32,
    blocks_per_group: u32,
    inodes_per_group: u32,
    inode_size: u16,
    first_ino: u32,
    rev_level: u32,
    total_blocks: u32,
    total_inodes: u32,
    // Per-instance scratch buffer (replaces global static)
    // Uses interior mutability so FileSystem::read(&self) can fill it
    scratch_buf: UnsafeCell<[u8; SCRATCH_SIZE]>,
    scratch_valid: Cell<bool>,
    scratch_file_size: Cell<usize>,
}

impl Ext2FileSystem {
    /// Create a new ext2 filesystem. Reads and validates the superblock.
    /// Returns None if the device does not contain a valid ext2 signature.
    pub fn new(cache: *mut BlockCache) -> Option<Self> {
        let mut sb_buf = [0u8; 1024];
        unsafe {
            let c = cache.as_mut()?;
            if !c.read_block(1, &mut sb_buf) {
                return None;
            }
        }

        let sb: &Ext2Superblock = unsafe { &*(sb_buf.as_ptr() as *const Ext2Superblock) };

        if sb.s_magic != EXT2_MAGIC {
            return None;
        }

        let block_size = 1024u32 << sb.s_log_block_size;
        let num_groups = if sb.s_blocks_per_group > 0 {
            (sb.s_blocks_count + sb.s_blocks_per_group - 1) / sb.s_blocks_per_group
        } else {
            1
        };

        let inode_size = if sb.s_rev_level >= 1 && sb.s_inode_size != 0 {
            sb.s_inode_size
        } else {
            128
        };

        let first_ino = if sb.s_rev_level >= 1 { sb.s_first_ino } else { 11 };

        Some(Ext2FileSystem {
            cache,
            block_size,
            log_block_size: sb.s_log_block_size,
            num_groups,
            blocks_per_group: sb.s_blocks_per_group,
            inodes_per_group: sb.s_inodes_per_group,
            inode_size,
            first_ino,
            rev_level: sb.s_rev_level,
            total_blocks: sb.s_blocks_count,
            total_inodes: sb.s_inodes_count,
            scratch_buf: UnsafeCell::new([0u8; SCRATCH_SIZE]),
            scratch_valid: Cell::new(false),
            scratch_file_size: Cell::new(0),
        })
    }

    // ---- Block helpers ----

    fn read_block(&self, addr: u32, buf: &mut [u8]) -> bool {
        unsafe {
            self.cache.as_mut().map_or(false, |c| c.read_block(addr as u64, buf))
        }
    }

    fn write_block(&self, addr: u32, data: &[u8]) -> bool {
        unsafe {
            self.cache.as_mut().map_or(false, |c| c.write_block(addr as u64, data))
        }
    }

    fn sync_cache(&self) {
        unsafe {
            if let Some(c) = self.cache.as_mut() {
                c.sync();
            }
        }
    }

    fn inode_group(&self, ino: u32) -> u32 {
        (ino - 1) / self.inodes_per_group
    }

    fn inode_group_idx(&self, ino: u32) -> u32 {
        (ino - 1) % self.inodes_per_group
    }

    fn sb_bgd_block(&self) -> u32 {
        if self.log_block_size > 0 { 1 } else { 2 }
    }

    fn read_bgd(&self, group: u32) -> Option<Ext2BGD> {
        let desc_size = 32u32;
        let per_block = self.block_size / desc_size;
        let block_offset = group / per_block;
        let idx = (group % per_block) as usize;

        let block_num = self.sb_bgd_block() + block_offset;
        let mut buf = [0u8; 4096];
        if !self.read_block(block_num, &mut buf) {
            return None;
        }

        let off = idx * 32;
        if off + 32 > buf.len() {
            return None;
        }

        let raw = unsafe { &*(buf[off..].as_ptr() as *const Ext2BGD) };
        Some(Ext2BGD {
            bg_block_bitmap: raw.bg_block_bitmap,
            bg_inode_bitmap: raw.bg_inode_bitmap,
            bg_inode_table: raw.bg_inode_table,
            bg_free_blocks_count: raw.bg_free_blocks_count,
            bg_free_inodes_count: raw.bg_free_inodes_count,
            bg_used_dirs_count: raw.bg_used_dirs_count,
            bg_pad: raw.bg_pad,
            bg_reserved: raw.bg_reserved,
        })
    }

    fn read_inode_raw(&self, ino: u32) -> Option<Ext2Inode> {
        let group = self.inode_group(ino);
        let idx = self.inode_group_idx(ino);
        let bgd = self.read_bgd(group)?;

        let table_block = bgd.bg_inode_table;
        let inodes_per_block = self.block_size / self.inode_size as u32;
        let block_offset = idx / inodes_per_block;
        let inode_slot = (idx % inodes_per_block) as usize;

        let block_num = table_block + block_offset;
        let mut buf = [0u8; 1024];
        if !self.read_block(block_num, &mut buf) {
            return None;
        }

        let off = inode_slot * self.inode_size as usize;
        if off + core::mem::size_of::<Ext2Inode>() > buf.len() {
            return None;
        }

        let raw = unsafe { &*(buf[off..].as_ptr() as *const Ext2Inode) };
        Some(Ext2Inode {
            i_mode: raw.i_mode,
            i_uid: raw.i_uid,
            i_size: raw.i_size,
            i_atime: raw.i_atime,
            i_ctime: raw.i_ctime,
            i_mtime: raw.i_mtime,
            i_dtime: raw.i_dtime,
            i_gid: raw.i_gid,
            i_links_count: raw.i_links_count,
            i_blocks: raw.i_blocks,
            i_flags: raw.i_flags,
            i_osd1: raw.i_osd1,
            i_block: raw.i_block,
            i_generation: raw.i_generation,
            i_file_acl: raw.i_file_acl,
            i_size_high: raw.i_size_high,
            i_faddr: raw.i_faddr,
            i_osd2: raw.i_osd2,
        })
    }

    fn inode_size(raw: &Ext2Inode) -> u64 {
        (raw.i_size as u64) | ((raw.i_size_high as u64) << 32)
    }

    fn mode_to_filetype(mode: u16) -> FileType {
        match mode & EXT2_S_IFMT {
            EXT2_S_IFREG => FileType::File,
            EXT2_S_IFDIR => FileType::Directory,
            EXT2_S_IFLNK => FileType::Symlink,
            EXT2_S_IFCHR => FileType::CharDev,
            EXT2_S_IFBLK => FileType::BlockDev,
            EXT2_S_IFIFO => FileType::Pipe,
            EXT2_S_IFSOCK => FileType::Socket,
            _ => FileType::File,
        }
    }

    fn raw_to_inode(&self, raw: &Ext2Inode, ino: u32) -> INode {
        let size = Self::inode_size(raw);
        let ft = Self::mode_to_filetype(raw.i_mode);
        INode {
            inode_num: ino,
            file_type: ft,
            size,
            permissions: Permissions { read: true, write: false, execute: false },
            data: 0,
            name: [0u8; 64],
            mount_id: 0,
        }
    }

    /// Accumulate physical block numbers for an inode (direct + single indirect).
    /// Stores results in the provided fixed-size buffer and returns the count.
    fn get_block_list(&self, raw: &Ext2Inode, blocks: &mut [u32; 268]) -> usize {
        let mut count = 0;

        for i in 0..EXT2_NDIR_BLOCKS {
            if raw.i_block[i] != 0 && count < blocks.len() {
                blocks[count] = raw.i_block[i];
                count += 1;
            }
        }

        if raw.i_block[EXT2_NDIR_BLOCKS] != 0 && count < blocks.len() {
            let mut indirect_buf = [0u8; 1024];
            if self.read_block(raw.i_block[EXT2_NDIR_BLOCKS], &mut indirect_buf) {
                let ptrs = unsafe {
                    core::slice::from_raw_parts(indirect_buf.as_ptr() as *const u32, PTRS_PER_BLOCK)
                };
                for &p in ptrs {
                    if p != 0 {
                        if count >= blocks.len() { break; }
                        blocks[count] = p;
                        count += 1;
                    }
                }
            }
        }

        count
    }

    /// Read file data into a buffer. Returns number of bytes read.
    fn read_file_data(&self, raw: &Ext2Inode, buf: &mut [u8]) -> Option<usize> {
        let file_size = Self::inode_size(raw) as usize;
        let to_read = file_size.min(buf.len());
        let block_sz = self.block_size as usize;

        // Fast symlink
        if (raw.i_mode & EXT2_S_IFMT) == EXT2_S_IFLNK && file_size < FAST_SYMLINK_MAX as usize {
            let src = unsafe {
                core::slice::from_raw_parts(raw.i_block.as_ptr() as *const u8, file_size)
            };
            let copy_len = to_read.min(src.len());
            buf[..copy_len].copy_from_slice(&src[..copy_len]);
            return Some(copy_len);
        }

        let mut blocks = [0u32; 268];
        let nblocks = self.get_block_list(raw, &mut blocks);

        let mut offset = 0usize;
        for i in 0..nblocks {
            if offset >= to_read { break; }
            if blocks[i] == 0 {
                let skip = (to_read - offset).min(block_sz);
                for j in 0..skip { buf[offset + j] = 0; }
                offset += skip;
                continue;
            }
            let mut block_buf = [0u8; 1024];
            if !self.read_block(blocks[i], &mut block_buf) {
                return None;
            }
            let copy = (to_read - offset).min(block_sz);
            buf[offset..offset + copy].copy_from_slice(&block_buf[..copy]);
            offset += copy;
        }

        Some(offset)
    }

    /// Find a directory entry by name within a directory inode.
    fn find_in_dir(&self, dir_ino: u32, name: &str) -> Option<u32> {
        let raw = self.read_inode_raw(dir_ino)?;
        if (raw.i_mode & EXT2_S_IFMT) != EXT2_S_IFDIR {
            return None;
        }

        let mut dir_buf = [0u8; SCRATCH_SIZE];
        let read = self.read_file_data(&raw, &mut dir_buf)?;
        let name_bytes = name.as_bytes();

        let mut pos = 0;
        while pos + 8 <= read {
            let entry = unsafe { &*(dir_buf[pos..].as_ptr() as *const Ext2DirEntry) };
            let rec_len = entry.rec_len as usize;
            if rec_len < 8 { break; }
            if entry.inode != 0 {
                let nl = entry.name_len as usize;
                if nl == name_bytes.len() && pos + 8 + nl <= read {
                    if &dir_buf[pos + 8..pos + 8 + nl] == name_bytes {
                        return Some(entry.inode);
                    }
                }
            }
            pos += rec_len;
        }
        None
    }

    /// Resolve an absolute path to an inode number.
    fn path_to_inode(&self, path: &str) -> Option<u32> {
        let trimmed = path.trim_start_matches('/').trim_end_matches('/');
        if trimmed.is_empty() {
            return Some(EXT2_ROOT_INO);
        }

        let mut current = EXT2_ROOT_INO;

        for component in trimmed.split('/') {
            if component.is_empty() || component == "." {
                continue;
            }
            if component == ".." {
                if current == EXT2_ROOT_INO { continue; }
                current = self.find_in_dir(current, "..")?;
                continue;
            }
            current = self.find_in_dir(current, component)?;
        }

        Some(current)
    }

    /// Fill the scratch buffer with file data for a given inode.
    fn fill_scratch(&self, ino: u32) -> bool {
        self.scratch_valid.set(false);
        let raw = match self.read_inode_raw(ino) {
            Some(r) => r,
            None => return false,
        };
        let size = Self::inode_size(&raw) as usize;
        if size > SCRATCH_SIZE {
            return false;
        }
        // SAFETY: We are the sole writer to scratch_buf (single-threaded kernel)
        let sb_buf = unsafe { &mut *self.scratch_buf.get() };
        let bytes = match self.read_file_data(&raw, sb_buf) {
            Some(b) => b,
            None => return false,
        };
        self.scratch_file_size.set(bytes);
        self.scratch_valid.set(true);
        true
    }

    // ---- Public API ----

    /// Read directory entries into a caller-provided buffer.
    pub fn readdir(&self, dir_ino: u32, entries: &mut [DirEntry]) -> Option<usize> {
        let raw = self.read_inode_raw(dir_ino)?;
        if (raw.i_mode & EXT2_S_IFMT) != EXT2_S_IFDIR {
            return None;
        }

        let mut dir_buf = [0u8; SCRATCH_SIZE];
        let read = self.read_file_data(&raw, &mut dir_buf)?;

        let mut count = 0usize;
        let mut pos = 0usize;
        while pos + 8 <= read && count < entries.len() {
            let entry = unsafe { &*(dir_buf[pos..].as_ptr() as *const Ext2DirEntry) };
            let rec_len = entry.rec_len as usize;
            if rec_len < 8 { break; }
            if entry.inode != 0 {
                let nl = entry.name_len as usize;
                if nl > 255 { break; }
                entries[count].inode = entry.inode;
                entries[count].name_len = entry.name_len;
                entries[count].file_type = entry.file_type;
                if nl > 0 && pos + 8 + nl <= read {
                    entries[count].name[..nl].copy_from_slice(&dir_buf[pos + 8..pos + 8 + nl]);
                }
                count += 1;
            }
            pos += rec_len;
        }
        Some(count)
    }

    // ---- Write helpers ----

    /// Superblock block number
    fn sb_block(&self) -> u32 {
        if self.log_block_size > 0 { 0 } else { 1 }
    }

    /// Write an inode back to disk
    fn write_inode_raw(&self, ino: u32, raw: &Ext2Inode) -> bool {
        let group = self.inode_group(ino);
        let idx = self.inode_group_idx(ino);
        let bgd = match self.read_bgd(group) {
            Some(b) => b,
            None => return false,
        };
        let table_block = bgd.bg_inode_table;
        let inodes_per_block = self.block_size / self.inode_size as u32;
        let block_offset = idx / inodes_per_block;
        let inode_slot = (idx % inodes_per_block) as usize;
        let block_num = table_block + block_offset;
        let mut buf = [0u8; 1024];
        if !self.read_block(block_num, &mut buf) {
            return false;
        }
        let off = inode_slot * self.inode_size as usize;
        if off + core::mem::size_of::<Ext2Inode>() > buf.len() {
            return false;
        }
        unsafe {
            let ptr = buf[off..].as_mut_ptr() as *mut Ext2Inode;
            *ptr = *raw;
        }
        self.write_block(block_num, &buf)
    }

    /// Write a block group descriptor back to disk
    fn write_bgd(&self, group: u32, bgd: &Ext2BGD) -> bool {
        let desc_size = 32u32;
        let per_block = self.block_size / desc_size;
        let block_offset = group / per_block;
        let idx = (group % per_block) as usize;
        let block_num = self.sb_bgd_block() + block_offset;
        let mut buf = [0u8; 1024];
        if !self.read_block(block_num, &mut buf) {
            return false;
        }
        let off = idx * 32;
        if off + 32 > buf.len() {
            return false;
        }
        unsafe {
            let ptr = buf[off..].as_mut_ptr() as *mut Ext2BGD;
            *ptr = *bgd;
        }
        self.write_block(block_num, &buf)
    }

    /// Decrement superblock free_blocks_count by 1
    fn dec_sb_free_blocks(&self) -> bool {
        let sb_block = self.sb_block();
        let mut buf = [0u8; 1024];
        if !self.read_block(sb_block, &mut buf) {
            return false;
        }
        unsafe {
            let sb = &mut *(buf.as_mut_ptr() as *mut Ext2Superblock);
            if sb.s_free_blocks_count > 0 {
                sb.s_free_blocks_count -= 1;
            }
            sb.s_wtime = 0;
        }
        self.write_block(sb_block, &buf)
    }

    /// Increment superblock free_blocks_count by 1
    fn inc_sb_free_blocks(&self) -> bool {
        let sb_block = self.sb_block();
        let mut buf = [0u8; 1024];
        if !self.read_block(sb_block, &mut buf) {
            return false;
        }
        unsafe {
            let sb = &mut *(buf.as_mut_ptr() as *mut Ext2Superblock);
            sb.s_free_blocks_count += 1;
            sb.s_wtime = 0;
        }
        self.write_block(sb_block, &buf)
    }

    /// Decrement superblock free_inodes_count by 1
    fn dec_sb_free_inodes(&self) -> bool {
        let sb_block = self.sb_block();
        let mut buf = [0u8; 1024];
        if !self.read_block(sb_block, &mut buf) {
            return false;
        }
        unsafe {
            let sb = &mut *(buf.as_mut_ptr() as *mut Ext2Superblock);
            if sb.s_free_inodes_count > 0 {
                sb.s_free_inodes_count -= 1;
            }
            sb.s_wtime = 0;
        }
        self.write_block(sb_block, &buf)
    }

    /// Increment superblock free_inodes_count by 1
    fn inc_sb_free_inodes(&self) -> bool {
        let sb_block = self.sb_block();
        let mut buf = [0u8; 1024];
        if !self.read_block(sb_block, &mut buf) {
            return false;
        }
        unsafe {
            let sb = &mut *(buf.as_mut_ptr() as *mut Ext2Superblock);
            sb.s_free_inodes_count += 1;
            sb.s_wtime = 0;
        }
        self.write_block(sb_block, &buf)
    }

    fn alloc_block(&mut self) -> Option<u32> {
        let block_sz = self.block_size as usize;
        for group in 0..self.num_groups {
            let bgd = self.read_bgd(group)?;
            if bgd.bg_free_blocks_count == 0 { continue; }
            let mut buf = [0u8; 1024];
            if !self.read_block(bgd.bg_block_bitmap, &mut buf) { continue; }
            let blocks_in_group = if group < self.num_groups - 1 {
                self.blocks_per_group as usize
            } else {
                (self.total_blocks - group * self.blocks_per_group) as usize
            };
            let bitmap_bytes = (blocks_in_group + 7) / 8;
            let max_scan = bitmap_bytes.min(block_sz);
            for byte_idx in 0..max_scan {
                let byte = buf[byte_idx];
                if byte != 0xFF {
                    for bit in 0..8 {
                        if (byte & (1 << bit)) == 0 {
                            let block_num = group * self.blocks_per_group + (byte_idx * 8 + bit) as u32;
                            buf[byte_idx] |= 1 << bit;
                            if !self.write_block(bgd.bg_block_bitmap, &buf) { return None; }
                            let mut new_bgd = bgd;
                            if new_bgd.bg_free_blocks_count > 0 { new_bgd.bg_free_blocks_count -= 1; }
                            if !self.write_bgd(group, &new_bgd) { return None; }
                            if !self.dec_sb_free_blocks() { return None; }
                            return Some(block_num);
                        }
                    }
                }
            }
        }
        None
    }

    /// Free a block (clear its bit in the block bitmap)
    fn free_block(&self, block_num: u32) -> bool {
        let group = block_num / self.blocks_per_group;
        let idx = block_num % self.blocks_per_group;
        let byte_idx = (idx / 8) as usize;
        let bit = (idx % 8) as u8;

        let bgd = match self.read_bgd(group) {
            Some(b) => b,
            None => return false,
        };

        let mut buf = [0u8; 1024];
        if !self.read_block(bgd.bg_block_bitmap, &mut buf) {
            return false;
        }

        if byte_idx < 1024 {
            buf[byte_idx] &= !(1 << bit);
            if !self.write_block(bgd.bg_block_bitmap, &buf) {
                return false;
            }
        }

        // Update BGD
        let mut new_bgd = bgd;
        new_bgd.bg_free_blocks_count += 1;
        if !self.write_bgd(group, &new_bgd) {
            return false;
        }

        // Update superblock
        self.inc_sb_free_blocks()
    }

    /// Allocate a new inode with the given mode. Returns the inode number.
    fn alloc_inode(&mut self, mode: u16) -> Option<u32> {
        let current_time = 0u32; // No RTC available in bare-metal kernel

        for group in 0..self.num_groups {
            let bgd = self.read_bgd(group)?;
            if bgd.bg_free_inodes_count == 0 {
                continue;
            }

            // Read inode bitmap
            let mut buf = [0u8; 1024];
            if !self.read_block(bgd.bg_inode_bitmap, &mut buf) {
                continue;
            }

            // Calculate inodes in this group (last group may be smaller)
            let inodes_in_group = if group < self.num_groups - 1 {
                self.inodes_per_group as usize
            } else {
                let remaining = self.total_inodes - group * self.inodes_per_group;
                remaining as usize
            };

            let bitmap_bytes = (inodes_in_group + 7) / 8;
            let max_scan = bitmap_bytes.min(1024);

            for byte_idx in 0..max_scan {
                let byte = buf[byte_idx];
                if byte != 0xFF {
                    for bit in 0..8 {
                        if (byte & (1 << bit)) == 0 {
                            let bit_num = (byte_idx * 8 + bit) as u32;
                            // Inode numbers are 1-based
                            let ino = group * self.inodes_per_group + bit_num + 1;

                            // Mark inode as used in bitmap
                            buf[byte_idx] |= 1 << bit;
                            if !self.write_block(bgd.bg_inode_bitmap, &buf) {
                                return None;
                            }

                            // Update BGD
                            let mut new_bgd = bgd;
                            if new_bgd.bg_free_inodes_count > 0 {
                                new_bgd.bg_free_inodes_count -= 1;
                            }
                            if (mode & EXT2_S_IFMT) == EXT2_S_IFDIR {
                                new_bgd.bg_used_dirs_count += 1;
                            }
                            if !self.write_bgd(group, &new_bgd) {
                                return None;
                            }

                            // Update superblock
                            if !self.dec_sb_free_inodes() {
                                return None;
                            }

                            // Initialize the new inode
                            let raw = Ext2Inode {
                                i_mode: mode,
                                i_uid: 0,
                                i_size: 0,
                                i_atime: current_time,
                                i_ctime: current_time,
                                i_mtime: current_time,
                                i_dtime: 0,
                                i_gid: 0,
                                i_links_count: 1,
                                i_blocks: 0,
                                i_flags: 0,
                                i_osd1: 0,
                                i_block: [0u32; EXT2_N_BLOCKS],
                                i_generation: 0,
                                i_file_acl: 0,
                                i_size_high: 0,
                                i_faddr: 0,
                                i_osd2: [0u8; 12],
                            };

                            if !self.write_inode_raw(ino, &raw) {
                                return None;
                            }

                            return Some(ino);
                        }
                    }
                }
            }
        }
        None
    }

    /// Add a block pointer to an inode (direct or single indirect)
    fn add_block_ptr(&self, raw: &mut Ext2Inode, block: u32) -> bool {
        // Try direct blocks first
        for i in 0..EXT2_NDIR_BLOCKS {
            if raw.i_block[i] == 0 {
                raw.i_block[i] = block;
                return true;
            }
        }

        // Direct blocks full — use single indirect
        if raw.i_block[EXT2_NDIR_BLOCKS] == 0 {
            // Need to allocate an indirect block
            return false; // Caller must allocate indirect block separately
        }

        let indirect_block = raw.i_block[EXT2_NDIR_BLOCKS];
        let mut indirect_buf = [0u8; 1024];
        if !self.read_block(indirect_block, &mut indirect_buf) {
            return false;
        }

        // Find a free slot in the indirect block
        let ptrs = unsafe {
            core::slice::from_raw_parts_mut(indirect_buf.as_mut_ptr() as *mut u32, PTRS_PER_BLOCK)
        };

        for i in 0..PTRS_PER_BLOCK {
            if ptrs[i] == 0 {
                ptrs[i] = block;
                return self.write_block(indirect_block, &indirect_buf);
            }
        }

        false // No free slot in indirect block either
    }

    /// Free all data blocks referenced by an inode and zero its pointers.
    fn free_inode_blocks(&self, raw: &mut Ext2Inode) -> bool {
        // Free direct blocks
        for i in 0..EXT2_NDIR_BLOCKS {
            if raw.i_block[i] != 0 {
                if !self.free_block(raw.i_block[i]) {
                    return false;
                }
                raw.i_block[i] = 0;
            }
        }

        // Free indirect block and its referenced blocks
        if raw.i_block[EXT2_NDIR_BLOCKS] != 0 {
            let indirect = raw.i_block[EXT2_NDIR_BLOCKS];
            let mut indirect_buf = [0u8; 1024];
            if self.read_block(indirect, &mut indirect_buf) {
                let ptrs = unsafe {
                    core::slice::from_raw_parts(indirect_buf.as_ptr() as *const u32, PTRS_PER_BLOCK)
                };
                for &p in ptrs {
                    if p != 0 {
                        self.free_block(p);
                    }
                }
            }
            self.free_block(indirect);
            raw.i_block[EXT2_NDIR_BLOCKS] = 0;
        }

        raw.i_blocks = 0;
        true
    }

    /// Write full file data to an inode, allocating blocks as needed.
    /// Replaces any existing data.
    fn write_file_full(&self, raw: &mut Ext2Inode, data: &[u8]) -> bool {
        let file_size = data.len();
        let block_sz = self.block_size as usize;
        let nblocks_needed = if file_size == 0 {
            0
        } else {
            (file_size + block_sz - 1) / block_sz
        };

        // Get current block list
        let mut blocks = [0u32; 268];
        let mut nblocks = self.get_block_list(raw, &mut blocks);

        // Allocate more blocks if needed
        if nblocks_needed > nblocks {
            // Need indirect block?
            let need_indirect = nblocks_needed > EXT2_NDIR_BLOCKS;

            if need_indirect && raw.i_block[EXT2_NDIR_BLOCKS] == 0 {
                // Allocate the indirect block
                let indirect_block = match self.dummy_alloc_block() {
                    Some(b) => b,
                    None => return false,
                };
                raw.i_block[EXT2_NDIR_BLOCKS] = indirect_block;
            }

            // Allocate data blocks
            for _ in nblocks..nblocks_needed {
                let new_block = match self.dummy_alloc_block() {
                    Some(b) => b,
                    None => return false,
                };
                if !self.add_block_ptr(raw, new_block) {
                    return false;
                }
            }

            // Re-read block list after allocations
            nblocks = self.get_block_list(raw, &mut blocks);
        }

        // Write data to blocks
        let mut remaining = file_size;
        for i in 0..nblocks {
            if i >= nblocks_needed {
                // Zero out extra blocks (don't free them to keep it simple)
                let zero_buf = [0u8; 1024];
                if !self.write_block(blocks[i], &zero_buf) {
                    return false;
                }
                continue;
            }

            let offset = i * block_sz;
            let copy_size = remaining.min(block_sz);

            let mut block_buf = [0u8; 1024];
            block_buf[..copy_size].copy_from_slice(&data[offset..offset + copy_size]);
            // Zero the rest of the block
            for j in copy_size..block_sz {
                block_buf[j] = 0;
            }

            if !self.write_block(blocks[i], &block_buf) {
                return false;
            }

            remaining -= copy_size;
        }

        // Update inode fields
        raw.i_size = file_size as u32;
        raw.i_size_high = 0;
        raw.i_blocks = (nblocks_needed * (block_sz / 512)) as u32;
        raw.i_mtime = 0;
        raw.i_ctime = 0;

        true
    }

    /// Temporary helper until alloc_block works with &mut self properly
    fn dummy_alloc_block(&self) -> Option<u32> {
        let block_sz = self.block_size as usize;

        for group in 0..self.num_groups {
            let bgd = self.read_bgd(group)?;
            if bgd.bg_free_blocks_count == 0 {
                continue;
            }

            let mut buf = [0u8; 1024];
            if !self.read_block(bgd.bg_block_bitmap, &mut buf) {
                continue;
            }

            let blocks_in_group = if group < self.num_groups - 1 {
                self.blocks_per_group as usize
            } else {
                let remaining = self.total_blocks - group * self.blocks_per_group;
                remaining as usize
            };

            let bitmap_bytes = (blocks_in_group + 7) / 8;
            let max_scan = bitmap_bytes.min(block_sz);

            for byte_idx in 0..max_scan {
                let byte = buf[byte_idx];
                if byte != 0xFF {
                    for bit in 0..8 {
                        if (byte & (1 << bit)) == 0 {
                            let block_num = group * self.blocks_per_group + (byte_idx * 8 + bit) as u32;

                            buf[byte_idx] |= 1 << bit;
                            if !self.write_block(bgd.bg_block_bitmap, &buf) {
                                return None;
                            }

                            let mut new_bgd = bgd;
                            if new_bgd.bg_free_blocks_count > 0 {
                                new_bgd.bg_free_blocks_count -= 1;
                            }
                            if !self.write_bgd(group, &new_bgd) {
                                return None;
                            }

                            let sb_block = self.sb_block();
                            let mut sb_buf = [0u8; 1024];
                            if self.read_block(sb_block, &mut sb_buf) {
                                unsafe {
                                    let sb = &mut *(sb_buf.as_mut_ptr() as *mut Ext2Superblock);
                                    if sb.s_free_blocks_count > 0 {
                                        sb.s_free_blocks_count -= 1;
                                    }
                                    sb.s_wtime = 0;
                                }
                                self.write_block(sb_block, &sb_buf);
                            }

                            return Some(block_num);
                        }
                    }
                }
            }
        }
        None
    }

    /// Dummy inode allocator (works with &self, for use in &self methods)
    fn dummy_alloc_inode(&self, mode: u16) -> Option<u32> {
        let current_time = 0u32;

        for group in 0..self.num_groups {
            let bgd = self.read_bgd(group)?;
            if bgd.bg_free_inodes_count == 0 {
                continue;
            }

            let mut buf = [0u8; 1024];
            if !self.read_block(bgd.bg_inode_bitmap, &mut buf) {
                continue;
            }

            let inodes_in_group = if group < self.num_groups - 1 {
                self.inodes_per_group as usize
            } else {
                let remaining = self.total_inodes - group * self.inodes_per_group;
                remaining as usize
            };

            let bitmap_bytes = (inodes_in_group + 7) / 8;
            let max_scan = bitmap_bytes.min(1024);

            for byte_idx in 0..max_scan {
                let byte = buf[byte_idx];
                if byte != 0xFF {
                    for bit in 0..8 {
                        if (byte & (1 << bit)) == 0 {
                            let ino = group * self.inodes_per_group + (byte_idx * 8 + bit) as u32 + 1;

                            buf[byte_idx] |= 1 << bit;
                            if !self.write_block(bgd.bg_inode_bitmap, &buf) {
                                return None;
                            }

                            let mut new_bgd = bgd;
                            if new_bgd.bg_free_inodes_count > 0 {
                                new_bgd.bg_free_inodes_count -= 1;
                            }
                            if (mode & EXT2_S_IFMT) == EXT2_S_IFDIR {
                                new_bgd.bg_used_dirs_count += 1;
                            }
                            if !self.write_bgd(group, &new_bgd) {
                                return None;
                            }

                            let sb_block = self.sb_block();
                            let mut sb_buf = [0u8; 1024];
                            if self.read_block(sb_block, &mut sb_buf) {
                                unsafe {
                                    let sb = &mut *(sb_buf.as_mut_ptr() as *mut Ext2Superblock);
                                    if sb.s_free_inodes_count > 0 {
                                        sb.s_free_inodes_count -= 1;
                                    }
                                    sb.s_wtime = 0;
                                }
                                self.write_block(sb_block, &sb_buf);
                            }

                            // Initialize inode
                            let raw = Ext2Inode {
                                i_mode: mode,
                                i_uid: 0,
                                i_size: 0,
                                i_atime: current_time,
                                i_ctime: current_time,
                                i_mtime: current_time,
                                i_dtime: 0,
                                i_gid: 0,
                                i_links_count: 1,
                                i_blocks: 0,
                                i_flags: 0,
                                i_osd1: 0,
                                i_block: [0u32; EXT2_N_BLOCKS],
                                i_generation: 0,
                                i_file_acl: 0,
                                i_size_high: 0,
                                i_faddr: 0,
                                i_osd2: [0u8; 12],
                            };

                            if !self.write_inode_raw(ino, &raw) {
                                return None;
                            }

                            return Some(ino);
                        }
                    }
                }
            }
        }
        None
    }

    /// Add a directory entry to a directory inode.
    fn add_dir_entry(&self, dir_ino: u32, new_ino: u32, name: &str, file_type: u8) -> bool {
        let raw = match self.read_inode_raw(dir_ino) {
            Some(r) => r,
            None => return false,
        };
        if (raw.i_mode & EXT2_S_IFMT) != EXT2_S_IFDIR {
            return false;
        }

        let name_len = name.len();
        let entry_actual_size = (8 + name_len + 3) & !3; // Aligned to 4 bytes
        if entry_actual_size > 1024 || name_len > 255 {
            return false;
        }

        // Read the entire directory into a local buffer
        let dir_size = Self::inode_size(&raw) as usize;
        let mut dir_data = [0u8; SCRATCH_SIZE];
        let read_bytes = match self.read_file_data(&raw, &mut dir_data) {
            Some(b) => b,
            None => return false,
        };

        // Ensure we have enough buffer
        if read_bytes + entry_actual_size > SCRATCH_SIZE {
            return false;
        }

        let current_size = read_bytes;
        let mut new_size = current_size;

        // Scan for a place to insert the new entry
        let mut pos = 0;
        let mut found = false;

        while pos + 8 <= current_size {
            let entry = unsafe { &*(dir_data[pos..].as_ptr() as *const Ext2DirEntry) };
            let rec_len = entry.rec_len as usize;
            if rec_len < 8 { break; }

            let actual = (8 + entry.name_len as usize + 3) & !3;

            // Check if this entry is deleted (inode == 0) and has enough space
            if !found && entry.inode == 0 && rec_len >= entry_actual_size {
                let remaining = rec_len - entry_actual_size;
                // Write the new entry
                let new_entry = Ext2DirEntry {
                    inode: new_ino,
                    rec_len: (if remaining >= 8 { entry_actual_size } else { rec_len }) as u16,
                    name_len: name_len as u8,
                    file_type,
                };
                unsafe {
                    let p = dir_data[pos..].as_mut_ptr() as *mut Ext2DirEntry;
                    *p = new_entry;
                }
                dir_data[pos + 8..pos + 8 + name_len].copy_from_slice(name.as_bytes());

                // If there's remaining space, write a dummy entry
                if remaining >= 8 {
                    let next_pos = pos + entry_actual_size;
                    let dummy = Ext2DirEntry {
                        inode: 0,
                        rec_len: remaining as u16,
                        name_len: 0,
                        file_type: 0,
                    };
                    unsafe {
                        let p = dir_data[next_pos..].as_mut_ptr() as *mut Ext2DirEntry;
                        *p = dummy;
                    }
                }

                found = true;
                break;
            }

            // Check if this is the last entry (rec_len extends beyond actual size)
            // The last entry in a block/extent has rec_len covering the remaining space
            if !found && pos + rec_len >= current_size && rec_len > actual {
                let space = rec_len - actual;
                if space >= entry_actual_size {
                    // Shrink the current entry to its actual size
                    let mut current_entry = *entry;
                    current_entry.rec_len = actual as u16;
                    unsafe {
                        let p = dir_data[pos..].as_mut_ptr() as *mut Ext2DirEntry;
                        *p = current_entry;
                    }

                    // Add new entry after it
                    let new_pos = pos + actual;
                    let new_rec_len = space;
                    let new_entry = Ext2DirEntry {
                        inode: new_ino,
                        rec_len: new_rec_len as u16,
                        name_len: name_len as u8,
                        file_type,
                    };
                    unsafe {
                        let p = dir_data[new_pos..].as_mut_ptr() as *mut Ext2DirEntry;
                        *p = new_entry;
                    }
                    dir_data[new_pos + 8..new_pos + 8 + name_len].copy_from_slice(name.as_bytes());

                    new_size = if new_pos + new_rec_len > new_size { new_pos + new_rec_len } else { new_size };
                    found = true;
                    break;
                }
            }

            pos += rec_len;
        }

        if !found {
            // No space found — need to add a new entry at the end or allocate a new block
            // The last entry should have rec_len that fills to the end, let's try to extend it or add after it
            // Actually, if we reached here, we need to allocate a new block

            // Update raw inode to have a new block
            let mut new_raw = raw;
            let block_sz = self.block_size as usize;
            let nblocks_needed = (new_size + block_sz) / block_sz; // + block_sz for safety

            // Get current blocks
            let mut blocks = [0u32; 268];
            let nblocks = self.get_block_list(&new_raw, &mut blocks);

            if nblocks_needed > nblocks {
                // Need indirect block?
                if nblocks_needed > EXT2_NDIR_BLOCKS && new_raw.i_block[EXT2_NDIR_BLOCKS] == 0 {
                    let indirect_block = match self.dummy_alloc_block() {
                        Some(b) => b,
                        None => return false,
                    };
                    new_raw.i_block[EXT2_NDIR_BLOCKS] = indirect_block;
                }

                for _ in nblocks..nblocks_needed {
                    let new_block = match self.dummy_alloc_block() {
                        Some(b) => b,
                        None => return false,
                    };
                    if !self.add_block_ptr(&mut new_raw, new_block) {
                        return false;
                    }
                }

                // Re-read blocks
                let _ = self.get_block_list(&new_raw, &mut blocks);
            }

            // We're appending at the end with the entry filling the rest of the block
            let block_sz = self.block_size as usize;
            let last_block_offset = (new_size / block_sz) * block_sz;
            let last_block_used = new_size - last_block_offset;

            // The new entry fills from last_block_used to end of block
            let new_entry_rec_len = block_sz - last_block_used;

            // But we also need the previous entry (which was the last in its block)
            // to be adjusted if needed. For simplicity, we're adding at the end
            // of the last block, or in a new block.

            // Actually for simplicity, let's find the start of the last block and
            // adjust the final entry there, then add our new entry

            // For now, let's just add at position new_size (end of data)
            // This works if we write into a new block
            // First, adjust the previous "last entry" to not fill the whole block remainder
            if new_size > 0 {
                // Scan to find the very last entry (which should extend to new_size)
                let mut last_pos = 0;
                let mut scan_pos = 0;
                while scan_pos + 8 <= new_size {
                    let e = unsafe { &*(dir_data[scan_pos..].as_ptr() as *const Ext2DirEntry) };
                    let rl = e.rec_len as usize;
                    if rl < 8 { break; }
                    if scan_pos + rl >= new_size {
                        last_pos = scan_pos;
                        break;
                    }
                    scan_pos += rl;
                }

                if last_pos > 0 || scan_pos + 8 <= new_size {
                    // Found the last entry - shrink it
                    let e = unsafe { &*(dir_data[last_pos..].as_ptr() as *const Ext2DirEntry) };
                    let e_actual = (8 + e.name_len as usize + 3) & !3;
                    let extra = new_size - last_pos - e_actual;
                    let mut modified = *e;
                    modified.rec_len = e_actual as u16;
                    unsafe {
                        let p = dir_data[last_pos..].as_mut_ptr() as *mut Ext2DirEntry;
                        *p = modified;
                    }

                    // Add our new entry
                    let new_pos = last_pos + e_actual;

                    // If we're wrapping to a new block, then the new entry fills the whole new block
                    // Otherwise it fills until the end
                    let fill_to_end = block_sz - (new_pos % block_sz);

                    let new_entry = Ext2DirEntry {
                        inode: new_ino,
                        rec_len: fill_to_end as u16,
                        name_len: name_len as u8,
                        file_type,
                    };
                    unsafe {
                        let p = dir_data[new_pos..].as_mut_ptr() as *mut Ext2DirEntry;
                        *p = new_entry;
                    }
                    dir_data[new_pos + 8..new_pos + 8 + name_len].copy_from_slice(name.as_bytes());

                    new_size = new_pos + fill_to_end;
                } else {
                    return false;
                }
            } else {
                return false;
            }

            // Write back the modified inode
            let _ = self.write_inode_raw(dir_ino, &new_raw);
        }

        // Write directory data back to disk block by block
        let block_sz = self.block_size as usize;
        let nblocks = (new_size + block_sz - 1) / block_sz;

        let mut updated_raw = match self.read_inode_raw(dir_ino) {
            Some(r) => r,
            None => return false,
        };

        let mut blocks = [0u32; 268];
        let nblocks_cur = self.get_block_list(&updated_raw, &mut blocks);

        for i in 0..nblocks_cur.min(nblocks) {
            let offset = i * block_sz;
            let block_data = &dir_data[offset..offset + block_sz];
            if !self.write_block(blocks[i], block_data) {
                return false;
            }
        }

        // Update the inode's size and mtime if it grew
        if new_size > Self::inode_size(&updated_raw) as usize {
            updated_raw.i_size = new_size as u32;
            updated_raw.i_size_high = 0;
            updated_raw.i_mtime = 0;
            updated_raw.i_ctime = 0;
            if !self.write_inode_raw(dir_ino, &updated_raw) {
                return false;
            }
        }

        true
    }

    /// Remove a directory entry by name. Does NOT update the entry inode's link count.
    fn remove_dir_entry(&self, dir_ino: u32, name: &str) -> bool {
        let raw = match self.read_inode_raw(dir_ino) {
            Some(r) => r,
            None => return false,
        };
        if (raw.i_mode & EXT2_S_IFMT) != EXT2_S_IFDIR {
            return false;
        }

        let name_bytes = name.as_bytes();
        let dir_size = Self::inode_size(&raw) as usize;

        // Read the entire directory into a local buffer
        let mut dir_data = [0u8; SCRATCH_SIZE];
        let read_bytes = match self.read_file_data(&raw, &mut dir_data) {
            Some(b) => b,
            None => return false,
        };

        let mut pos = 0;
        while pos + 8 <= read_bytes {
            let entry = unsafe { &*(dir_data[pos..].as_ptr() as *const Ext2DirEntry) };
            let rec_len = entry.rec_len as usize;
            if rec_len < 8 { break; }

            if entry.inode != 0 {
                let nl = entry.name_len as usize;
                if nl == name_bytes.len() && pos + 8 + nl <= read_bytes {
                    if &dir_data[pos + 8..pos + 8 + nl] == name_bytes {
                        // Found the entry — mark it as deleted
                        let mut deleted = *entry;
                        deleted.inode = 0;
                        unsafe {
                            let p = dir_data[pos..].as_mut_ptr() as *mut Ext2DirEntry;
                            *p = deleted;
                        }

                        // Write modified data back
                        let block_sz = self.block_size as usize;
                        let nblocks = (read_bytes + block_sz - 1) / block_sz;

                        let mut blocks = [0u32; 268];
                        let nblocks_cur = self.get_block_list(&raw, &mut blocks);

                        for i in 0..nblocks_cur.min(nblocks) {
                            let offset = i * block_sz;
                            if offset < read_bytes {
                                let copy_size = block_sz.min(read_bytes - offset);
                                let mut block_buf = [0u8; 1024];
                                block_buf[..copy_size].copy_from_slice(&dir_data[offset..offset + copy_size]);
                                if !self.write_block(blocks[i], &block_buf) {
                                    return false;
                                }
                            }
                        }

                        // Update parent mtime
                        let mut parent_raw = raw;
                        parent_raw.i_mtime = 0;
                        parent_raw.i_ctime = 0;
                        return self.write_inode_raw(dir_ino, &parent_raw);
                    }
                }
            }
            pos += rec_len;
        }

        false // Entry not found
    }

    /// Parse a path into (parent_dir_ino, filename). Returns None for root or invalid paths.
    fn split_path<'a>(&self, path: &'a str) -> Option<(u32, &'a str)> {
        let trimmed = path.trim_start_matches('/').trim_end_matches('/');
        if trimmed.is_empty() {
            return None;
        }

        let last_slash = trimmed.rfind('/');
        let (parent_path, filename) = if let Some(slash_pos) = last_slash {
            let parent = &trimmed[..slash_pos];
            let file = &trimmed[slash_pos + 1..];
            if parent.is_empty() {
                ("", file)
            } else {
                (parent, file)
            }
        } else {
            ("", trimmed)
        };

        if filename.is_empty() {
            return None;
        }

        let parent_ino = if parent_path.is_empty() {
            EXT2_ROOT_INO
        } else {
            self.path_to_inode(parent_path)?
        };

        Some((parent_ino, filename))
    }
}

// ---- FileSystem trait implementation ----

impl FileSystem for Ext2FileSystem {
    fn name(&self) -> &str {
        "ext2"
    }

    fn mount(&mut self, _device: usize) -> bool {
        true
    }

    fn sync(&self) -> bool {
        self.sync_cache();
        true
    }

    fn open(&self, path: &str) -> Option<u32> {
        self.path_to_inode(path)
    }

    fn read(&self, _inode: u32) -> Option<(usize, usize)> {
        if self.fill_scratch(_inode) {
            Some((0, self.scratch_file_size.get()))
        } else {
            None
        }
    }

    fn write(&mut self, inode: u32, data: &[u8]) -> bool {
        let mut raw = match self.read_inode_raw(inode) {
            Some(r) => r,
            None => return false,
        };
        if (raw.i_mode & EXT2_S_IFMT) == EXT2_S_IFDIR {
            return false;
        }
        self.scratch_valid.set(false);
        self.write_file_full(&mut raw, data)
            && self.write_inode_raw(inode, &raw)
    }

    fn create(&mut self, path: &str, data: &[u8]) -> Option<u32> {
        let (parent_ino, filename) = self.split_path(path)?;
        if filename.len() > 255 {
            return None;
        }
        // Check if file already exists
        if self.find_in_dir(parent_ino, filename).is_some() {
            return None;
        }
        let ino = self.dummy_alloc_inode(EXT2_S_IFREG)?;
        let mut raw = self.read_inode_raw(ino)?;
        if !data.is_empty() {
            if !self.write_file_full(&mut raw, data) {
                return None;
            }
        }
        if !self.write_inode_raw(ino, &raw) {
            return None;
        }
        let file_type = 1u8; // EXT2_FT_REG_FILE
        if !self.add_dir_entry(parent_ino, ino, filename, file_type) {
            return None;
        }
        Some(ino)
    }

    fn mkdir(&mut self, path: &str) -> Option<u32> {
        let (parent_ino, dirname) = self.split_path(path)?;
        if dirname.len() > 255 {
            return None;
        }
        if self.find_in_dir(parent_ino, dirname).is_some() {
            return None;
        }
        let ino = self.dummy_alloc_inode(EXT2_S_IFDIR)?;
        let block_sz = self.block_size as usize;

        // Allocate a data block for . and .. entries
        let block = self.dummy_alloc_block()?;

        let mut raw = self.read_inode_raw(ino)?;
        raw.i_block[0] = block;
        raw.i_links_count = 2; // . and parent entry
        raw.i_size = block_sz as u32;
        raw.i_blocks = (block_sz / 512) as u32;
        raw.i_mtime = 0;
        raw.i_ctime = 0;

        if !self.write_inode_raw(ino, &raw) {
            return None;
        }

        // Build directory block with . and .. entries
        let mut block_buf = [0u8; 1024];

        // Entry for "." (inode = self)
        // Size: 8 + 1 = 9, padded to 12
        // After ., remaining space = 1024 - 12 = 1012
        let dot_entry = Ext2DirEntry {
            inode: ino,
            rec_len: 12,
            name_len: 1,
            file_type: 2u8, // EXT2_FT_DIR
        };
        unsafe {
            let p = block_buf.as_mut_ptr() as *mut Ext2DirEntry;
            *p = dot_entry;
        }
        block_buf[8] = b'.';

        // Entry for ".." (inode = parent)
        // Size: 8 + 2 = 10, padded to 12
        // After .., remaining = 1012 - 12 = 1000 — this is the last entry
        let dotdot_entry = Ext2DirEntry {
            inode: parent_ino,
            rec_len: (block_sz - 12) as u16, // Fill to end of block
            name_len: 2,
            file_type: 2u8, // EXT2_FT_DIR
        };
        unsafe {
            let p = block_buf[12..].as_mut_ptr() as *mut Ext2DirEntry;
            *p = dotdot_entry;
        }
        block_buf[12 + 8] = b'.';
        block_buf[12 + 9] = b'.';

        if !self.write_block(block, &block_buf) {
            return None;
        }

        // Add directory entry in parent
        let file_type = 2u8; // EXT2_FT_DIR
        if !self.add_dir_entry(parent_ino, ino, dirname, file_type) {
            return None;
        }

        // Update parent link count (for "..")
        let mut parent_raw = self.read_inode_raw(parent_ino)?;
        parent_raw.i_links_count += 1;
        parent_raw.i_mtime = 0;
        parent_raw.i_ctime = 0;
        if !self.write_inode_raw(parent_ino, &parent_raw) {
            return None;
        }

        Some(ino)
    }

    fn stat(&self, path: &str) -> Option<INode> {
        let ino = self.path_to_inode(path)?;
        let raw = self.read_inode_raw(ino)?;
        let mut vfs_inode = self.raw_to_inode(&raw, ino);
        if let Some(name) = path.split('/').last() {
            if !name.is_empty() {
                vfs_inode.set_name(name);
            }
        }
        Some(vfs_inode)
    }

    fn unlink(&mut self, path: &str) -> bool {
        let (parent_ino, filename) = match self.split_path(path) {
            Some(p) => p,
            None => return false,
        };
        if filename == "." || filename == ".." {
            return false;
        }
        // Verify the file exists and get its inode
        let ino = match self.find_in_dir(parent_ino, filename) {
            Some(i) => i,
            None => return false,
        };
        let mut raw = match self.read_inode_raw(ino) {
            Some(r) => r,
            None => return false,
        };
        // Don't allow unlinking directories with unlink
        if (raw.i_mode & EXT2_S_IFMT) == EXT2_S_IFDIR {
            return false;
        }
        // Remove the directory entry from parent
        if !self.remove_dir_entry(parent_ino, filename) {
            return false;
        }
        // Decrement link count
        if raw.i_links_count > 0 {
            raw.i_links_count -= 1;
        }
        // If link count hits 0, free the inode's blocks and mark inode as free
        if raw.i_links_count == 0 {
            self.free_inode_blocks(&mut raw);
            raw.i_dtime = 0;
            // Mark inode as free in bitmap
            // For simplicity, just zero the mode to indicate freed
            raw.i_mode = 0;
        }
        // Write inode back
        self.write_inode_raw(ino, &raw)
    }

    fn rmdir(&mut self, path: &str) -> bool {
        let (parent_ino, dirname) = match self.split_path(path) {
            Some(p) => p,
            None => return false,
        };
        if dirname == "." || dirname == ".." {
            return false;
        }
        // Get the directory inode
        let dir_ino = match self.find_in_dir(parent_ino, dirname) {
            Some(i) => i,
            None => return false,
        };
        let raw = match self.read_inode_raw(dir_ino) {
            Some(r) => r,
            None => return false,
        };
        // Verify it's a directory
        if (raw.i_mode & EXT2_S_IFMT) != EXT2_S_IFDIR {
            return false;
        }
        // Verify link count is reasonable (should be 2 for empty dir: . and parent entry)
        if raw.i_links_count > 2 {
            return false; // Has subdirectories (subdirs increment parent's link count)
        }
        // Check directory is empty (only . and ..)
        let mut dir_buf = [0u8; SCRATCH_SIZE];
        let read = match self.read_file_data(&raw, &mut dir_buf) {
            Some(b) => b,
            None => return false,
        };
        let mut pos = 0usize;
        while pos + 8 <= read {
            let entry = unsafe { &*(dir_buf[pos..].as_ptr() as *const Ext2DirEntry) };
            let rec_len = entry.rec_len as usize;
            if rec_len < 8 { break; }
            if entry.inode != 0 {
                let nl = entry.name_len as usize;
                // Skip "." and ".."
                if nl == 1 && pos + 8 < read && dir_buf[pos + 8] == b'.' {
                    pos += rec_len;
                    continue;
                }
                if nl == 2 && pos + 9 < read && dir_buf[pos + 8] == b'.' && dir_buf[pos + 9] == b'.' {
                    pos += rec_len;
                    continue;
                }
                // Found an entry that isn't . or .. — directory not empty
                return false;
            }
            pos += rec_len;
        }
        // Remove the directory entry from parent
        if !self.remove_dir_entry(parent_ino, dirname) {
            return false;
        }
        // Free directory's data blocks
        let mut dir_raw = raw;
        self.free_inode_blocks(&mut dir_raw);
        dir_raw.i_mode = 0;
        dir_raw.i_links_count = 0;
        dir_raw.i_dtime = 0;
        if !self.write_inode_raw(dir_ino, &dir_raw) {
            return false;
        }
        // Decrement parent's link count
        let mut parent_raw = match self.read_inode_raw(parent_ino) {
            Some(r) => r,
            None => return false,
        };
        if parent_raw.i_links_count > 0 {
            parent_raw.i_links_count -= 1;
        }
        parent_raw.i_mtime = 0;
        parent_raw.i_ctime = 0;
        self.write_inode_raw(parent_ino, &parent_raw)
    }

    fn create_dev(&mut self, _name: &str, _file_type: FileType, _device_id: u32) -> Option<u32> {
        None
    }

    fn data_ptr(&self) -> *const u8 {
        if self.scratch_valid.get() {
            self.scratch_buf.get().cast::<u8>()
        } else {
            core::ptr::null()
        }
    }
}

// ---- Global instances ----

pub static mut EXT2_FS: Option<Ext2FileSystem> = None;
pub static mut EXT2_CACHE: Option<BlockCache> = None;
pub static mut EXT2_ATA_DEV: Option<crate::kernel::blockdev::AtaBlockDevice> = None;

/// Initialize ext2 on the given ATA drive (0 = primary master).
/// Returns true if a valid ext2 filesystem was found.
pub fn init_ext2(drive: u8) -> bool {
    use crate::kernel::io::early_print;

    unsafe {
        EXT2_ATA_DEV = Some(crate::kernel::blockdev::AtaBlockDevice::new(drive));
        let dev_ptr: *const dyn crate::kernel::blockdev::BlockDevice =
            match EXT2_ATA_DEV.as_ref() {
                Some(d) => d as *const dyn crate::kernel::blockdev::BlockDevice,
                None => return false,
            };

        EXT2_CACHE = Some(BlockCache::new(dev_ptr));
        let cache_ptr: *mut BlockCache = match EXT2_CACHE.as_mut() {
            Some(c) => c as *mut BlockCache,
            None => return false,
        };

        match Ext2FileSystem::new(cache_ptr) {
            Some(fs) => {
                EXT2_FS = Some(fs);
                early_print("[EXT2] Mounted ext2 on ATA drive ");
                early_print(if drive == 0 { "0" } else { "1" });
                early_print("\n");
                true
            }
            None => {
                early_print("[EXT2] No ext2 on ATA drive ");
                early_print(if drive == 0 { "0" } else { "1" });
                early_print("\n");
                false
            }
        }
    }
}
