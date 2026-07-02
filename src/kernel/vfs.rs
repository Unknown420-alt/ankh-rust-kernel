//! Virtual File System for ANKH Kernel
//!
//! Provides an abstraction layer over filesystem implementations (RAMFS, ATA/disk).
//! The VFS dispatches all file operations to the appropriate mounted filesystem
//! via the `FileSystem` trait.

use core::cell::UnsafeCell;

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

/// FileSystem trait — all filesystem implementations must implement this.
///
/// Provides open/read/write/close/create/mkdir/stat operations.
/// The VFS dispatches through mount points using this trait.
pub trait FileSystem {
    /// Return the filesystem name (e.g. "ramfs", "devfs")
    fn name(&self) -> &str;

    /// Mount the filesystem on the given device.
    fn mount(&mut self, device: usize) -> bool;

    /// Sync all pending writes to backing store.
    fn sync(&self) -> bool;

    /// Open a file by path and return its inode number.
    fn open(&self, path: &str) -> Option<u32>;

    /// Read file data from an inode, returns (start, end) offsets into filesystem data.
    fn read(&self, inode: u32) -> Option<(usize, usize)>;

    /// Write data to a file inode.
    fn write(&mut self, inode: u32, data: &[u8]) -> bool;

    /// Create a new file.
    fn create(&mut self, path: &str, data: &[u8]) -> Option<u32>;

    /// Create a directory.
    fn mkdir(&mut self, path: &str) -> Option<u32>;

    /// Get file/directory info by path.
    fn stat(&self, path: &str) -> Option<INode>;

    /// Close a file (inode). Default is no-op.
    fn close(&self, _inode: u32) {}

    /// Create a device node (block or character).
    fn create_dev(&mut self, name: &str, file_type: FileType, device_id: u32) -> Option<u32>;
}

#[derive(Clone, Copy)]
pub struct MountPoint {
    pub path: &'static str,
    pub fs: *mut dyn FileSystem,
    pub device: usize,
}

/// Compute the path relative to a mount point.
/// Returns None if the path does not belong to this mount.
fn rel_path<'a>(mount_path: &str, norm_path: &'a str) -> Option<&'a str> {
    let mp = mount_path.trim_start_matches('/').trim_end_matches('/');
    if mp.is_empty() || mount_path == "/" {
        return Some(norm_path);
    }
    if norm_path == mp {
        return Some("");
    }
    if norm_path.starts_with(mp) && norm_path.as_bytes().get(mp.len()) == Some(&b'/') {
        return Some(norm_path[mp.len()..].trim_start_matches('/'));
    }
    None
}

pub struct VFS {
    /// Mount table — wrapped in UnsafeCell so that &self methods can dispatch
    /// write operations to the underlying filesystem without violating Rust's
    /// aliasing rules. This is sound because the kernel is single-threaded.
    mounts: UnsafeCell<[Option<MountPoint>; 8]>,
    mount_count: UnsafeCell<usize>,
}

impl VFS {
    pub const fn new() -> Self {
        VFS {
            mounts: UnsafeCell::new([None; 8]),
            mount_count: UnsafeCell::new(0),
        }
    }

    /// Register a filesystem mount at the given path prefix.
    pub fn mount(&self, path: &'static str, fs: *mut dyn FileSystem, device: usize) -> bool {
        let count = unsafe { &mut *self.mount_count.get() };
        if *count >= 8 {
            return false;
        }
        let mounts = unsafe { &mut *self.mounts.get() };
        mounts[*count] = Some(MountPoint { path, fs, device });
        *count += 1;
        true
    }

    pub fn umount(&self, _path: &str) -> bool {
        false
    }

    /// Open a file by path and return its inode number.
    pub fn open(&self, path: &str) -> Option<u32> {
        let norm = path.trim_start_matches('/');
        if norm.is_empty() {
            return None;
        }
        let mounts = unsafe { &*self.mounts.get() };
        for mp_opt in mounts {
            if let Some(ref mp) = mp_opt {
                let rel = rel_path(mp.path, norm);
                if let Some(rel) = rel {
                    unsafe {
                        if let Some(ref fs) = mp.fs.as_ref() {
                            if !rel.is_empty() {
                                if let Some(inum) = fs.open(rel) {
                                    return Some(inum);
                                }
                            }
                        }
                    }
                }
            }
        }
        None
    }

