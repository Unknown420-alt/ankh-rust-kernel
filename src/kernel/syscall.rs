//! System Calls for ANKH Kernel

// Syscall numbers – unique per constant, Linux x86_64 compatible where practical.
pub const SYS_READ: usize = 0;
pub const SYS_WRITE: usize = 1;
pub const SYS_OPEN: usize = 2;
pub const SYS_CLOSE: usize = 3;
pub const SYS_STAT: usize = 4;
pub const SYS_FSTAT: usize = 5;
pub const SYS_LSEEK: usize = 8;
pub const SYS_MMAP: usize = 9;
pub const SYS_MPROTECT: usize = 10;
pub const SYS_MUNMAP: usize = 11;
pub const SYS_CHMOD: usize = 15;
pub const SYS_GETCWD: usize = 17;
pub const SYS_GETPID: usize = 39;
pub const SYS_SETUID: usize = 23;
pub const SYS_GETUID: usize = 24;
pub const SYS_NANOSLEEP: usize = 35;
pub const SYS_KILL: usize = 37;
pub const SYS_RMDIR: usize = 40;
pub const SYS_DUP: usize = 41;
pub const SYS_PIPE: usize = 42;
pub const SYS_TIMES: usize = 43;
pub const SYS_BRK: usize = 45;
pub const SYS_SETGID: usize = 46;
pub const SYS_GETGID: usize = 47;
pub const SYS_GETEUID: usize = 49;
pub const SYS_GETEGID: usize = 50;
pub const SYS_IOCTL: usize = 54;
pub const SYS_FCNTL: usize = 55;
pub const SYS_CLONE: usize = 56;
pub const SYS_FORK: usize = 57;
pub const SYS_EXECVE: usize = 59;
pub const SYS_EXIT: usize = 60;
pub const SYS_WAIT4: usize = 61;
pub const SYS_DUP2: usize = 63;
pub const SYS_GETPPID: usize = 64;
pub const SYS_GETPGRP: usize = 65;
pub const SYS_SETSID: usize = 66;
pub const SYS_SIGACTION: usize = 67;
pub const SYS_SIGSUSPEND: usize = 72;
pub const SYS_SIGPENDING: usize = 73;
pub const SYS_SIGPROCMASK: usize = 74;
pub const SYS_SIGRETURN: usize = 78;
pub const SYS_CHDIR: usize = 80;
pub const SYS_MKDIR: usize = 83;
pub const SYS_CREAT: usize = 85;
pub const SYS_UNLINK: usize = 87;
pub const SYS_SYSINFO: usize = 99;
pub const SYS_SETPGID: usize = 109;
pub const SYS_UNAME: usize = 160;
pub const SYS_GETTID: usize = 186;
pub const SYS_TIME: usize = 201;
pub const SYS_GETDENTS64: usize = 217;
pub const SYS_CLOCK_GETTIME: usize = 228;
pub const SYS_NEWFSTATAT: usize = 262;
pub const SYS_MMAP_TIER: usize = 263;

// ---------------------------------------------------------------------------
// AI batch syscalls (Phase 3 – Inference Integration)
// ---------------------------------------------------------------------------

pub const SYS_AI_BATCH_START: usize = 264;
pub const SYS_AI_BATCH_END: usize = 265;
pub const SYS_AI_KVCACHE_RESERVE: usize = 266;
pub const SYS_AI_INFERENCE_STEP: usize = 267;
pub const SYS_GPU_GET_STATS: usize = 268;

pub const O_RDONLY: u32 = 0;
pub const O_WRONLY: u32 = 1;
pub const O_RDWR: u32 = 2;
pub const O_CREAT: u32 = 64;
pub const O_EXCL: u32 = 128;
pub const O_TRUNC: u32 = 512;
pub const O_APPEND: u32 = 1024;

pub const SEEK_SET: u32 = 0;
pub const SEEK_CUR: u32 = 1;
pub const SEEK_END: u32 = 2;

pub const PROT_READ: u32 = 1;
pub const PROT_WRITE: u32 = 2;
pub const PROT_EXEC: u32 = 4;

pub const MAP_SHARED: u32 = 1;
pub const MAP_PRIVATE: u32 = 2;
pub const MAP_ANONYMOUS: u32 = 32;

