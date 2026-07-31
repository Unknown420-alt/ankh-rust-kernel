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
    /// Which mount table slot owns this inode (used for dispatching write/read).
    pub mount_id: u32,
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
            mount_id: 0,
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

    /// Get file/directory info by inode number. Default searches by path.
    fn stat_by_inode(&self, inode_num: u32) -> Option<INode> {
        let _ = inode_num;
        None
    }

    /// Close a file (inode). Default is no-op.
    fn close(&self, _inode: u32) {}

    /// Create a device node (block or character).
    fn create_dev(&mut self, name: &str, file_type: FileType, device_id: u32) -> Option<u32>;

    /// Delete a file by path. Returns true if found and removed.
    fn unlink(&mut self, path: &str) -> bool;

    /// Delete a directory by path. Returns true if empty and removed.
    fn rmdir(&mut self, path: &str) -> bool;

    /// Return a raw pointer to this filesystem's data buffer.
    /// Used by VFS.data_ptr() to dispatch to the correct backing store.
    fn data_ptr(&self) -> *const u8 {
        core::ptr::null()
    }
}

#[derive(Clone, Copy)]
pub struct MountPoint {
    pub path: &'static str,
    pub fs: *mut dyn FileSystem,
    pub device: usize,
}

/// Canonicalize a path by resolving "." and ".." components and removing empty segments.
/// This prevents path traversal attacks where ".." sequences could escape the VFS root.
/// Writes the canonical path into `buf` and returns a slice of the written bytes.
/// `buf` must be at least 1024 bytes.
fn canonicalize_path<'a>(path: &str, buf: &'a mut [u8]) -> &'a [u8] {
    let mut write_pos: usize = 0;
    // Store (start, len) pairs for each valid component in the original path
    let mut components: [(usize, usize); 64] = [(0, 0); 64];
    let mut comp_count: usize = 0;

    let bytes = path.as_bytes();
    let mut i = 0;

    // Skip leading slashes
    while i < bytes.len() && bytes[i] == b'/' {
        i += 1;
    }

    // Parse components
    while i < bytes.len() {
        let start = i;
        while i < bytes.len() && bytes[i] != b'/' {
            i += 1;
        }
        let len = i - start;

        if len == 0 {
            // Empty component from double slash — skip the slash and continue
            i += 1;
            continue;
        }

        let component = &bytes[start..start + len];

        if component == b"." {
            // Skip current-directory references
        } else if component == b".." {
            // Go up one level if possible
            if comp_count > 0 {
                comp_count -= 1;
            }
        } else if comp_count < 64 {
            components[comp_count] = (start, len);
            comp_count += 1;
        }

        // Skip the trailing slash after this component
        if i < bytes.len() && bytes[i] == b'/' {
            i += 1;
        }
    }

    // Rebuild canonical path from the saved components
    if comp_count == 0 {
        return &buf[..0];
    }

    for ci in 0..comp_count {
        if write_pos > 0 && write_pos < buf.len() {
            buf[write_pos] = b'/';
            write_pos += 1;
        }
        let (start, len) = components[ci];
        let copy_len = len.min(buf.len() - write_pos);
        let mut j = 0;
        while j < copy_len {
            buf[write_pos + j] = bytes[start + j];
            j += 1;
        }
        write_pos += copy_len;
    }

    &buf[..write_pos]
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
    /// Maps inode numbers to mount table slot indices.
    /// When open/create returns an inode, the owning mount slot is recorded here
    /// so that write/read dispatch to the correct filesystem without probing all mounts.
    inode_mount_map: UnsafeCell<[(u32, u32); 256]>,
    inode_map_count: UnsafeCell<usize>,
}

impl VFS {
    pub const fn new() -> Self {
        VFS {
            mounts: UnsafeCell::new([None; 8]),
            mount_count: UnsafeCell::new(0),
            inode_mount_map: UnsafeCell::new([(0, 0); 256]),
            inode_map_count: UnsafeCell::new(0),
        }
    }

