//! RAM Filesystem for ANKH Kernel
//! A simple in-memory filesystem

use crate::kernel::vfs::{FileType, INode, Permissions};

const RAMFS_MAX_FILES: usize = 256;
const RAMFS_MAX_DATA: usize = 512 * 1024;
const RAMFS_MAX_ENTRIES: usize = 64;

pub struct RamFS {
    pub inodes: [Option<INode>; RAMFS_MAX_FILES],
    pub data: [u8; RAMFS_MAX_DATA],
    data_used: usize,
    next_inode: u32,
    dir_entries: [&'static str; RAMFS_MAX_ENTRIES],
    dir_count: usize,
}

impl RamFS {
    pub const fn new() -> Self {
        RamFS {
            inodes: [None; RAMFS_MAX_FILES],
            data: [0u8; RAMFS_MAX_DATA],
            data_used: 0,
            next_inode: 1,
            dir_entries: [""; RAMFS_MAX_ENTRIES],
            dir_count: 0,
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

    fn add_dir_entry(&mut self, name: &str) {
        if self.dir_count < RAMFS_MAX_ENTRIES {
            // Simple storage - just store static strings
            self.dir_count += 1;
        }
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
                    if content.len() > inode.size as usize {
                        return false;
                    }
                    let start = inode.data;
                    self.data[start..start + content.len()].copy_from_slice(content);
                    inode.size = content.len() as u64;
                    return true;
                }
            }
        }
        false
    }

    pub fn find_inode(&self, name: &str) -> Option<INode> {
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
        let user_test_elf = include_bytes!("../../user_test.elf");
        let _ = self.create_file("bin/user_test", user_test_elf);
    }
}

pub static mut RAMFS_INSTANCE: RamFS = RamFS::new();

pub fn init() {
    use crate::kernel::io::early_print;
    unsafe {
        RAMFS_INSTANCE = RamFS::new();
        RAMFS_INSTANCE.init_default_files();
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
