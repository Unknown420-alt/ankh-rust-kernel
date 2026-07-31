//! RAM Filesystem for ANKH Kernel
//! A simple in-memory filesystem

use crate::kernel::vfs::{FileSystem, FileType, INode, Permissions};

const RAMFS_MAX_FILES: usize = 256;
pub const RAMFS_MAX_DATA: usize = 512 * 1024;
const MAX_FREE_REGIONS: usize = 64;

pub struct RamFS {
    pub inodes: [Option<INode>; RAMFS_MAX_FILES],
    pub data: [u8; RAMFS_MAX_DATA],
    data_used: usize,
    next_inode: u32,
    free_list: [(usize, usize); MAX_FREE_REGIONS],
    free_count: usize,
}

impl RamFS {
    pub const fn new() -> Self {
        RamFS {
            inodes: [None; RAMFS_MAX_FILES],
            data: [0u8; RAMFS_MAX_DATA],
            data_used: 0,
            next_inode: 1,
            free_list: [(0, 0); MAX_FREE_REGIONS],
            free_count: 0,
        }
    }

    fn alloc_inode(&mut self) -> Option<usize> {
        for i in 0..RAMFS_MAX_FILES {
            if self.inodes[i].is_none() {
                return Some(i);
            }
        }
        None
    }

    fn alloc_data(&mut self, size: usize) -> Option<usize> {
        if self.data_used + size > RAMFS_MAX_DATA {
            return None;
        }
        let ptr = self.data_used;
        self.data_used += size;
        Some(ptr)
    }

    pub fn create_file(&mut self, name: &str, content: &[u8]) -> Option<u32> {
        let idx = self.alloc_inode()?;
        let data_idx = self.alloc_data(content.len())?;

        self.data[data_idx..data_idx + content.len()].copy_from_slice(content);

        let inode = INode::new(self.next_inode, FileType::File);
        self.inodes[idx] = Some(inode);

        if let Some(ref mut inode) = self.inodes[idx] {
            inode.size = content.len() as u64;
            inode.data = data_idx;
            inode.set_name(name);
            inode.permissions = Permissions {
                read: true,
                write: true,
                execute: true,
            };
        }

        self.next_inode += 1;
        self.add_dir_entry(name);

        Some(self.next_inode - 1)
    }

    pub fn create_dir(&mut self, name: &str) -> Option<u32> {
        let idx = self.alloc_inode()?;

        let inode = INode::new(self.next_inode, FileType::Directory);
        self.inodes[idx] = Some(inode);

        if let Some(ref mut inode) = self.inodes[idx] {
            inode.set_name(name);
            inode.permissions = Permissions {
                read: true,
                write: true,
                execute: true,
            };
        }

        self.next_inode += 1;
        self.add_dir_entry(name);

        Some(self.next_inode - 1)
    }

    /// Create a device node (block or character device)
    pub fn create_dev(&mut self, name: &str, file_type: FileType, device_id: u32) -> Option<u32> {
        let idx = self.alloc_inode()?;

        let inode = INode::new(self.next_inode, file_type);
        self.inodes[idx] = Some(inode);

        if let Some(ref mut inode) = self.inodes[idx] {
            inode.set_name(name);
            inode.data = device_id as usize; // Store device ID
            inode.permissions = Permissions {
                read: true,
                write: true,
                execute: false,
            };
        }

        self.next_inode += 1;
        self.add_dir_entry(name);

        Some(self.next_inode - 1)
    }

    fn add_dir_entry(&mut self, _name: &str) {
        // Directory tracking is handled via inode iteration (list_files/for_each_file)
    }

    pub fn read_file(&self, inode_num: u32) -> Option<(usize, usize)> {
        for opt in &self.inodes {
            if let Some(ref inode) = opt {
                if inode.inode_num == inode_num && inode.file_type == FileType::File {
                    let start = inode.data;
                    let end = start + inode.size as usize;
                    return Some((start, end));
                }
            }
        }
        None
    }

    pub fn write_file(&mut self, inode_num: u32, content: &[u8]) -> bool {
        for opt in &mut self.inodes {
            if let Some(ref mut inode) = opt {
                if inode.inode_num == inode_num && inode.file_type == FileType::File {
                    let new_size = content.len() as u64;
                    let start = inode.data;
                    let end = start + content.len();
                    // If growing, update data_used
                    if new_size > inode.size {
                        let extra = (new_size - inode.size) as usize;
                        let new_used = self.data_used + extra;
                        if new_used > RAMFS_MAX_DATA {
                            return false;
                        }
                        self.data_used = new_used;
                    }
                    if end > RAMFS_MAX_DATA {
                        return false;
                    }
                    self.data[start..end].copy_from_slice(content);
                    inode.size = content.len() as u64;
                    return true;
                }
            }
        }
        false
    }