    /// Record that an inode was opened/created through the given mount slot.
    fn record_inode_mount(&self, inode: u32, mount_slot: u32) {
        let len = unsafe { &mut *self.inode_map_count.get() };
        let map = unsafe { &mut *self.inode_mount_map.get() };
        // Check for existing entry (update if found)
        for i in 0..*len {
            if map[i].0 == inode {
                map[i].1 = mount_slot;
                return;
            }
        }
        if *len < 256 {
            map[*len] = (inode, mount_slot);
            *len += 1;
        }
    }

    /// Look up which mount slot owns the given inode number.
    fn find_mount_for_inode(&self, inode: u32) -> Option<u32> {
        let map = unsafe { &*self.inode_mount_map.get() };
        let len = unsafe { *self.inode_map_count.get() };
        for i in 0..len {
            if map[i].0 == inode {
                return Some(map[i].1);
            }
        }
        None
    }

    /// Close a file inode — dispatches close to the owning filesystem.
    pub fn close_inode(&self, inode: u32) {
        if let Some(mount_idx) = self.find_mount_for_inode(inode) {
            let mounts = unsafe { &*self.mounts.get() };
            if let Some(Some(ref mp)) = mounts.get(mount_idx as usize) {
                unsafe {
                    (*mp.fs).close(inode);
                }
            }
            // Remove the mapping entry
            let len = unsafe { &mut *self.inode_map_count.get() };
            let map = unsafe { &mut *self.inode_mount_map.get() };
            for i in 0..*len {
                if map[i].0 == inode {
                    *len -= 1;
                    if i < *len {
                        map[i] = map[*len];
                    }
                    break;
                }
            }
        }
    }