// ---------------------------------------------------------------------------
// AI-aware tiered mmap
// ---------------------------------------------------------------------------

/// Userspace-facing request structure for `SYS_MMAP_TIER`.
///
/// The caller fills this struct and passes a pointer as the first syscall
/// argument.  The kernel routes the allocation to the matching tier pool
/// (see `memory_tiers::AllocationTier`).
#[repr(C)]
pub struct MmapTierRequest {
    /// Number of bytes requested.
    pub size: usize,
    /// Alignment constraint (power of two, 0 = default 8-byte).
    pub alignment: usize,
    /// One of `MEMTIER_WEIGHTS` / `MEMTIER_KVCACHE` / `MEMTIER_ACTIVATION`
    /// / `MEMTIER_DEFAULT` (which falls back to regular heap).
    pub tier: usize,
    /// Preferred address hint (currently ignored; may be used by a future
    /// page-granularity mmap backend).
    pub hint_address: usize,
}

/// Allocate memory from a tier pool on behalf of userspace.
///
/// Returns a pointer to the allocated region, or null on failure.
/// When `request.tier == MEMTIER_DEFAULT` the allocation falls back to
/// the regular kernel heap (same as `kmalloc`).
pub fn do_mmap_tier(request: *const MmapTierRequest) -> *mut u8 {
    if request.is_null() {
        return core::ptr::null_mut();
    }
    unsafe {
        let req = &*request;
        let tier = crate::kernel::memory_tiers::AllocationTier::from_usize(req.tier);
        let size = if req.size == 0 { 4096 } else { req.size };

        if tier == crate::kernel::memory_tiers::AllocationTier::Default {
            // Fallback to regular heap allocation
            crate::kernel::heap::kmalloc(size)
        } else {
            let ptr = crate::kernel::memory_tiers::tier_alloc(size, tier);
            if ptr.is_null() {
                // Tier exhausted → fall back to regular heap
                crate::kernel::heap::kmalloc(size)
            } else {
                ptr
            }
        }
    }
}

/// Query GPU statistics from userspace.
///
/// Writes a [`GpuStats`] structure to the pointer provided in `arg1`.
/// Returns 0 on success or `-EINVAL` if the pointer is null.
///
/// Syscall number: `SYS_GPU_GET_STATS` (264).
pub fn do_gpu_get_stats(result: *mut crate::kernel::gpu_cmd::GpuStats) -> isize {
    if result.is_null() {
        return EINVAL;
    }
    let stats = crate::kernel::gpu_cmd::gpu_get_stats();
    unsafe {
        result.write(stats);
    }
    0
}

pub const MAX_OPEN_FILES: usize = 128;

/// Globals for user mode execution after execve
pub static mut SHOULD_EXEC_USER: bool = false;
pub static mut EXEC_ENTRY_POINT: usize = 0;
pub static mut EXEC_STACK_TOP: usize = 0;

/// Signal delivery state shared with process::signal_check_frame
pub static mut SIGRETURN_PENDING_RIP: usize = 0;
pub static mut SIGRETURN_PENDING_RSP: usize = 0;

#[derive(Debug, Clone, Copy)]
pub struct FileDescriptor {
    pub flags: u32,
    pub offset: u64,
    pub inode: u32,
    pub is_tty: bool,
}

impl FileDescriptor {
    pub const fn new() -> Self {
        FileDescriptor {
            flags: O_RDONLY,
            offset: 0,
            inode: 0,
            is_tty: false,
        }
    }
}

pub static mut OPEN_FILES: [Option<FileDescriptor>; MAX_OPEN_FILES] = {
    let mut arr = [Option::<FileDescriptor>::None; MAX_OPEN_FILES];
    arr
};

pub fn alloc_fd() -> Option<usize> {
    unsafe {
        // SAFETY: 0..MAX_OPEN_FILES is an exclusive range, so i is always < MAX_OPEN_FILES
        for i in 0..MAX_OPEN_FILES {
            if OPEN_FILES[i].is_none() {
                return Some(i);
            }
        }
    }
    None // all slots occupied
}

pub fn get_fd(fd: usize) -> Option<FileDescriptor> {
    unsafe {
        if fd < MAX_OPEN_FILES {
            OPEN_FILES[fd]
        } else {
            None
        }
    }
}