    /// Create a file with content directly
    pub fn create_file_with_data(&mut self, name: &str, content: &[u8]) -> bool {
        if let Some(inum) = self.create_file(name, b"") {
            // Now find and write the data
            for opt in &mut self.inodes {
                if let Some(ref mut inode) = opt {
                    if inode.inode_num == inum {
                        let start = inode.data;
                        let end = start + content.len();
                        if end <= RAMFS_MAX_DATA {
                            self.data[start..end].copy_from_slice(content);
                            inode.size = content.len() as u64;
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    /// Overwrite an existing file with new content
    pub fn overwrite_file(&mut self, name: &str, content: &[u8]) -> bool {
        for opt in &mut self.inodes {
            if let Some(ref mut inode) = opt {
                let inode_name = unsafe { core::str::from_utf8_unchecked(&inode.name) };
                if inode_name.trim_end_matches('\0') == name {
                    let start = inode.data;
                    let end = start + content.len();
                    if end <= RAMFS_MAX_DATA {
                        self.data[start..end].copy_from_slice(content);
                        inode.size = content.len() as u64;
                        // Track highest used byte in ramfs data area
                        if end > self.data_used { self.data_used = end; }
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn find_inode(&self, name: &str) -> Option<INode> {
        // Empty name or "/" means root directory
        if name.is_empty() || name == "/" {
            return Some(INode {
                inode_num: 0,
                file_type: FileType::Directory,
                size: 0,
                permissions: Permissions { read: true, write: true, execute: true },
                data: 0,
                mount_id: 0,
                name: {
                    let mut n = [0u8; 64];
                    n[0] = b'/';
                    n
                },
            });
        }
        for opt in &self.inodes {
            if let Some(ref inode) = opt {
                let inode_name = unsafe { core::str::from_utf8_unchecked(&inode.name) };
                let inode_name = inode_name.trim_end_matches('\0');
                if inode_name == name {
                    return Some(*inode);
                }
            }
        }
        None
    }

    pub fn find_inode_mut(&mut self, name: &str) -> Option<&mut INode> {
        for opt in &mut self.inodes {
            if let Some(ref mut inode) = opt {
                let inode_name = unsafe { core::str::from_utf8_unchecked(&inode.name) };
                let inode_name = inode_name.trim_end_matches('\0');
                if inode_name == name {
                    return Some(inode);
                }
            }
        }
        None
    }

    pub fn list_files(&self) -> usize {
        let mut count = 0;
        for opt in &self.inodes {
            if let Some(ref inode) = opt {
                if inode.file_type == FileType::Directory || inode.file_type == FileType::File {
                    count += 1;
                }
            }
        }
        count
    }

    /// Bytes of data currently used in the ramfs data region.
    pub fn data_used(&self) -> usize {
        self.data_used
    }

    pub fn init_default_files(&mut self) {
        let _ = self.create_dir("bin");
        let _ = self.create_dir("etc");
        let _ = self.create_dir("home");
        let _ = self.create_dir("root");
        let _ = self.create_dir("tmp");
        let _ = self.create_dir("var");
        let _ = self.create_dir("dev");
        let _ = self.create_dir("proc");

        let welcome_msg = b"Welcome to ANKH Kernel!\nVersion 0.1.0\n";
        let _ = self.create_file("welcome.txt", welcome_msg);

        let hostname = b"ankh";
        let _ = self.create_file("etc/hostname", hostname);

        let sh_msg = b"#!/bin/sh\necho 'ANKH Shell'\n";
        let _ = self.create_file("bin/sh", sh_msg);

        // Add user_test ELF for user mode execution
        // This is a minimal ELF64 binary that calls sys_write and sys_exit
        let user_test_elf = crate::userspace::user_test_elf::USER_TEST_ELF;
        let _ = self.create_file("bin/user_test", &user_test_elf);
    }
}

/// Implement the FileSystem trait for RamFS.
/// This allows VFS to dispatch file operations to RAMFS through mount points.
impl FileSystem for RamFS {
    fn name(&self) -> &str {
        "ramfs"
    }

    fn mount(&mut self, _device: usize) -> bool {
        // RAMFS is always ready — no backing device needed
        true
    }

    fn sync(&self) -> bool {
        // RAMFS is in-memory, nothing to sync
        true
    }

    fn open(&self, path: &str) -> Option<u32> {
        self.find_inode(path).map(|inode| inode.inode_num)
    }

    fn read(&self, inode: u32) -> Option<(usize, usize)> {
        self.read_file(inode)
    }

    fn write(&mut self, inode: u32, data: &[u8]) -> bool {
        self.write_file(inode, data)
    }

    fn create(&mut self, path: &str, data: &[u8]) -> Option<u32> {
        self.create_file(path, data)
    }

    fn mkdir(&mut self, path: &str) -> Option<u32> {
        self.create_dir(path)
    }

    fn stat(&self, path: &str) -> Option<INode> {
        self.find_inode(path)
    }

    fn stat_by_inode(&self, inode_num: u32) -> Option<INode> {
        for opt in &self.inodes {
            if let Some(ref inode) = opt {
                if inode.inode_num == inode_num {
                    return Some(*inode);
                }
            }
        }
        None
    }

    fn create_dev(&mut self, name: &str, file_type: FileType, device_id: u32) -> Option<u32> {
        self.create_dev(name, file_type, device_id)
    }

    fn unlink(&mut self, path: &str) -> bool {
        for opt in self.inodes.iter_mut() {
            if let Some(ref mut inode) = opt {
                let inode_name = unsafe { core::str::from_utf8_unchecked(&inode.name) };
                if inode_name.trim_end_matches('\0') == path {
                    *opt = None;
                    return true;
                }
            }
        }
        false
    }

    fn rmdir(&mut self, path: &str) -> bool {
        for opt in &self.inodes {
            if let Some(ref inode) = opt {
                let inode_name = unsafe { core::str::from_utf8_unchecked(&inode.name) };
                let inode_name = inode_name.trim_end_matches('\0');
                if !inode_name.is_empty() && inode_name.starts_with(path) && inode_name != path {
                    return false;
                }
            }
        }
        for opt in self.inodes.iter_mut() {
            if let Some(ref mut inode) = opt {
                let inode_name = unsafe { core::str::from_utf8_unchecked(&inode.name) };
                if inode_name.trim_end_matches('\0') == path && inode.file_type == FileType::Directory {
                    *opt = None;
                    return true;
                }
            }
        }
        false
    }

    fn data_ptr(&self) -> *const u8 {
        self.data.as_ptr()
    }
}

pub static mut RAMFS_INSTANCE: RamFS = RamFS::new();

pub fn init() {
    use crate::kernel::io::early_print;
    unsafe {
        // RAMFS_INSTANCE is already initialized by its static initializer (line 244).
        // Do NOT call RamFS::new() here — it returns a 512KB struct by value,
        // creating a temporary on the 32KB kernel stack. Stack overflow → EXC:DB.
        RAMFS_INSTANCE.init_default_files();

        // Create /dev/sda block device node if ATA disk is present.
        // This is done here (not in vfs::init()) because init_default_files()
        // must run first to create the "dev" directory. The init order is:
        //   1. vfs::init()  — mounts RAMFS as root, inits disk driver
        //   2. ramfs::init() — creates default files AND device nodes
        if crate::kernel::disk::disk_present() {
            early_print("[RAMFS] Disk detected, creating /dev/sda block device\n");
            RAMFS_INSTANCE.create_dev("dev/sda", FileType::BlockDev, 0x0800);
        }
    }
    early_print("[OK] RAMFS initialized\n");
}

pub fn create_file(name: &str, content: &[u8]) -> Option<u32> {
    unsafe { RAMFS_INSTANCE.create_file(name, content) }
}

pub fn create_dir(name: &str) -> Option<u32> {
    unsafe { RAMFS_INSTANCE.create_dir(name) }
}

/// Create a device node (block or char)
pub fn create_dev(name: &str, file_type: FileType, device_id: u32) -> Option<u32> {
    unsafe { RAMFS_INSTANCE.create_dev(name, file_type, device_id) }
}

pub fn read_file(inode_num: u32) -> Option<(usize, usize)> {
    unsafe { RAMFS_INSTANCE.read_file(inode_num) }
}

pub fn write_file(inode_num: u32, content: &[u8]) -> bool {
    unsafe { RAMFS_INSTANCE.write_file(inode_num, content) }
}

pub fn find_file(name: &str) -> Option<INode> {
    unsafe { RAMFS_INSTANCE.find_inode(name) }
}

/// Read file content by name, returns (data_ptr, size) or None
pub fn read_file_by_name(name: &str) -> Option<(usize, usize)> {
    unsafe {
        if let Some(inode) = RAMFS_INSTANCE.find_inode(name) {
            if inode.file_type == FileType::File {
                let start = inode.data;
                let end = start + inode.size as usize;
                return Some((start, end));
            }
        }
        None
    }
}

/// Get file data as a byte slice
pub fn get_file_data(start: usize, end: usize) -> Option<&'static [u8]> {
    unsafe {
        if start < RAMFS_INSTANCE.data.len() && end <= RAMFS_INSTANCE.data.len() && start < end {
            Some(&RAMFS_INSTANCE.data[start..end])
        } else {
            None
        }
    }
}

pub fn list_files() -> usize {
    unsafe { RAMFS_INSTANCE.list_files() }
}

/// Iterate over all files in RAMFS, calling the closure with (name, is_dir)
pub fn for_each_file<F>(mut f: F)
where
    F: FnMut(&str, bool),
{
    unsafe {
        for opt in &RAMFS_INSTANCE.inodes {
            if let Some(ref inode) = opt {
                if inode.file_type == FileType::Directory || inode.file_type == FileType::File {
                    let name = unsafe { core::str::from_utf8_unchecked(&inode.name) };
                    let name = name.trim_end_matches('\0');
                    if !name.is_empty() {
                        f(name, inode.file_type == FileType::Directory);
                    }
                }
            }
        }
    }
}

/// Delete a file by name. Returns true if found and removed.
pub fn delete_file(name: &str) -> bool {
    unsafe {
        for opt in RAMFS_INSTANCE.inodes.iter_mut() {
            if let Some(ref mut inode) = opt {
                let inode_name = core::str::from_utf8_unchecked(&inode.name);
                if inode_name.trim_end_matches('\0') == name {
                    // Release data if it's a file
                    if inode.file_type == FileType::File && inode.size > 0 {
                        // Data is in the bump allocator — can't free individual blocks,
                        // but we mark the inode as unused so the slot is reclaimed.
                    }
                    *opt = None;
                    return true;
                }
            }
        }
    }
    false
}

/// Delete a directory by name. Only empty directories can be deleted.
pub fn delete_dir(name: &str) -> bool {
    unsafe {
        // Check if directory has children
        for opt in &RAMFS_INSTANCE.inodes {
            if let Some(ref inode) = opt {
                let inode_name = core::str::from_utf8_unchecked(&inode.name);
                let inode_name = inode_name.trim_end_matches('\0');
                if !inode_name.is_empty() && inode_name.starts_with(name) && inode_name != name {
                    return false; // directory not empty
                }
            }
        }
        // Now delete the directory inode
        for opt in RAMFS_INSTANCE.inodes.iter_mut() {
            if let Some(ref mut inode) = opt {
                let inode_name = core::str::from_utf8_unchecked(&inode.name);
                if inode_name.trim_end_matches('\0') == name && inode.file_type == FileType::Directory {
                    *opt = None;
                    return true;
                }
            }
        }
    }
    false
}

/// List files in a specific directory. dir="" means root.
pub fn for_each_file_in_dir<F>(dir: &str, mut f: F)
where
    F: FnMut(&str, bool),
{
    unsafe {
        for opt in &RAMFS_INSTANCE.inodes {
            if let Some(ref inode) = opt {
                if inode.file_type == FileType::Directory || inode.file_type == FileType::File {
                    let full_name = core::str::from_utf8_unchecked(&inode.name);
                    let full_name = full_name.trim_end_matches('\0');
                    if full_name.is_empty() {
                        continue;
                    }
                    if dir.is_empty() {
                        if !full_name.contains('/') {
                            f(full_name, inode.file_type == FileType::Directory);
                        }
                    } else {
                        let mut prefix = [0u8; 64];
                        let dir_bytes = dir.as_bytes();
                        let mut i = 0;
                        while i < dir_bytes.len() && i < 63 {
                            prefix[i] = dir_bytes[i];
                            i += 1;
                        }
                        if !dir.ends_with('/') && i < 63 {
                            prefix[i] = b'/';
                            i += 1;
                        }
                        let prefix_str = core::str::from_utf8_unchecked(&prefix[..i]);
                        if let Some(rest) = full_name.strip_prefix(prefix_str) {
                            if !rest.contains('/') {
                                f(rest, inode.file_type == FileType::Directory);
                            }
                        }
                    }
                }
            }
        }
    }
}