    /// Register a filesystem mount at the given path prefix.
    pub fn mount(&self, path: &'static str, fs: *mut dyn FileSystem, device: usize) -> bool {
        if fs.is_null() {
            return false;
        }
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

    /// Check if an inode grants the requested permissions.
    /// Returns true if the inode has all requested permission bits set.
    fn check_inode_perm(&self, inode: u32, want_read: bool, want_write: bool) -> bool {
        let mounts = unsafe { &*self.mounts.get() };
        for mp_opt in mounts {
            if let Some(ref mp) = mp_opt {
                unsafe {
                    if let Some(ref fs) = mp.fs.as_ref() {
                        if let Some(inode_info) = fs.stat_by_inode(inode) {
                            if want_read && !inode_info.permissions.read { return false; }
                            if want_write && !inode_info.permissions.write { return false; }
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    /// Open a file by path and return its inode number.
    /// Checks that the file has read permission — kernel callers can bypass.
    pub fn open(&self, path: &str) -> Option<u32> {
        // Canonicalize path to prevent traversal attacks
        let mut canon_buf = [0u8; 1024];
        let canon_bytes = canonicalize_path(path, &mut canon_buf);
        let norm_core = core::str::from_utf8(canon_bytes).unwrap_or("");
        let norm = norm_core.trim_start_matches('/');
        if norm.is_empty() {
            return None;
        }
        let mounts = unsafe { &*self.mounts.get() };
        for (idx, mp_opt) in mounts.iter().enumerate() {
            if let Some(ref mp) = mp_opt {
                let rel = rel_path(mp.path, norm);
                if let Some(rel) = rel {
                    unsafe {
                        if let Some(ref fs) = mp.fs.as_ref() {
                            if !rel.is_empty() {
                                if let Some(inum) = fs.open(rel) {
                                    self.record_inode_mount(inum, idx as u32);
                                    // Verify read permission on the inode
                                    if !self.check_inode_perm(inum, true, false) {
                                        return None;
                                    }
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
    /// Checks read permission before returning data.
    pub fn read(&self, inode: u32) -> Option<(usize, usize)> {
        if !self.check_inode_perm(inode, true, false) { return None; }
        let mounts = unsafe { &*self.mounts.get() };
        for (idx, mp_opt) in mounts.iter().enumerate() {
            if let Some(ref mp) = mp_opt {
                unsafe {
                    if let Some(ref fs) = mp.fs.as_ref() {
                        if let Some(result) = fs.read(inode) {
                            self.record_inode_mount(inode, idx as u32);
                            return Some(result);
                        }
                    }
                }
            }
        }
        None
    }

    /// Write data to a file inode.
    /// Checks write permission before modifying data.
    pub fn write(&self, inode: u32, data: &[u8]) -> bool {
        if !self.check_inode_perm(inode, false, true) { return false; }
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
        // Canonicalize path to prevent traversal attacks
        let mut _canon_buf = [0u8; 256]; let canon_slice = canonicalize_path(path, &mut _canon_buf);
        let norm_core = core::str::from_utf8(canon_slice).unwrap_or("");
        let norm = norm_core.trim_start_matches('/');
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
        // Canonicalize path to prevent traversal attacks
        let mut _canon_buf = [0u8; 256]; let canon_slice = canonicalize_path(path, &mut _canon_buf);
        let norm_core = core::str::from_utf8(canon_slice).unwrap_or("");
        let norm = norm_core.trim_start_matches('/');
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
        // Canonicalize path to prevent traversal attacks
        let mut _canon_buf = [0u8; 256]; let canon_slice = canonicalize_path(path, &mut _canon_buf);
        let norm_core = core::str::from_utf8(canon_slice).unwrap_or("");
        let norm = norm_core.trim_start_matches('/');
        if norm.is_empty() {
            // Path was "/" — root directory of the mount.
            // Return a synthetic root INode for the first mount point.
            let mounts = unsafe { &*self.mounts.get() };
            for mp_opt in mounts {
                if let Some(ref mp) = mp_opt {
                    unsafe {
                        if let Some(ref fs) = mp.fs.as_ref() {
                            // Try to stat "" which ramfs treats as root
                            if let Some(inode) = fs.stat("") {
                                return Some(inode);
                            }
                            // Fallback: create a synthetic root directory inode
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
                    }
                }
            }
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

    /// Return a raw pointer to the data buffer for a given inode.
    /// Dispatches to the owning filesystem's data_ptr() via the inode-mount map.
    /// Used by syscall for efficient bulk copies after calling read().
    pub fn data_ptr(&self, inode: u32) -> *const u8 {
        if let Some(mount_idx) = self.find_mount_for_inode(inode) {
            let mounts = unsafe { &*self.mounts.get() };
            if let Some(Some(ref mp)) = mounts.get(mount_idx as usize) {
                unsafe { return (*mp.fs).data_ptr(); }
            }
        }
        // Fallback: iterate all mounts
        let mounts = unsafe { &*self.mounts.get() };
        for mp_opt in mounts {
            if let Some(ref mp) = mp_opt {
                unsafe {
                    let ptr = (*mp.fs).data_ptr();
                    if !ptr.is_null() {
                        return ptr;
                    }
                }
            }
        }
        core::ptr::null()
    }

    /// Read file data directly into a caller-provided buffer.
    /// Returns the number of bytes copied, or None on error.
    /// This bypasses the (start, end) + data_ptr pattern for filesystems
    /// that don't expose a contiguous data buffer (e.g. ext2).
    pub fn read_into(&self, inode: u32, buf: &mut [u8]) -> Option<usize> {
        let mounts = unsafe { &*self.mounts.get() };
        for mp_opt in mounts {
            if let Some(ref mp) = mp_opt {
                unsafe {
                    if let Some(ref fs) = mp.fs.as_ref() {
                        if let Some((start, end)) = fs.read(inode) {
                            let size = end - start;
                            let copy_size = size.min(buf.len());
                            if copy_size == 0 {
                                return Some(0);
                            }
                            let ptr = fs.data_ptr();
                            if !ptr.is_null() {
                                core::ptr::copy_nonoverlapping(
                                    ptr.add(start),
                                    buf.as_mut_ptr(),
                                    copy_size,
                                );
                                self.record_inode_mount(inode, {
                                    // Find this mount's index
                                    let mounts_inner = unsafe { &*self.mounts.get() };
                                    mounts_inner.iter().position(|m| {
                                        m.as_ref().map_or(false, |x| x.fs as *const () == mp.fs as *const ())
                                    }).unwrap_or(0) as u32
                                });
                                return Some(copy_size);
                            }
                        }
                    }
                }
            }
        }
        None
    }

    /// Try to mount ext2 as the root filesystem on the given ATA drive.
    /// Returns true if a valid ext2 filesystem was found and mounted.
    /// Must be called after VFS init.
    pub fn mount_root_ext2(drive: u8) -> bool {
        if crate::kernel::fs::ext2::init_ext2(drive) {
            unsafe {
                if let Some(ref ext2_fs) = crate::kernel::fs::ext2::EXT2_FS {
                    let ext2_trait: &dyn FileSystem = ext2_fs;
                    let ext2_ptr: *mut dyn FileSystem =
                        ext2_trait as *const dyn FileSystem as *mut dyn FileSystem;
                    // Mount at "/" so ext2 is probed before RAMFS
                    VFS_INSTANCE.mount("/", ext2_ptr, drive as usize);
                    return true;
                }
            }
        }
        false
    }

    /// Delete a file by path. Canonicalizes the path first to prevent traversal.
    pub fn unlink(&self, path: &str) -> bool {
        let mut _canon_buf = [0u8; 256]; let canon_slice = canonicalize_path(path, &mut _canon_buf);
        let norm_core = core::str::from_utf8(canon_slice).unwrap_or("");
        let norm = norm_core.trim_start_matches('/');
        if norm.is_empty() { return false; }
        // Stat the file first to check if it exists and has write permission
        if let Some(inode_info) = self.stat(path) {
            if !inode_info.permissions.write { return false; }
        }
        let mounts = unsafe { &mut *self.mounts.get() };
        for mp_opt in mounts.iter_mut() {
            if let Some(ref mut mp) = mp_opt {
                if mp.path == "/" || mp.path.is_empty() {
                    unsafe {
                        return (*mp.fs).unlink(norm);
                    }
                }
            }
        }
        false
    }

    /// Delete a directory by path. Canonicalizes the path first to prevent traversal.
    pub fn rmdir(&self, path: &str) -> bool {
        let mut _canon_buf = [0u8; 256]; let canon_slice = canonicalize_path(path, &mut _canon_buf);
        let norm_core = core::str::from_utf8(canon_slice).unwrap_or("");
        let norm = norm_core.trim_start_matches('/');
        if norm.is_empty() { return false; }
        // Stat the dir first to check if it has write permission
        if let Some(inode_info) = self.stat(path) {
            if !inode_info.permissions.write { return false; }
        }
        let mounts = unsafe { &mut *self.mounts.get() };
        for mp_opt in mounts.iter_mut() {
            if let Some(ref mut mp) = mp_opt {
                if mp.path == "/" || mp.path.is_empty() {
                    unsafe {
                        return (*mp.fs).rmdir(norm);
                    }
                }
            }
        }
        false
    }

    /// Create a device node through the appropriate filesystem.
    pub fn create_dev(&self, path: &str, file_type: FileType, device_id: u32) -> Option<u32> {
        // Canonicalize path to prevent traversal attacks
        let mut _canon_buf = [0u8; 256]; let canon_slice = canonicalize_path(path, &mut _canon_buf);
        let norm_core = core::str::from_utf8(canon_slice).unwrap_or("");
        let norm = norm_core.trim_start_matches('/');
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