pub fn set_fd(fd: usize, file: FileDescriptor) {
    unsafe {
        if fd < MAX_OPEN_FILES {
            OPEN_FILES[fd] = Some(file);
        }
    }
}

pub fn close_fd(fd: usize) {
    unsafe {
        if fd < MAX_OPEN_FILES {
            OPEN_FILES[fd] = None;
        }
    }
}

#[repr(C)]
pub struct Timespec {
    pub tv_sec: i64,
    pub tv_nsec: i64,
}

#[repr(C)]
pub struct Sysinfo {
    pub uptime: i64,
    pub loads: [u64; 3],
    pub totalram: u64,
    pub freeram: u64,
    pub sharedram: u64,
    pub bufferram: u64,
    pub totalswap: u64,
    pub freeswap: u64,
    pub procs: u16,
    pub pad: u16,
    pub totalhigh: u64,
    pub freehigh: u64,
    pub mem_unit: u32,
    pub _padding: [u8; 8],
}

#[repr(C)]
pub struct Stat {
    pub st_dev: u64,
    pub st_ino: u64,
    pub st_nlink: u64,
    pub st_mode: u32,
    // st_uid/st_gid: Legacy fields - kept for binary compatibility.
    // ANKH uses pure capability-based identity - these fields are not used.
    pub st_uid: u32,
    pub st_gid: u32,
    pub st_rdev: u64,
    pub st_size: i64,
    pub st_blksize: i64,
    pub st_blocks: i64,
    pub st_atim: Timespec,
    pub st_mtim: Timespec,
    pub st_ctim: Timespec,
    pub _padding: [u64; 3],
}

pub(crate) fn u64_to_str(val: u64) -> &'static str {
    static mut BUF: [u8; 32] = [0u8; 32];
    unsafe {
        if val == 0 {
            return "0";
        }
        let mut len = 0;
        let mut v = val;
        while v > 0 {
            BUF[len] = b'0' + (v % 10) as u8;
            len += 1;
            v /= 10;
        }
        for i in 0..len / 2 {
            let tmp = BUF[i];
            BUF[i] = BUF[len - 1 - i];
            BUF[len - 1 - i] = tmp;
        }
        BUF[len] = 0;
        core::str::from_utf8_unchecked(&BUF[..len])
    }
}

pub fn do_open(path: *const u8, flags: u32, _mode: u32) -> isize {
    if path.is_null() {
        return -14;
    }

    unsafe {
        let mut len = 0;
        while *path.add(len) != 0 {
            len += 1;
            if len > 255 {
                return -14;
            }
        }
        let slice = core::slice::from_raw_parts(path, len);
        let path_str = match core::str::from_utf8(slice) {
            Ok(s) => s,
            Err(_) => return -14,
        };

        if let Some(inode) = crate::kernel::vfs::VFS_INSTANCE.open(path_str) {
            if let Some(fd) = alloc_fd() {
                set_fd(
                    fd,
                    FileDescriptor {
                        flags,
                        offset: 0,
                        inode,
                        is_tty: false,
                    },
                );
                return fd as isize;
            }
            return -24;
        }

        if flags & O_CREAT != 0 {
            if let Some(inum) = crate::kernel::vfs::VFS_INSTANCE.create(path_str, b"") {
                if let Some(fd) = alloc_fd() {
                    set_fd(
                        fd,
                        FileDescriptor {
                            flags,
                            offset: 0,
                            inode: inum,
                            is_tty: false,
                        },
                    );
                    return fd as isize;
                }
            }
        }
    }
    -2
}

pub fn do_read(fd: usize, buf: *mut u8, count: usize) -> isize {
    if fd >= MAX_OPEN_FILES {
        return -9;
    }

    let file = match get_fd(fd) {
        Some(f) => f,
        None => return -9,
    };

    if fd == 0 || file.is_tty {
        return 0;
    }

    unsafe {
        if let Some((start, end)) = crate::kernel::vfs::VFS_INSTANCE.read(file.inode) {
            let file_size = (end - start) as u64;
            let offset = file.offset.min(file_size);
            let remaining = (file_size - offset) as usize;
            let to_read = count.min(remaining);

            if to_read > 0 {
                let data = crate::kernel::ramfs::RAMFS_INSTANCE.data.as_ptr();
                core::ptr::copy_nonoverlapping(data.add(start + offset as usize), buf, to_read);

                if let Some(mut f) = get_fd(fd) {
                    f.offset += to_read as u64;
                    set_fd(fd, f);
                }
                return to_read as isize;
            }
            return 0;
        }
    }
    return -5;
}

