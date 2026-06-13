//! Virtual File System for ANKH Kernel - Simplified Implementation

const MAX_FILE_SIZE: usize = 65536;
const MAX_DIR_ENTRIES: usize = 64;
const MAX_FILES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FileType {
    File,
    Directory,
    CharDev,
    BlockDev,
    Pipe,
    Socket,
    Symlink,
}

#[derive(Debug, Clone, Copy)]
pub struct Permissions {
    pub read: bool,
    pub write: bool,
    pub execute: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct INode {
    pub inode_num: u32,
    pub file_type: FileType,
    pub size: u64,
    pub permissions: Permissions,
    // UID/GID removed - ANKH uses pure capability-based access control
    pub data: usize,
    pub name: [u8; 64],
}

impl INode {
    pub fn new(inum: u32, ft: FileType) -> Self {
        INode {
            inode_num: inum,
            file_type: ft,
            size: 0,
            permissions: Permissions {
                read: true,
                write: true,
                execute: false,
            },
            // uid/gid removed - ANKH uses pure capability-based access control
            data: 0,
            name: [0u8; 64],
        }
    }

    pub fn set_name(&mut self, name: &str) {
        let bytes = name.as_bytes();
        let len = bytes.len().min(63);
        self.name[..len].copy_from_slice(&bytes[..len]);
        self.name[len] = 0;
    }
}

#[repr(C)]
pub struct File {
    pub inode: *mut INode,
    pub position: u64,
    pub flags: u32,
}

impl File {
    pub fn new(inode: *mut INode) -> Self {
        File {
            inode,
            position: 0,
            flags: 0,
        }
    }
}

#[repr(C)]
pub struct Superblock {
    pub fs_type: &'static str,
    pub block_size: u32,
    pub inode_count: u32,
    pub block_count: u32,
    pub free_blocks: u32,
    pub free_inodes: u32,
    pub root_inode: *mut INode,
}

pub trait FileSystem {
    fn name(&self) -> &str;
    fn mount(&mut self, device: usize) -> bool;
    fn sync(&self) -> bool;
}

#[derive(Clone, Copy)]
pub struct MountPoint {
    pub path: &'static str,
    pub fs: &'static dyn FileSystem,
    pub device: usize,
}

pub struct VFS {
    mounts: [Option<MountPoint>; 4],
    mount_count: usize,
}

impl VFS {
    pub const fn new() -> Self {
        VFS {
            mounts: [None; 4],
            mount_count: 0,
        }
    }
    pub fn mount(
        &mut self,
        path: &'static str,
        fs: &'static dyn FileSystem,
        device: usize,
    ) -> bool {
        if self.mount_count >= 4 {
            return false;
        }
        self.mounts[self.mount_count] = Some(MountPoint { path, fs, device });
        self.mount_count += 1;
        true
    }
    pub fn umount(&mut self, _path: &str) -> bool {
        false
    }

    /// Open a file and return its inode number
    pub fn open(&self, path: &str) -> Option<u32> {
        crate::kernel::ramfs::find_file(path).map(|inode| inode.inode_num)
    }

    /// Read file data from an inode, returns (start, end) offsets
    pub fn read(&self, inode: u32) -> Option<(usize, usize)> {
        crate::kernel::ramfs::read_file(inode)
    }

    /// Write data to a file inode
    pub fn write(&self, inode: u32, data: &[u8]) -> bool {
        crate::kernel::ramfs::write_file(inode, data)
    }

    /// Create a new file
    pub fn create(&self, path: &str, data: &[u8]) -> Option<u32> {
        crate::kernel::ramfs::create_file(path, data)
    }

    /// Create a directory
    pub fn mkdir(&self, path: &str) -> Option<u32> {
        crate::kernel::ramfs::create_dir(path)
    }

    /// Get file/directory info
    pub fn stat(&self, path: &str) -> Option<INode> {
        crate::kernel::ramfs::find_file(path)
    }
}

pub static mut VFS_INSTANCE: VFS = VFS::new();

pub fn init() {
    use crate::kernel::io::early_print;
    unsafe {
        VFS_INSTANCE = VFS::new();
        
        // Initialize disk driver
        crate::kernel::disk::init();
        
        // If disk is present, create a block device entry
        if crate::kernel::disk::disk_present() {
            early_print("[VFS] Disk detected, creating block device\n");
            // Create /dev/sda block device in RAMFS
            let _ = crate::kernel::ramfs::create_dev("sda", FileType::BlockDev, 0x0800);
        }
    }
    early_print("[OK] VFS initialized\n");
}