    /// Read file data from an inode, returns (start, end) offsets.
    pub fn read(&self, inode: u32) -> Option<(usize, usize)> {
        let mounts = unsafe { &*self.mounts.get() };
        for mp_opt in mounts {
            if let Some(ref mp) = mp_opt {
                unsafe {
                    if let Some(ref fs) = mp.fs.as_ref() {
                        if let Some(result) = fs.read(inode) {
                            return Some(result);
                        }
                    }
                }
            }
        }
        None
    }

    /// Write data to a file inode.
    pub fn write(&self, inode: u32, data: &[u8]) -> bool {
        let mounts = unsafe { &mut *self.mounts.get() };
        for mp_opt in mounts.iter_mut() {
            if let Some(ref mut mp) = mp_opt {
                unsafe {
                    if (*mp.fs).write(inode, data) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Create a new file.
    pub fn create(&self, path: &str, data: &[u8]) -> Option<u32> {
        let norm = path.trim_start_matches('/');
        if norm.is_empty() {
            return None;
        }
        let mounts = unsafe { &mut *self.mounts.get() };
        for mp_opt in mounts.iter_mut() {
            if let Some(ref mut mp) = mp_opt {
                if mp.path == "/" || mp.path.is_empty() {
                    unsafe {
                        if let Some(inum) = (*mp.fs).create(norm, data) {
                            return Some(inum);
                        }
                    }
                }
            }
        }
        None
    }

    /// Create a directory.
    pub fn mkdir(&self, path: &str) -> Option<u32> {
        let norm = path.trim_start_matches('/');
        if norm.is_empty() {
            return None;
        }
        let mounts = unsafe { &mut *self.mounts.get() };
        for mp_opt in mounts.iter_mut() {
            if let Some(ref mut mp) = mp_opt {
                if mp.path == "/" || mp.path.is_empty() {
                    unsafe {
                        if let Some(inum) = (*mp.fs).mkdir(norm) {
                            return Some(inum);
                        }
                    }
                }
            }
        }
        None
    }

    /// Get file/directory info.
    pub fn stat(&self, path: &str) -> Option<INode> {
        let norm = path.trim_start_matches('/');
        if norm.is_empty() {
            return None;
        }
        let mounts = unsafe { &*self.mounts.get() };
        for mp_opt in mounts {
            if let Some(ref mp) = mp_opt {
                let rel = rel_path(mp.path, norm);
                if let Some(rel) = rel {
                    unsafe {
                        if let Some(ref fs) = mp.fs.as_ref() {
                            if !rel.is_empty() {
                                if let Some(inode) = fs.stat(rel) {
                                    return Some(inode);
                                }
                            }
                        }
                    }
                }
            }
        }
        None
    }

    /// Return a raw pointer to the underlying data buffer.
    /// Used by syscall for efficient bulk copies.
    pub fn data_ptr(&self) -> *const u8 {
        unsafe { crate::kernel::ramfs::RAMFS_INSTANCE.data.as_ptr() }
    }

    /// Create a device node through the appropriate filesystem.
    pub fn create_dev(&self, path: &str, file_type: FileType, device_id: u32) -> Option<u32> {
        let norm = path.trim_start_matches('/');
        if norm.is_empty() {
            return None;
        }
        let mounts = unsafe { &mut *self.mounts.get() };
        for mp_opt in mounts.iter_mut() {
            if let Some(ref mut mp) = mp_opt {
                if mp.path == "/" || mp.path.is_empty() {
                    unsafe {
                        if let Some(inum) = (*mp.fs).create_dev(norm, file_type, device_id) {
                            return Some(inum);
                        }
                    }
                }
            }
        }
        None
    }
}

pub static mut VFS_INSTANCE: VFS = VFS::new();

pub fn init() {
    use crate::kernel::io::early_print;
    unsafe {
        // SAFETY: single-threaded kernel, static mut accessed once during init
        *(&raw mut VFS_INSTANCE) = VFS::new();

        // Mount RAMFS as the root filesystem.
        // RAMFS_INSTANCE will be fully initialized when ramfs::init() runs later;
        // the pointer to the static remains valid because the RamFS type (and
        // thus its FileSystem vtable) is the same across the reassignment.
        let ramfs_ptr: *mut dyn FileSystem =
            &raw mut crate::kernel::ramfs::RAMFS_INSTANCE as *mut dyn FileSystem;
        VFS_INSTANCE.mount("/", ramfs_ptr, 0);

        // Initialize disk driver — skip if no hardware (QEMU without -drive)
        // disk::init() probes ATA ports which GP on bare hardware without a controller
        // crate::kernel::disk::init();

        // Note: /dev/sda device node is created in ramfs::init()
        // after default files are set up (so "dev/" directory exists).
    }
    early_print("[OK] VFS initialized\n");
}