pub fn do_write(fd: usize, buf: *const u8, count: usize) -> isize {
    if fd >= MAX_OPEN_FILES {
        return -9;
    }

    let file = match get_fd(fd) {
        Some(f) => f,
        None => return -9,
    };

    if fd == 1 || fd == 2 || file.is_tty {
        unsafe {
            let slice = core::slice::from_raw_parts(buf, count);
            if let Ok(s) = core::str::from_utf8(slice) {
                crate::arch::vga::print(s);
            }
        }
        return count as isize;
    }

    unsafe {
        let slice = core::slice::from_raw_parts(buf, count);
        if crate::kernel::ramfs::write_file(file.inode, slice) {
            return count as isize;
        }
    }
    return -5;
}

pub fn do_lseek(fd: usize, offset: i64, whence: u32) -> isize {
    if fd >= MAX_OPEN_FILES {
        return -9;
    }
    let file = match get_fd(fd) {
        Some(f) => f,
        None => return -9,
    };

    unsafe {
        if let Some((start, end)) = crate::kernel::ramfs::read_file(file.inode) {
            let file_size = (end - start) as i64;
            let new_offset = match whence {
                SEEK_SET => offset,
                SEEK_CUR => file.offset as i64 + offset,
                SEEK_END => file_size + offset,
                _ => return -22,
            };
            if new_offset < 0 || new_offset > file_size {
                return -22;
            }
            if let Some(mut f) = get_fd(fd) {
                f.offset = new_offset as u64;
                set_fd(fd, f);
            }
            return new_offset as isize;
        }
    }
    return -9;
}

pub fn do_close(fd: usize) -> isize {
    if fd >= MAX_OPEN_FILES {
        return -9;
    }
    close_fd(fd);
    0
}

pub fn do_getcwd(buf: *mut u8, size: usize) -> isize {
    if buf.is_null() || size == 0 {
        return -22;
    }
    let cwd = b"/";
    if cwd.len() >= size {
        return -34;
    }
    unsafe {
        core::ptr::copy_nonoverlapping(cwd.as_ptr(), buf, cwd.len());
        *buf.add(cwd.len()) = 0;
    }
    (cwd.len() + 1) as isize
}

pub fn do_mkdir(path: *const u8, _mode: u32) -> isize {
    if path.is_null() {
        return -14;
    }
    unsafe {
        let mut len = 0;
        while *path.add(len) != 0 {
            len += 1;
            if len > 255 {
                return -14;
            }
        }
        let slice = core::slice::from_raw_parts(path, len);
        let path_str = match core::str::from_utf8(slice) {
            Ok(s) => s,
            Err(_) => return -14,
        };
        if crate::kernel::ramfs::create_dir(path_str).is_some() {
            return 0;
        }
    }
    -17
}

pub fn do_stat(path: *const u8, stat_buf: *mut Stat) -> isize {
    if path.is_null() || stat_buf.is_null() {
        return -14;
    }
    unsafe {
        let mut len = 0;
        while *path.add(len) != 0 {
            len += 1;
            if len > 255 {
                return -14;
            }
        }
        let slice = core::slice::from_raw_parts(path, len);
        let path_str = match core::str::from_utf8(slice) {
            Ok(s) => s,
            Err(_) => return -14,
        };
        if let Some(inode) = crate::kernel::ramfs::find_file(path_str) {
            (*stat_buf).st_ino = inode.inode_num as u64;
            (*stat_buf).st_size = inode.size as i64;
            (*stat_buf).st_mode = 0o100644;
            return 0;
        }
    }
    -2
}

pub fn do_fstat(fd: usize, stat_buf: *mut Stat) -> isize {
    if fd >= MAX_OPEN_FILES || stat_buf.is_null() {
        return -9;
    }
    let file = match get_fd(fd) {
        Some(f) => f,
        None => return -9,
    };
    unsafe {
        if let Some((start, end)) = crate::kernel::ramfs::read_file(file.inode) {
            (*stat_buf).st_ino = file.inode as u64;
            (*stat_buf).st_size = (end - start) as i64;
            (*stat_buf).st_mode = 0o100644;
            return 0;
        }
    }
    -5
}

/// Current program break for the heap (initialized to user heap base).
pub static mut CURRENT_BRK: usize = 0;

pub fn do_brk(addr: usize) -> isize {
    unsafe {
        if CURRENT_BRK == 0 {
            CURRENT_BRK = crate::kernel::user::USER_HEAP_BASE;
        }
        if addr == 0 {
            // brk(0): query current break
            return CURRENT_BRK as isize;
        }
        let heap_start = crate::kernel::user::USER_HEAP_BASE;
        let heap_end = heap_start + crate::kernel::user::USER_HEAP_SIZE;
        if addr >= heap_start && addr < heap_end {
            // Extending: ensure pages are accessible (memory is identity-mapped
            // in the 0x400000-0x80000000 range by the boot page tables, so the
            // address space is already backed for the full user heap region).
            // In a full implementation we would map new pages here.
            CURRENT_BRK = addr;
            addr as isize
        } else {
            -12 // ENOMEM
        }
    }
}
pub fn do_getpid() -> usize {
    1
}

/// Returns the effective user identity.
/// ANKH uses pure capability-based identity - this returns 0 (kernel init domain)
/// as all process identity is determined by capability holdings, not numeric IDs.
/// Syscall number preserved for binary compatibility.
pub fn do_getuid() -> usize {
    0
}

/// Returns the effective group identity.
/// ANKH uses pure capability-based identity - this returns 0 (kernel init group)
/// as all process identity is determined by capability holdings, not numeric IDs.
/// Syscall number preserved for binary compatibility.
pub fn do_getgid() -> usize {
    0
}

/// Returns the effective user identity (same as getuid in capability model).
/// ANKH uses pure capability-based identity - this returns 0 (kernel init domain).
pub fn do_geteuid() -> usize {
    0
}

/// Returns the effective group identity (same as getgid in capability model).
/// ANKH uses pure capability-based identity - this returns 0 (kernel init group).
pub fn do_getegid() -> usize {
    0
}
pub fn do_getppid() -> usize {
    0
}
pub fn do_sysinfo(info: *mut Sysinfo) -> isize {
    if info.is_null() {
        return -14;
    }
    unsafe {
        (*info).uptime = 0;
        (*info).totalram = 256 * 1024 * 1024;
        (*info).freeram = 128 * 1024 * 1024;
        (*info).procs = 1;
    }
    0
}

pub fn do_times(buf: *mut u64) -> isize {
    if !buf.is_null() {
        unsafe {
            *buf = crate::kernel::time::get_ticks();
        }
    }
    0
}

pub fn do_clock_gettime(_clock_id: usize, timespec: *mut Timespec) -> isize {
    if timespec.is_null() {
        return -22;
    }
    unsafe {
        let ticks = crate::kernel::time::get_ticks();
        (*timespec).tv_sec = (ticks / 100) as i64;
        (*timespec).tv_nsec = ((ticks % 100) * 10_000_000) as i64;
    }
    0
}

pub fn do_nanosleep(req: *const Timespec, _rem: *mut Timespec) -> isize {
    if req.is_null() {
        return -22;
    }
    unsafe {
        let secs = (*req).tv_sec;
        if secs > 0 {
            crate::kernel::time::sleep(secs as u64);
        }
    }
    0
}

pub fn do_dup(fd: usize) -> isize {
    if fd >= MAX_OPEN_FILES {
        return -9;
    }
    if let Some(new_fd) = alloc_fd() {
        if let Some(file) = get_fd(fd) {
            set_fd(new_fd, file);
            return new_fd as isize;
        }
    }
    -24
}

pub fn do_dup2(old_fd: usize, new_fd: usize) -> isize {
    if old_fd >= MAX_OPEN_FILES || new_fd >= MAX_OPEN_FILES {
        return -9;
    }
    if let Some(file) = get_fd(old_fd) {
        close_fd(new_fd);
        set_fd(new_fd, file);
        return new_fd as isize;
    }
    -9
}

pub fn do_clone(_flags: usize, _stack: usize, _parent_tid: usize, _new_tls: usize) -> isize {
    // Simplified fork - returns 0 to child, child PID to parent
    // In a real implementation, we'd copy the page tables and process state

    // Create new process entry — create_process handles PID allocation (no double increment)
    match crate::kernel::process::create_process("child") {
        Some(pid) => pid as isize,
        None => -1,
    }
}

pub fn do_execve(path: *const u8, argv: *const *const u8, _envp: *const *const u8) -> isize {
    if path.is_null() {
        return -14;
    }

    unsafe {
        let mut len = 0;
        while *path.add(len) != 0 {
            len += 1;
            if len > 255 {
                return -14;
            }
        }

        let slice = core::slice::from_raw_parts(path, len);
        let path_str = match core::str::from_utf8(slice) {
            Ok(s) => s,
            Err(_) => return -14,
        };

        if let Some(inode) = crate::kernel::ramfs::find_file(path_str) {
            if let Some((start, end)) = crate::kernel::ramfs::read_file(inode.inode_num) {
                let data_ptr = crate::kernel::ramfs::RAMFS_INSTANCE.data.as_ptr();
                let file_size = (end - start) as usize;

                if file_size >= 64 {
                    let magic = core::ptr::read_unaligned(data_ptr.add(start) as *const u32);
                    if magic == 0x464C457F {
                        crate::kernel::io::early_print("[EXEC] Found ELF64: ");
                        crate::kernel::io::early_print(path_str);
                        crate::kernel::io::early_print("\n");

                        // Parse ELF header
                        let ehdr = &*(data_ptr.add(start) as *const crate::kernel::elf::ElfHeader);

                        if !ehdr.is_valid() {
                            crate::kernel::io::early_print("[EXEC] Invalid ELF header\n");
                            return -8;
                        }

                        let entry = ehdr.e_entry as usize;
                        crate::kernel::io::early_print("[EXEC] Entry point: ");
                        crate::kernel::io::early_print_hex(entry);
                        crate::kernel::io::early_print("\n");

                        // Load PT_LOAD segments
                        let phdrs = ehdr.get_program_headers(core::slice::from_raw_parts(
                            data_ptr.add(start),
                            file_size,
                        ));

                        for phdr in phdrs {
                            if phdr.p_type == crate::kernel::elf::PT_LOAD {
                                let vaddr = phdr.p_vaddr as usize;
                                let filesz = phdr.p_filesz as usize;
                                let memsz = phdr.p_memsz as usize;
                                let offset = phdr.p_offset as usize;

                                if filesz > 0 && vaddr >= 0x400000 && vaddr < 0x80000000 {
                                    let src = data_ptr.add(start + offset);
                                    let dst = vaddr as *mut u8;

                                    // Copy segment data
                                    core::ptr::copy_nonoverlapping(src, dst, filesz);

                                    // Zero bss
                                    if memsz > filesz {
                                        core::ptr::write_bytes(dst.add(filesz), 0, memsz - filesz);
                                    }

                                    crate::kernel::io::early_print("[EXEC] Loaded segment: vaddr=");
                                    crate::kernel::io::early_print_hex(vaddr);
                                    crate::kernel::io::early_print(" size=");
                                    crate::kernel::io::early_print_hex(memsz);
                                    crate::kernel::io::early_print("\n");
                                }
                            }
                        }

                        // Set up user page tables and enter user mode
                        let stack_top = 0x7FFF_E000;
                        let cr3 = crate::kernel::user::setup_user_page_tables(entry, stack_top);
                        crate::kernel::io::early_print("[EXEC] User CR3: ");
                        crate::kernel::io::early_print_hex(cr3);
                        crate::kernel::io::early_print("\n");
                        
                        crate::kernel::io::early_print("[EXEC] Entering user mode...\n");
                        crate::arch::context::enter_user_mode(entry, stack_top, cr3);
                    }
                }
            }
        }
    }
    return -14;
}




/// POSIX sigaction struct (simplified)
#[repr(C)]
pub struct SigAction {
    pub sa_handler: usize,   // SIG_DFL=0, SIG_IGN=1, or user handler address
    pub sa_mask: u32,        // signals to block during handler
    pub sa_flags: u32,       // flags (SA_RESTART, etc.)
}

impl SigAction {
    pub const fn new() -> Self {
        SigAction {
            sa_handler: 0,  // SIG_DFL
            sa_mask: 0,
            sa_flags: 0,
        }
    }
}

pub fn do_kill(pid: u32, sig: i32) -> isize {
    use crate::kernel::process;
    if sig < 0 || sig >= 32 {
        return EINVAL;
    }
    if process::get_process(pid).is_none() {
        return -3; // ESRCH
    }
    if sig == 0 {
        // Signal 0 is a pid-existence check
        return 0;
    }
    // Use notification queue to deliver the signal
    let notification = crate::kernel::ipc::CapNotification::new(
        crate::kernel::ipc::NotifyType::Custom(0x50), // Signal notification type
        0, // source_pid (kernel)
        0, // source_namespace
        0, // capability_id (not used for signals)
        sig as usize,
    );
    crate::kernel::ipc::send_notification(pid, notification);
    // Also apply via kill_process for immediate default action
    if process::kill_process(pid, sig) {
        0
    } else {
        -3
    }
}

pub fn do_sigaction(sig: usize, act: *const SigAction, oldact: *mut SigAction) -> isize {
    if sig == 0 || sig >= crate::kernel::process::SIG_HANDLER_COUNT {
        return EINVAL;
    }
    // SIGKILL and SIGSTOP cannot be caught or ignored
    if sig == 9 || sig == 19 {
        return EINVAL;
    }
    let current_pid = crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::SeqCst);
    if let Some(p) = crate::kernel::process::get_process_mut(current_pid) {
        if !oldact.is_null() {
            unsafe {
                (*oldact).sa_handler = p.signal_handlers[sig].handler;
                (*oldact).sa_mask = p.signal_handlers[sig].mask;
                (*oldact).sa_flags = p.signal_handlers[sig].flags;
            }
        }
        if !act.is_null() {
            unsafe {
                p.signal_handlers[sig].handler = (*act).sa_handler;
                p.signal_handlers[sig].mask = (*act).sa_mask;
                p.signal_handlers[sig].flags = (*act).sa_flags;
            }
        }
        0
    } else {
        -3 // ESRCH
    }
}

pub fn do_sigprocmask(how: isize, set: *const u32, oldset: *mut u32) -> isize {
    let current_pid = crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::SeqCst);
    if let Some(p) = crate::kernel::process::get_process_mut(current_pid) {
        unsafe {
            if !oldset.is_null() {
                *oldset = p.signal_mask;
            }
            if !set.is_null() {
                let new_set = *set;
                match how {
                    0 => {
                        // SIG_BLOCK
                        p.signal_mask |= new_set;
                    }
                    1 => {
                        // SIG_UNBLOCK
                        p.signal_mask &= !new_set;
                    }
                    2 => {
                        // SIG_SETMASK
                        p.signal_mask = new_set;
                    }
                    _ => return EINVAL,
                }
                // SIGKILL and SIGSTOP cannot be masked
                p.signal_mask &= !crate::kernel::process::sig_bit(9);
                p.signal_mask &= !crate::kernel::process::sig_bit(19);
            }
        }
        0
    } else {
        -3
    }
}

/// Restore context after signal handler returns.
/// Stores the saved RIP/RSP from the Process struct into globals;
/// the next call to signal_check_frame (from syscall_entry asm) will
/// apply them to the register save area.
pub fn do_sigreturn() -> isize {
    let current_pid = crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::SeqCst);
    if let Some(p) = crate::kernel::process::get_process_mut(current_pid) {
        unsafe {
            SIGRETURN_PENDING_RIP = p.signal_frame_rip;
            SIGRETURN_PENDING_RSP = p.signal_frame_rsp;
        }
        0
    } else {
        -3
    }
}

pub fn do_exit(code: i32) -> ! {
    unsafe {
        crate::kernel::io::early_print("Exit: ");
        crate::kernel::io::early_print(u64_to_str(code as u32 as u64));
        crate::kernel::io::early_print("\n");
    }
    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}

pub const EINVAL: isize = -22;
pub const EBADF: isize = -9;

#[no_mangle]
pub extern "C" fn syscall_handler(
    syscall_num: usize,
    arg1: usize,
    arg2: usize,
    arg3: usize,
) -> isize {
    match syscall_num {
        SYS_EXIT => do_exit(arg1 as i32),
        SYS_READ => do_read(arg1, arg2 as *mut u8, arg3),
        SYS_WRITE => do_write(arg1, arg2 as *const u8, arg3),
        SYS_OPEN => do_open(arg1 as *const u8, arg2 as u32, arg3 as u32),
        SYS_CLOSE => do_close(arg1),
        SYS_CREAT => do_open(arg1 as *const u8, O_CREAT | O_WRONLY | O_TRUNC, arg2 as u32),
        SYS_MKDIR => do_mkdir(arg1 as *const u8, arg2 as u32),
        SYS_LSEEK => do_lseek(arg1, arg2 as i64, arg3 as u32),
        SYS_FSTAT => do_fstat(arg1, arg2 as *mut Stat),
        SYS_STAT => do_stat(arg1 as *const u8, arg2 as *mut Stat),
        SYS_BRK => do_brk(arg1),
        SYS_GETPID => do_getpid() as isize,
        SYS_GETUID => do_getuid() as isize,
        SYS_GETGID => do_getgid() as isize,
        SYS_GETEUID => do_geteuid() as isize,
        SYS_GETEGID => do_getegid() as isize,
        SYS_GETPPID => do_getppid() as isize,
        SYS_GETCWD => do_getcwd(arg1 as *mut u8, arg2),
        SYS_SYSINFO => do_sysinfo(arg1 as *mut Sysinfo),
        SYS_TIMES => do_times(arg1 as *mut u64),
        SYS_CLOCK_GETTIME => do_clock_gettime(arg1, arg2 as *mut Timespec),
        SYS_NANOSLEEP => do_nanosleep(arg1 as *const Timespec, arg2 as *mut Timespec),
        SYS_DUP => do_dup(arg1),
        SYS_DUP2 => do_dup2(arg1, arg2),
        SYS_FORK => do_clone(0, 0, 0, 0),
        SYS_KILL => do_kill(arg1 as u32, arg2 as i32),
        SYS_SIGACTION => do_sigaction(arg1, arg2 as *const SigAction, arg3 as *mut SigAction),
        SYS_SIGPROCMASK => do_sigprocmask(arg1 as isize, arg2 as *const u32, arg3 as *mut u32),
        SYS_SIGRETURN => do_sigreturn(),
        SYS_EXECVE => do_execve(
            arg1 as *const u8,
            arg2 as *const *const u8,
            arg3 as *const *const u8,
        ),
        SYS_MMAP_TIER => {
            let req = arg1 as *const MmapTierRequest;
            do_mmap_tier(req) as isize
        },
        // -- AI batch syscalls (Phase 3) ------------------------------------
        SYS_AI_BATCH_START => {
            crate::kernel::syscall_ai::do_ai_batch_start(
                arg1 as u64,  // model_id
                arg2,          // batch_size
                arg3,          // input_length
            ) as isize
        },
        SYS_AI_BATCH_END => {
            crate::kernel::syscall_ai::do_ai_batch_end(arg1 as u64) as isize
        },
        SYS_AI_KVCACHE_RESERVE => {
            crate::kernel::syscall_ai::do_ai_kvcache_reserve(
                arg1 as u64,  // batch_handle
                arg2,          // max_tokens
            ) as isize
        },
        SYS_AI_INFERENCE_STEP => {
            crate::kernel::syscall_ai::do_ai_inference_step(
                arg1 as u64,  // batch_handle
                arg2 as u64,  // token_data
                arg3,          // token_len
            ) as isize
        },
        _ => {
            unsafe {
                crate::kernel::io::early_print("Unknown syscall\n");
            }
            EINVAL
        }
    }
}

pub fn init() {
    use crate::kernel::io::early_print;
    unsafe {
        for i in 0..MAX_OPEN_FILES {
            OPEN_FILES[i] = None;
        }
        OPEN_FILES[0] = Some(FileDescriptor {
            flags: O_RDONLY,
            offset: 0,
            inode: 0,
            is_tty: true,
        });
        OPEN_FILES[1] = Some(FileDescriptor {
            flags: O_WRONLY,
            offset: 0,
            inode: 0,
            is_tty: true,
        });
        OPEN_FILES[2] = Some(FileDescriptor {
            flags: O_WRONLY,
            offset: 0,
            inode: 0,
            is_tty: true,
        });
    }
    early_print("[OK] Syscall handler initialized\n");
}
