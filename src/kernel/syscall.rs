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
pub const SYS_GETPGID: usize = 66;
pub const SYS_GETPGRP: usize = 65;
pub const SYS_SETSID: usize = 112;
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

// ---------------------------------------------------------------------------
// ANKH extension syscalls — networking, process, AI, serial
// ---------------------------------------------------------------------------

// Network syscalls (300+)
pub const SYS_NET_RECV: usize = 300;      // recv raw packet
pub const SYS_NET_SEND: usize = 301;      // send raw packet
pub const SYS_NET_GET_IP: usize = 302;    // get interface IP
pub const SYS_NET_GET_MAC: usize = 303;   // get interface MAC
pub const SYS_NET_PING: usize = 304;      // ICMP echo request
pub const SYS_NET_TCP_SRV: usize = 305;   // start TCP echo server
pub const SYS_NET_UDP_SRV: usize = 306;   // start UDP echo server
pub const SYS_NET_TCP_RECV: usize = 307;  // TCP recv
pub const SYS_NET_UDP_RECV: usize = 308;  // UDP recv
pub const SYS_NET_TCP_SEND: usize = 309;  // TCP send (client test)
pub const SYS_NET_UDP_SEND: usize = 310;  // UDP send (client test)
pub const SYS_NET_POLL: usize = 311;      // process network packets
pub const SYS_NET_IFDOWN: usize = 312;    // shut down NIC
pub const SYS_NET_IFINIT: usize = 313;    // check NIC initialized
pub const SYS_NET_TICK: usize = 314;      // echo server tick

// Process syscalls (320+)
pub const SYS_PS: usize = 320;            // list processes

// Time syscalls (330+)
pub const SYS_GET_UPTIME_MS: usize = 330; // get uptime in ms
pub const SYS_SLEEP_MS: usize = 331;      // sleep for N ms
pub const SYS_SCHED_YIELD: usize = 332;   // yield to scheduler
pub const SYS_CHECK_PREEMPT: usize = 333; // check preemption flag

// AI syscalls (340+)
pub const SYS_NEURAL_STATS: usize = 340;  // neural memory scheduler stats
pub const SYS_VEC_STORE: usize = 341;     // store vector
pub const SYS_VEC_SEARCH: usize = 342;    // search vectors
pub const SYS_VEC_STATS: usize = 343;     // vector store stats
pub const SYS_VEC_DELETE: usize = 344;    // delete vector
pub const SYS_AI_SEC_EVAL: usize = 345;   // evaluate capability request
pub const SYS_AI_SEC_TOTALS: usize = 346; // get security engine totals

// Console syscalls (350+)
pub const SYS_VGA_CLEAR: usize = 350;     // clear VGA screen

// Intent syscalls (360+)
pub const SYS_INTENT_PARSE: usize = 360;  // parse intent string
pub const SYS_INTENT_EXEC: usize = 361;   // parse + resolve + return steps
pub const SYS_INTENT_STATS: usize = 362;  // intent engine statistics

// Performance counters (370+)
pub const SYS_PERF_COUNTERS: usize = 370; // read performance counters

/// Validate that a pointer is in userspace range (not kernel memory).
/// Userspace: 0x8000000..0xFFFF800000000000
/// All processes including init (PID 1) are validated — no bypass.
///
/// # SMAP invariant
///
/// This function must only be called when supervisor-mode access to user pages
/// is intentional (i.e., within a STAC window or through copy_from_user/
/// copy_to_user). Currently the kernel uses a global STAC at syscall_entry
/// that remains active for the entire syscall duration — per-access wrapping
/// is a future refactoring goal tracked by AC-cleanup.
#[inline]
pub(crate) fn validate_user_ptr(ptr: *const u8, len: usize) -> bool {
    // Safety: when SMAP is active, accessing user pages with AC=0 faults.
    // The global STAC at syscall_entry prevents this during normal operation.
    // Uncomment below once per-access STAC/CLAC wrapping is in place:
    // #[cfg(debug_assertions)]
    // crate::arch::context::assert_ac_cleared();
    let addr = ptr as usize;
    if addr == 0 { return false; }
    // All processes must use userspace pointers — no PID bypass
    if addr < 0x8000000 || addr >= 0xFFFF_8000_0000_0000 { return false; }
    if addr.checked_add(len).is_none() { return false; }
    let end = addr + len;
    if end >= 0xFFFF_8000_0000_0000 { return false; }
    true
}

#[inline]
pub(crate) fn validate_user_ptr_mut(ptr: *mut u8, len: usize) -> bool {
    validate_user_ptr(ptr as *const u8, len)
}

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
    // D5: Validate request pointer is in user space
    if !validate_user_ptr(request as *const u8, core::mem::size_of::<MmapTierRequest>()) {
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
/// Stub for SYS_MMAP — returns ENOMEM until VMA tracking is implemented.
/// Must NOT return kernel heap pointers (security: kernel memory leak).
pub fn do_mmap(_addr_hint: usize, _length: usize) -> isize {
    -1
}

/// Stub for SYS_MUNMAP — ensures address is valid user space (E6).
pub fn do_munmap(addr: usize, _length: usize) -> isize {
    // Validation already done in dispatch; this stub just returns success
    // since we don't track VMA regions yet.
    0
}

pub fn do_gpu_get_stats(result: *mut crate::kernel::gpu_cmd::GpuStats) -> isize {
    if result.is_null() {
        return EINVAL;
    }
    // D6: Validate output pointer is in user space
    if !validate_user_ptr_mut(
        result as *mut u8,
        core::mem::size_of::<crate::kernel::gpu_cmd::GpuStats>(),
    ) {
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
///
/// # Safety
///
/// All three exec globals are written atomically (via `store(_, Release)`)
/// in `do_execve()` and read with `load(Acquire)` in the trampoline.
/// No locking is required because they form a single-producer / single-consumer
/// handoff: only one task can be in `do_execve()` at a time. However, on SMP
/// systems any additional reader must hold `SCHEDULER_LOCK` for correct ordering.
pub static mut SHOULD_EXEC_USER: bool = false;
pub static mut EXEC_ENTRY_POINT: usize = 0;
pub static mut EXEC_STACK_TOP: usize = 0;

/// Fork kernel stack pool — 4 pre-allocated 16 KiB stacks
///
/// # Safety
///
/// Access to pool entries and their usage flags must be serialized.
/// Forking interrupts must be disabled (`IrqGuard`) around pool access
/// to prevent concurrent allocation from interrupt context.
pub static mut FORK_KSTACK_POOL: [[u8; 0x4000]; 4] = [[0u8; 0x4000]; 4];
pub static mut FORK_KSTACK_USED: [bool; 4] = [false, false, false, false];

#[derive(Debug, Clone, Copy)]
pub struct FileDescriptor {
    pub flags: u32,
    pub offset: u64,
    pub inode: u32,
    pub is_tty: bool,
    pub is_pipe: bool,
}

impl FileDescriptor {
    pub const fn new() -> Self {
        FileDescriptor {
            flags: O_RDONLY,
            offset: 0,
            inode: 0,
            is_tty: false,
            is_pipe: false,
        }
    }
}

/// Global file descriptor table.
///
/// # Limitations
///
/// This is a **global** array shared across all processes with PID <= 1
/// (kernel and init). There is no per-process FD isolation — any code
/// that accesses `OPEN_FILES` sees the same table regardless of process.
/// For PID > 1, the `per_process_*` FD accessors use the per-process
/// `fd_table` inside `Process`, which provides proper isolation.
///
/// A full fix would make OPEN_FILES per-process for all PIDs, including
/// init. For now, this design is acceptable for a hobby kernel.
///
/// # Safety
///
/// All access must be inside a critical section (`IrqGuard` on UP,
/// `SCHEDULER_LOCK` on SMP) to prevent data races.
pub static mut OPEN_FILES: [Option<FileDescriptor>; MAX_OPEN_FILES] = {
    let mut arr = [Option::<FileDescriptor>::None; MAX_OPEN_FILES];
    arr
};

/// Per-process FD accessors. When a user process is running (PID > 1),
/// these use the process's own fd_table. For the init process (PID <= 1),
/// they fall back to the global OPEN_FILES.
pub fn per_process_alloc_fd() -> Option<usize> {
    let pid = crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::SeqCst);
    if pid > 1 {
        if let Some(p) = crate::kernel::process::get_process_mut(pid) {
            let desc = crate::kernel::fd_table::FileDesc {
                inode: 0, offset: 0, flags: 0, is_tty: false, is_pipe: false,
                pipe_read: 0, pipe_write: 0,
            };
            return p.fd_table.alloc(desc).map(|fd| fd);
        }
    }
    alloc_fd()
}

pub fn per_process_get_fd(fd: usize) -> Option<FileDescriptor> {
    let pid = crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::SeqCst);
    if pid > 1 {
        if let Some(p) = crate::kernel::process::get_process(pid) {
            if let Some(fdesc) = p.fd_table.get(fd) {
                return Some(FileDescriptor {
                    flags: fdesc.flags,
                    offset: fdesc.offset,
                    inode: fdesc.inode,
                    is_tty: fdesc.is_tty,
                    is_pipe: fdesc.is_pipe,
                });
            }
            return None;
        }
    }
    get_fd(fd)
}

pub fn per_process_set_fd(fd: usize, file: FileDescriptor) {
    let pid = crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::SeqCst);
    if pid > 1 {
        if let Some(p) = crate::kernel::process::get_process_mut(pid) {
            if fd < crate::kernel::fd_table::MAX_FDS {
                let fdesc = crate::kernel::fd_table::FileDesc {
                    inode: file.inode,
                    offset: file.offset,
                    flags: file.flags,
                    is_tty: file.is_tty,
                    is_pipe: file.is_pipe,
                    pipe_read: 0,
                    pipe_write: 0,
                };
                // Direct assignment — do NOT use close()+alloc() here because
                // that would lose the specified fd by allocating at the first
                // free slot instead of at `fd`.
                p.fd_table.fds[fd] = Some(fdesc);
            }
            return;
        }
    }
    set_fd(fd, file);
}

pub fn per_process_close_fd(fd: usize) {
    let pid = crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::SeqCst);
    if pid > 1 {
        if let Some(p) = crate::kernel::process::get_process_mut(pid) {
            p.fd_table.close(fd);
            return;
        }
    }
    close_fd(fd);
}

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
    // D6: Validate user pointer before dereference
    if !validate_user_ptr(path, 1) {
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
            if let Some(fd) = per_process_alloc_fd() {
                per_process_set_fd(
                    fd,
                    FileDescriptor {
                        flags,
                        offset: 0,
                        inode,
                        is_tty: false,
                        is_pipe: false,
                    },
                );
                return fd as isize;
            }
            return -24;
        }

        if flags & O_CREAT != 0 {
            if let Some(inum) = crate::kernel::vfs::VFS_INSTANCE.create(path_str, b"") {
                if let Some(fd) = per_process_alloc_fd() {
                    per_process_set_fd(
                        fd,
                        FileDescriptor {
                            flags,
                            offset: 0,
                            inode: inum,
                            is_tty: false,
                            is_pipe: false,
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
    // D6: Validate user buffer before any read operation
    if count > 0 && !validate_user_ptr_mut(buf, count) {
        return -14;
    }
    if fd >= MAX_OPEN_FILES {
        // Fallback: direct serial I/O for bootstrap (no fd table yet)
        if fd == 0 {
            return crate::kernel::io::serial_read_buf(buf, count);
        }
        return -9;
    }

    let file = match get_fd(fd) {
        Some(f) => f,
        None => {
            // Fallback: direct serial for stdin/stdout
            if fd == 0 {
                return crate::kernel::io::serial_read_buf(buf, count);
            }
            return -9;
        }
    };

    if file.is_tty {
        return crate::kernel::io::serial_read_buf(buf, count);
    }

    // Pipe FD: redirect to pipe read
    if file.is_pipe {
        let buffer = unsafe { core::slice::from_raw_parts_mut(buf, count) };
        return match crate::kernel::ipc::read_pipe(file.inode as usize, buffer) {
            Some(n) => n as isize,
            None => -5, // EIO
        };
    }

    unsafe {
        if let Some((start, end)) = crate::kernel::vfs::VFS_INSTANCE.read(file.inode) {
            let file_size = (end - start) as u64;
            let offset = file.offset.min(file_size);
            let remaining = (file_size - offset) as usize;
            let to_read = count.min(remaining);

            if to_read > 0 {
                let data = crate::kernel::vfs::VFS_INSTANCE.data_ptr(file.inode);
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
    // D6: Validate user buffer before any write operation
    if count > 0 && !validate_user_ptr(buf, count) {
        return -14;
    }
    if fd >= MAX_OPEN_FILES {
        // Fallback: direct serial/VGA for bootstrap
        if fd == 1 || fd == 2 {
            unsafe {
                let slice = core::slice::from_raw_parts(buf, count);
                if let Ok(s) = core::str::from_utf8(slice) {
                    crate::kernel::io::early_print(s);
                }
            }
            return count as isize;
        }
        return -9;
    }

    let mut file = match get_fd(fd) {
        Some(f) => f,
        None => {
            // Fallback: direct serial/VGA for bootstrap
            if fd == 1 || fd == 2 {
                unsafe {
                    let slice = core::slice::from_raw_parts(buf, count);
                    if let Ok(s) = core::str::from_utf8(slice) {
                        crate::kernel::io::early_print(s);
                    }
                }
                return count as isize;
            }
            return -9;
        }
    };

    if fd == 1 || fd == 2 || file.is_tty {
        unsafe {
            let slice = core::slice::from_raw_parts(buf, count);
            if let Ok(s) = core::str::from_utf8(slice) {
                crate::arch::vga::print(s);
                // Also output to serial for -nographic mode
                crate::kernel::io::early_print(s);
            }
        }
        return count as isize;
    }

    // Pipe FD: redirect to pipe write; deliver SIGPIPE if reader is closed
    if file.is_pipe {
        // Check if pipe has readers before writing
        let pipe_has_readers = unsafe {
            let pipes = crate::kernel::ipc::PIPES.assume_init_ref();
            if let Some(Some(p)) = pipes.get(file.inode as usize) {
                p.readers.load(core::sync::atomic::Ordering::Acquire) > 0
            } else {
                false
            }
        };
        if !pipe_has_readers {
            // Deliver SIGPIPE to current process
            let current_pid =
                crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::SeqCst);
            if let Some(p) = crate::kernel::process::get_process_mut(current_pid) {
                p.pending_signals |= crate::kernel::process::sig_bit(crate::kernel::ipc::SIGPIPE);
            }
            return EPIPE;
        }
        let slice = unsafe { core::slice::from_raw_parts(buf, count) };
        return match crate::kernel::ipc::write_pipe(file.inode as usize, slice) {
            Some(n) => n as isize,
            None => -5,
        };
    }

    if file.flags & O_APPEND != 0 {
        if let Some((_start, end)) = unsafe {
            crate::kernel::vfs::VFS_INSTANCE.read(file.inode)
        } {
            file.offset = end as u64;
            set_fd(fd, file);
        }
    }

    unsafe {
        let slice = core::slice::from_raw_parts(buf, count);
        if crate::kernel::vfs::VFS_INSTANCE.write(file.inode, slice) {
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
        if let Some((start, end)) = crate::kernel::vfs::VFS_INSTANCE.read(file.inode) {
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
    if let Some(file) = get_fd(fd) {
        if file.is_pipe {
            let pipe_id = file.inode as usize;
            unsafe {
                let pipes = crate::kernel::ipc::PIPES.assume_init_ref();
                if let Some(Some(p)) = pipes.get(pipe_id) {
                    if file.flags & 1 == 1 { // O_WRONLY
                        p.writers.fetch_sub(1, core::sync::atomic::Ordering::Release);
                    } else {
                        p.readers.fetch_sub(1, core::sync::atomic::Ordering::Release);
                    }
                }
            }
        }
    }
    close_fd(fd);
    0
}

pub fn do_getcwd(buf: *mut u8, size: usize) -> isize {
    if buf.is_null() || size == 0 {
        return -22;
    }
    if !validate_user_ptr_mut(buf, size) { return -14; }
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

pub fn do_unlink(path: *const u8) -> isize {
    if path.is_null() { return -14; }
    if !validate_user_ptr(path, 1) { return -14; }
    unsafe {
        let mut len = 0;
        while *path.add(len) != 0 {
            len += 1;
            if len > 255 { return -14; }
        }
        let slice = core::slice::from_raw_parts(path, len);
        let path_str = match core::str::from_utf8(slice) {
            Ok(s) => s,
            Err(_) => return -14,
        };
        if crate::kernel::vfs::VFS_INSTANCE.unlink(path_str) {
            return 0;
        }
    }
    -2
}

pub fn do_rmdir(path: *const u8) -> isize {
    if path.is_null() { return -14; }
    if !validate_user_ptr(path, 1) { return -14; }
    unsafe {
        let mut len = 0;
        while *path.add(len) != 0 {
            len += 1;
            if len > 255 { return -14; }
        }
        let slice = core::slice::from_raw_parts(path, len);
        let path_str = match core::str::from_utf8(slice) {
            Ok(s) => s,
            Err(_) => return -14,
        };
        if crate::kernel::vfs::VFS_INSTANCE.rmdir(path_str) {
            return 0;
        }
    }
    -2
}

pub fn do_mkdir(path: *const u8, _mode: u32) -> isize {
    if path.is_null() {
        return -14;
    }
    // D6: Validate user pointer before dereference
    if !validate_user_ptr(path, 1) {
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
        if crate::kernel::vfs::VFS_INSTANCE.mkdir(path_str).is_some() {
            return 0;
        }
    }
    -17
}

pub fn do_stat(path: *const u8, stat_buf: *mut Stat) -> isize {
    if path.is_null() || stat_buf.is_null() {
        return -14;
    }
    // D6: Validate user pointers before dereference
    if !validate_user_ptr(path, 1)
        || !validate_user_ptr_mut(stat_buf as *mut u8, core::mem::size_of::<Stat>())
    {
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
        if let Some(inode) = crate::kernel::vfs::VFS_INSTANCE.stat(path_str) {
            (*stat_buf).st_ino = inode.inode_num as u64;
            (*stat_buf).st_size = inode.size as i64;
            (*stat_buf).st_mode = match inode.file_type {
                crate::kernel::vfs::FileType::Directory => 0o040755,
                _ => 0o100644,
            };
            return 0;
        }
    }
    -2
}

pub fn do_fstat(fd: usize, stat_buf: *mut Stat) -> isize {
    if stat_buf.is_null() {
        return -14;
    }
    // D6: Validate user buffer before dereference
    if !validate_user_ptr_mut(stat_buf as *mut u8, core::mem::size_of::<Stat>()) {
        return -14;
    }
    if fd >= MAX_OPEN_FILES {
        return -9;
    }
    let file = match get_fd(fd) {
        Some(f) => f,
        None => return -9,
    };
    unsafe {
        if let Some((start, end)) = crate::kernel::vfs::VFS_INSTANCE.read(file.inode) {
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
    crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::SeqCst) as usize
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
    let pid = crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::SeqCst);
    if let Some(p) = crate::kernel::process::get_process(pid) {
        p.ppid as usize
    } else {
        0
    }
}
pub fn do_sysinfo(info: *mut Sysinfo) -> isize {
    if info.is_null() {
        return -14;
    }
    // Validate user-space pointer before dereference
    if !validate_user_ptr_mut(info as *mut u8, core::mem::size_of::<Sysinfo>()) {
        return EINVAL;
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
        if !validate_user_ptr_mut(buf as *mut u8, core::mem::size_of::<u64>()) { return -14; }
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
    if !validate_user_ptr_mut(timespec as *mut u8, core::mem::size_of::<Timespec>()) { return -14; }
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
    if !validate_user_ptr(req as *const u8, core::mem::size_of::<Timespec>()) { return -14; }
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

/// Create a pipe.
/// Returns 0 on success with `arg1` and `arg2` pointing to the read and write FDs.
pub fn do_pipe(fds: *mut i32) -> isize {
    if fds.is_null() {
        return EINVAL;
    }
    if !validate_user_ptr_mut(fds as *mut u8, 8) { return EINVAL; }
    if let Some(pipe_id) = crate::kernel::ipc::create_pipe() {
        unsafe {
            let pipes = crate::kernel::ipc::PIPES.assume_init_ref();
            if let Some(Some(p)) = pipes.get(pipe_id) {
                p.readers.fetch_add(1, core::sync::atomic::Ordering::Release);
                p.writers.fetch_add(1, core::sync::atomic::Ordering::Release);
            }
        }

        // Allocate read FD first, register it, then allocate write FD
        let rfd = match alloc_fd() {
            Some(fd) => fd,
            None => return -1,
        };
        set_fd(rfd, FileDescriptor { flags: O_RDONLY, offset: 0, inode: pipe_id as u32, is_tty: false, is_pipe: true });

        let wfd = match alloc_fd() {
            Some(fd) => fd,
            None => {
                close_fd(rfd);
                return -1;
            }
        };
        set_fd(wfd, FileDescriptor { flags: O_WRONLY, offset: 0, inode: pipe_id as u32, is_tty: false, is_pipe: true });

        unsafe {
            fds.write(rfd as i32);
            fds.add(1).write(wfd as i32);
        }
        return 0;
    }
    -1
}

pub fn do_clone(_flags: usize, _stack: usize, _parent_tid: usize, _new_tls: usize) -> isize {
    // Legacy clone stub — use do_fork for actual fork semantics
    do_fork()
}

/// Fork: duplicate the calling process.
///
/// The parent is inside `syscall_handler` when this is called.  The kernel
/// stack holds the 15-register frame pushed by `syscall_entry`.  The child
/// is created with a **context_switch**-compatible frame so that when the
/// scheduler picks it up, `context_switch` restores the child's registers
/// and does `sysretq` back to ring 3 at the same instruction after the
/// fork syscall, with RAX = 0.
pub fn do_fork() -> isize {
    let _irq = crate::kernel::scheduler::IrqGuard::disable();
    unsafe {
        let cur_pid = crate::kernel::process::CURRENT_PID
            .load(core::sync::atomic::Ordering::SeqCst);

        crate::kernel::audit::log_event(crate::kernel::audit::EVT_FORK, cur_pid, b"fork");

        // ── 1. Create child process ──────────────────────────────────
        let child_pid = match crate::kernel::process::create_process("child") {
            Some(p) => p,
            None => return -11, // EAGAIN
        };

        // Wire parent ↔ child relationship
        if let Some(child) = crate::kernel::process::get_process_mut(child_pid) {
            child.ppid = cur_pid;
        }
        if let Some(parent) = crate::kernel::process::get_process_mut(cur_pid) {
            let idx = parent.child_count as usize;
            if idx < 32 {
                parent.children[idx] = child_pid;
                parent.child_count += 1;
            }
            // Copy parent's CWD
            let cwd = parent.cwd;
            if let Some(child) = crate::kernel::process::get_process_mut(child_pid) {
                child.cwd = cwd;
            }
            // Copy parent's capabilities
            let parent_caps = parent.caps;
            if let Some(child) = crate::kernel::process::get_process_mut(child_pid) {
                child.caps = parent_caps;
            }
        }

        // ── 2. Duplicate page tables (CoW) ───────────────────────────
        let parent_cr3 = crate::arch::cpu::cr3() as usize;
        let child_pml4 = match crate::kernel::paging::cow_duplicate_pml4(parent_cr3) {
            Some(p) => p,
            None => return -11,
        };
        if let Some(child) = crate::kernel::process::get_process_mut(child_pid) {
            child.pml4_phys = child_pml4;
        }

        // ── 3. Duplicate fd table ────────────────────────────────────
        if let Some(parent) = crate::kernel::process::get_process(cur_pid) {
            let fd_copy = parent.fd_table;
            if let Some(child) = crate::kernel::process::get_process_mut(child_pid) {
                child.fd_table = fd_copy;
            }
        }

        // ── 4. Read parent's syscall-entry register frame ────────────
        //
        // syscall_entry pushes 15 registers (120 bytes) starting from
        // CURRENT_KSTACK.  Layout (context.rs comment block):
        //
        //   Offset | Register | Purpose
        //   0      | rbp      |
        //   8      | rax      | syscall number
        //   16     | rbx      |
        //   24     | rcx      | = user RIP  (for sysretq)
        //   32     | rdx      |
        //   40     | rsi      |
        //   48     | rdi      |
        //   56     | r8       |
        //   64     | r9       |
        //   72     | r11      | = user RFLAGS (for sysretq)
        //   80     | r12      |
        //   88     | r13      |
        //   96     | r14      |
        //   104    | r15      |
        //   112    | rsp      | user stack pointer
        //
        // Number of registers pushed by syscall_entry (15 regs x 8 bytes = 120 bytes)
        const SYSCTX_FRAME_SIZE: usize = 120;
        let parent_kstack = crate::kernel::scheduler::CURRENT_KSTACK;
        // Guard: only call from ring 3 syscall context, not from kernel shell
        if parent_kstack < 0x100000 {
            crate::kernel::io::early_print("do_fork: not in syscall context (kstack=0)\n");
            return -1; // EPERM
        }
        let parent_frame = (parent_kstack - SYSCTX_FRAME_SIZE) as *const usize;

        let p_rbp  = *parent_frame.add(0);
        let p_rax  = *parent_frame.add(1);
        let p_rbx  = *parent_frame.add(2);
        let p_rcx  = *parent_frame.add(3);   // user RIP
        let p_rdx  = *parent_frame.add(4);
        let p_rsi  = *parent_frame.add(5);
        let p_rdi  = *parent_frame.add(6);
        let p_r8   = *parent_frame.add(7);
        let p_r9   = *parent_frame.add(8);
        let p_r11  = *parent_frame.add(9);   // user RFLAGS
        let p_r12  = *parent_frame.add(10);
        let p_r13  = *parent_frame.add(11);
        let p_r14  = *parent_frame.add(12);
        let p_r15  = *parent_frame.add(13);
        let _p_ursp = *parent_frame.add(14);  // user RSP (unused here)

        // ── 5. Allocate child kernel stack from module-level pool ────
        let mut child_kstack_top = 0usize;
        for i in 0..4 {
            if !FORK_KSTACK_USED[i] {
                FORK_KSTACK_USED[i] = true;
                child_kstack_top = FORK_KSTACK_POOL[i].as_mut_ptr() as usize + 0x4000;
                break;
            }
        }
        if child_kstack_top == 0 {
            return -11; // all fork stacks in use
        }

        // ── 6. Build a context_switch-compatible frame ────────────────
        //
        // context_switch pushes:  rbp, rax, rbx, rcx, rdx, rdi, rsi,
        //                         r8, r9, r10, r11, r12, r13, r14, r15
        // and pops in reverse:    r15, r14, r13, r12, r11, r10, r9, r8,
        //                         rsi, rdi, rdx, rcx, rbx, rax, rbp
        //
        // Stack layout after pushes (low → high):
        //   [0]   r15      [48]  r9       [96]  rbx
        //   [8]   r14      [56]  r8       [104] rax
        //   [16]  r13      [64]  rsi      [112] rbp
        //   [24]  r12      [72]  rdi
        //   [32]  r11      [80]  rdx
        //   [40]  r10      [88]  rcx
        //
        // After pops, sysretq uses RCX for RIP and R11 for RFLAGS.
        //
        let child_frame_base = child_kstack_top - 128;
        let child_frame = child_frame_base as *mut usize;

        child_frame.add(0).write(p_r15);           // r15 (first popped)
        child_frame.add(1).write(p_r14);           // r14
        child_frame.add(2).write(p_r13);           // r13
        child_frame.add(3).write(p_r12);           // r12
        child_frame.add(4).write(p_r11);           // r11 = user RFLAGS
        child_frame.add(5).write(0);               // r10 (scratch, zeroed)
        child_frame.add(6).write(p_r9);            // r9
        child_frame.add(7).write(p_r8);            // r8
        child_frame.add(8).write(p_rsi);           // rsi
        child_frame.add(9).write(p_rdi);           // rdi
        child_frame.add(10).write(p_rdx);          // rdx
        child_frame.add(11).write(p_rcx);
        child_frame.add(12).write(p_rbx);          // rbx
        child_frame.add(13).write(0);              // rax = 0 (child fork returns 0)
        child_frame.add(14).write(p_rbp);          // rbp
        // 16th entry: for user task, context_switch pops rcx again → user RIP for sysretq
        child_frame.add(15).write(p_rcx);          // user RIP for sysretq

        // ── 7. Create child Task ──────────────────────────────────────
        let child_task_id = {
            let mut id = 0usize;
            for i in 0..256usize {
                if unsafe { crate::kernel::scheduler::SCHEDULER.get_task(i).is_none() } {
                    id = i;
                    break;
                }
            }
            id
        };

        let child_ctx = crate::kernel::scheduler::TaskContext {
            rax: 0,
            rbx: 0,
            rcx: 0,
            rdx: 0,
            rsi: 0,
            rdi: 0,
            rbp: 0,
            r8: 0,
            r9: 0,
            r10: 0,
            r11: 0,
            r12: 0,
            r13: 0,
            r14: 0,
            r15: 0,
            rip: crate::arch::context::syscall_entry as *const () as usize,
            rsp: child_frame_base, // context_switch loads RSP from here
            rflags: 0x200,
            fpu_state: [0u8; 512],
        };

        let child_task = crate::kernel::scheduler::Task {
            id: child_task_id,
            state: crate::kernel::scheduler::TaskState::Ready,
            context: child_ctx,
            kernel_stack: child_kstack_top, // TSS RSP0
            user_stack: 0,
            priority: 1,
            is_kernel: false,
            pid: child_pid,
            cr3: child_pml4,
            stack_canary: 0, // Child inherits canary check from parent
        };

        unsafe {
            crate::kernel::scheduler::SCHEDULER.spawn_with_id(child_task_id, child_task);
        }

        // ── 8. Wire child process → task ──────────────────────────────
        if let Some(child) = crate::kernel::process::get_process_mut(child_pid) {
            child.task_id = child_task_id as i32;
        }

        child_pid as isize
    }
}

/// Free a kernel stack that was allocated from the fork pool (D3).
pub fn fork_stack_free(kstack_top: usize) {
    if kstack_top == 0 {
        return;
    }
    for i in 0..4 {
        let pool_base = unsafe { FORK_KSTACK_POOL[i].as_mut_ptr() as usize };
        if kstack_top > pool_base && kstack_top <= pool_base + 0x4000 {
            unsafe { FORK_KSTACK_USED[i] = false; }
            return;
        }
    }
}

pub fn do_execve(path: *const u8, argv: *const *const u8, _envp: *const *const u8) -> isize {
    if path.is_null() {
        return -14;
    }
    // E7: Validate path is in user space
    if !validate_user_ptr(path as *const u8, 1) {
        return EINVAL;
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

        crate::kernel::audit::log_event(
            crate::kernel::audit::EVT_EXEC,
            crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::Relaxed),
            path_str.as_bytes(),
        );

        if let Some(inode) = crate::kernel::vfs::VFS_INSTANCE.stat(path_str) {
            if let Some((start, end)) = crate::kernel::vfs::VFS_INSTANCE.read(inode.inode_num) {
                let data_ptr = crate::kernel::vfs::VFS_INSTANCE.data_ptr(inode.inode_num);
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

                                // Safety: only load to user space (0x800000-0x80000000)
                                // Kernel code/data is at 0x100000-0x800000, heap at 0x400000-0x800000
                                if filesz > 0 && vaddr >= 0x800000 && vaddr < 0x80000000 {
                                    // Additional safety: check segment doesn't overflow past limit
                                    let seg_end = vaddr.checked_add(memsz).unwrap_or(0);
                                    if seg_end > 0x80000000 {
                                        crate::kernel::io::early_print("[EXEC] Segment overflows user space\n");
                                        return -8;
                                    }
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

                        // Spawn user task and wire task_id to process
                        let cur_pid = crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::Relaxed);
                        if let Some(task_id) = crate::kernel::scheduler::SCHEDULER.spawn_user(entry, stack_top, cr3, cur_pid) {
                            if let Some(p) = crate::kernel::process::get_process_mut(cur_pid) {
                                p.task_id = task_id as i32;
                                // exec() resets capabilities — the new program starts
                                // with read/write only, losing inherited CAP_EXEC,
                                // CAP_CREATE, and CAP_ALL.
                                p.caps = crate::kernel::capability::CAP_READ | crate::kernel::capability::CAP_WRITE;
                            }
                        }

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
    let current_pid = crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::SeqCst);
    crate::kernel::audit::log_event(crate::kernel::audit::EVT_KILL, current_pid, &sig.to_le_bytes());
    // C18: A process cannot kill itself
    if current_pid == pid {
        return EACCES;
    }
    let p = match process::get_process(pid) {
        Some(p) => p,
        None => return -3, // ESRCH
    };
    // Don't deliver signals to zombie processes
    if p.state == process::ProcessState::Zombie {
        return -3; // ESRCH — process is dead
    }
    // ANKH uses capability-based identity (no UIDs) — only self-kill is prevented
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
    // Validate user-space pointers before dereference
    if !act.is_null() && !validate_user_ptr(act as *const u8, core::mem::size_of::<SigAction>()) {
        return EINVAL;
    }
    if !oldact.is_null() && !validate_user_ptr_mut(oldact as *mut u8, core::mem::size_of::<SigAction>()) {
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
                let handler = (*act).sa_handler;
                // C17: Reject kernel-space handler addresses.
                // Only SIG_DFL (0), SIG_IGN (1), or valid user-space addresses allowed.
                if handler != 0 && handler != 1 {
                    if handler < 0x8000000 || handler >= 0xFFFF_8000_0000_0000 {
                        return EACCES; // EACCES: kernel address not allowed as handler
                    }
                }
                p.signal_handlers[sig].handler = handler;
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
    // E1: Validate user-space pointers before dereference
    if !set.is_null() && !validate_user_ptr(set as *const u8, core::mem::size_of::<u32>()) {
        return EINVAL;
    }
    if !oldset.is_null() && !validate_user_ptr_mut(oldset as *mut u8, core::mem::size_of::<u32>()) {
        return EINVAL;
    }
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
        // E2: Store restore state in per-process fields (avoids global races)
        p.sigreturn_pending_rip = p.signal_frame_rip;
        p.sigreturn_pending_rsp = p.signal_frame_rsp;
        0
    } else {
        -3
    }
}

pub fn do_exit(code: i32) -> ! {
    let _irq = crate::kernel::scheduler::IrqGuard::disable();
    unsafe {
        let cur_pid = crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::Relaxed);
        crate::kernel::audit::log_event(crate::kernel::audit::EVT_EXIT, cur_pid, &code.to_le_bytes());

        crate::kernel::io::early_print("Exit: ");
        crate::kernel::io::early_print(u64_to_str(code as u32 as u64));
        crate::kernel::io::early_print("\n");
        // Set exit code and zombie state
        if let Some(p) = crate::kernel::process::get_process_mut(cur_pid) {
            p.exit_code = code;
            p.state = crate::kernel::process::ProcessState::Zombie;
        }
        // Reparent children, free page tables, close FDs
        crate::kernel::process::cleanup_process(cur_pid);
        // D3: Free fork kernel stack if it came from the pool
        if let Some(p) = crate::kernel::process::get_process(cur_pid) {
            if p.task_id >= 0 {
                if let Some(task) = crate::kernel::scheduler::SCHEDULER.get_task(p.task_id as usize) {
                    fork_stack_free(task.kernel_stack);
                }
            }
        }
        // Wake parent if it's sleeping
        if let Some(p) = crate::kernel::process::get_process(cur_pid) {
            let ppid = p.ppid;
            if let Some(parent) = crate::kernel::process::get_process(ppid) {
                let parent_task_id = parent.task_id;
                if parent_task_id >= 0 {
                    crate::kernel::scheduler::SCHEDULER.wake_task(parent_task_id as usize);
                }
            }
        }
        crate::kernel::scheduler::SCHEDULER.terminate_current();
        crate::kernel::scheduler::SCHEDULER.yield_now();
    }
    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}

/// waitpid — wait for a child process to exit.
/// arg1 = pid (-1 = any child), arg2 = status ptr, arg3 = options
pub fn do_wait4(pid: isize, status_ptr: *mut i32, _options: usize) -> isize {
    let cur_pid = crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::Relaxed);

    if !status_ptr.is_null() && !validate_user_ptr_mut(status_ptr as *mut u8, core::mem::size_of::<i32>()) {
        return -14; // EFAULT
    }

    // Check if this process has any children at all
    let mut has_children = false;
    unsafe {
        for i in 0..crate::kernel::process::MAX_PROCESSES {
            if let Some(ref p) = crate::kernel::process::PROCESSES[i] {
                if p.ppid == cur_pid && (pid == -1 || p.pid as isize == pid) {
                    has_children = true;
                    break;
                }
            }
        }
    }
    if !has_children {
        return -10; // ECHILD: no children
    }

    let mut attempts = 0;
    loop {
        // Search for zombie children
        unsafe {
            for i in 0..crate::kernel::process::MAX_PROCESSES {
                if let Some(ref p) = crate::kernel::process::PROCESSES[i] {
                    let is_child = p.ppid == cur_pid && (pid == -1 || p.pid as isize == pid);
                    if is_child && p.state == crate::kernel::process::ProcessState::Zombie {
                        let child_pid = p.pid;
                        let exit = p.exit_code;
                        let child_task_id = p.task_id;
                        // Reap: free the process slot
                        crate::kernel::process::PROCESSES[i] = None;
                        // H4: Free the child's kernel stack and reset the task slot
                        if child_task_id >= 0 {
                            crate::kernel::scheduler::SCHEDULER.cleanup_task(child_task_id as usize);
                        }
                        // Write status to caller's buffer
                        if !status_ptr.is_null() {
                            *status_ptr = exit;
                        }
                        return child_pid as isize;
                    }
                }
            }
        }

        attempts += 1;
        if attempts > 1000 {
            return -10; // ECHILD: timeout
        }

        // Block until woken by do_exit
        unsafe {
            crate::kernel::scheduler::SCHEDULER.block_current();
        }
    }
}

pub const EPERM: isize = -1;
pub const EINVAL: isize = -22;
pub const EBADF: isize = -9;
pub const EPIPE: isize = -32;
pub const EACCES: isize = -13;

/// Check if the current process has a required capability.
/// Uses per-process capability bitmask for O(1) check, then
/// validates consistency with the CapTable (for user processes).
#[inline]
fn check_cap(right: u8) -> bool {
    let pid = crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::SeqCst);
    if let Some(process) = crate::kernel::process::get_process(pid) {
        // Fast path: bitmask check
        if process.caps & right == 0 {
            return false;
        }
        // Kernel processes (PID ≤ 1) bypass CapTable verification —
        // they have full trust and their caps are allocated during init.
        if pid <= 1 {
            return true;
        }
        // Secondary validation: verify the capability exists in the CapTable.
        // This catches cases where the bitmask is stale (e.g. capability was
        // revoked from the table but the process still has the bit set).
        return crate::kernel::capability::validate_cap_for_process(pid, right);
    }
    false
}

/// Enforce capability check for a syscall. Returns true if the current
/// process holds the required right (or is PID ≤ 1 — kernel/init bypass).
/// Returns false and logs the denial when the check fails.
fn enforce_cap(syscall_num: usize) -> bool {
    use crate::kernel::capability::*;
    // Map each syscall number to the required capability right.
    // Read-only / informational syscalls need no capability.
    let need = match syscall_num {
        // ── No capability required (info / read-only) ──────────────────
        SYS_GETPID | SYS_GETUID | SYS_GETGID | SYS_GETEUID
        | SYS_GETEGID | SYS_GETPPID | SYS_GETTID
        | SYS_TIMES | SYS_SYSINFO | SYS_UNAME | SYS_TIME
        | SYS_CLOCK_GETTIME
        | SYS_GET_UPTIME_MS | SYS_SLEEP_MS | SYS_SCHED_YIELD
        | SYS_CHECK_PREEMPT | SYS_CHDIR | SYS_GETPGRP | SYS_GETPGID
        | SYS_PERF_COUNTERS => {
            return true;
        }
        // ── File / I/O: CAP_READ or CAP_WRITE ─────────────────────────
        SYS_READ  | SYS_STAT  | SYS_FSTAT | SYS_LSEEK
        | SYS_GETCWD => CAP_READ,
        SYS_WRITE | SYS_OPEN | SYS_CLOSE | SYS_CREAT | SYS_DUP | SYS_DUP2
        | SYS_IOCTL | SYS_FCNTL | SYS_CHMOD | SYS_VGA_CLEAR
        | SYS_MKDIR | SYS_UNLINK | SYS_RMDIR => CAP_WRITE,
        // ── Pipe: CAP_WRITE (creates a communication channel) ─────────
        SYS_PIPE => CAP_WRITE,
        // ── Execution: CAP_EXEC ───────────────────────────────────────
        SYS_EXECVE => CAP_EXEC,
        // ── Process control: CAP_CREATE ───────────────────────────────
        SYS_FORK | SYS_CLONE | SYS_EXIT | SYS_KILL | SYS_WAIT4
        | SYS_SIGACTION | SYS_SIGPROCMASK | SYS_SIGRETURN
        | SYS_SIGSUSPEND | SYS_SIGPENDING
        | SYS_SETUID | SYS_SETGID | SYS_SETPGID | SYS_SETSID
        | SYS_NANOSLEEP | SYS_BRK => CAP_CREATE,
        // ── Memory management: CAP_ALL (full trust) ───────────────────
        SYS_MMAP | SYS_MUNMAP | SYS_MMAP_TIER | SYS_MPROTECT => CAP_ALL,
        // ── Networking: CAP_WRITE ─────────────────────────────────────
        SYS_NET_RECV | SYS_NET_SEND | SYS_NET_GET_IP | SYS_NET_GET_MAC
        | SYS_NET_PING | SYS_NET_TCP_SRV | SYS_NET_UDP_SRV
        | SYS_NET_TCP_RECV | SYS_NET_UDP_RECV | SYS_NET_TCP_SEND
        | SYS_NET_UDP_SEND | SYS_NET_POLL | SYS_NET_IFDOWN
        | SYS_NET_IFINIT | SYS_NET_TICK => CAP_WRITE,
        // ── Process listing: CAP_READ ─────────────────────────────────
        SYS_PS | SYS_NEURAL_STATS | SYS_VEC_STATS | SYS_AI_SEC_TOTALS
        | SYS_INTENT_STATS => CAP_READ,
        // ── AI / ML operations: CAP_ALL ───────────────────────────────
        SYS_AI_BATCH_START | SYS_AI_BATCH_END | SYS_AI_KVCACHE_RESERVE
        | SYS_AI_INFERENCE_STEP | SYS_GPU_GET_STATS
        | SYS_VEC_STORE | SYS_VEC_SEARCH | SYS_VEC_DELETE
        | SYS_AI_SEC_EVAL | SYS_INTENT_PARSE | SYS_INTENT_EXEC => CAP_ALL,
        // ── Unknown → deny closed-world ───────────────────────────────
        _ => return false,
    };
    let ok = check_cap(need);
    if !ok {
        crate::kernel::io::early_print("[CAP] DENIED syscall ");
        crate::kernel::io::early_print(u64_to_str(syscall_num as u64));
        crate::kernel::io::early_print("\n");
    }
    ok
}

#[no_mangle]
pub extern "C" fn syscall_handler(
    syscall_num: usize,
    arg1: usize,
    arg2: usize,
    arg3: usize,
) -> isize {
    // CFI: verify syscall dispatch integrity before any processing
    if !crate::kernel::cfi::syscall_cfi_verify() {
        crate::kernel::io::early_print("[CFI] Syscall dispatch integrity check FAILED — halting\n");
        unsafe { core::arch::asm!("cli"); }
        loop { unsafe { core::arch::asm!("hlt"); } }
    }

    // H2: Verify stack canary on every syscall entry
    if !unsafe { crate::kernel::scheduler::SCHEDULER.check_canary() } {
        crate::kernel::io::early_print("[SYSCALL] Terminating task due to stack corruption\n");
        do_exit(-11); // SIGSEGV-equivalent — never returns
    }

    // Capability enforcement: deny syscalls the process lacks rights for
    if !enforce_cap(syscall_num) {
        crate::kernel::io::early_print("[SYSCALL] Denied by capability policy\n");
        return EPERM;
    }

    crate::kernel::perfcounters::PERF.inc_syscalls();

    match syscall_num {
        SYS_EXIT => do_exit(arg1 as i32),
        SYS_READ => {
            // D4: Validate user buffer before read
            if arg3 > 0 && !validate_user_ptr_mut(arg2 as *mut u8, arg3) { return EINVAL; }
            do_read(arg1, arg2 as *mut u8, arg3)
        },
        SYS_WRITE => {
            if arg3 > 0 && !validate_user_ptr(arg2 as *const u8, arg3) { return EINVAL; }
            do_write(arg1, arg2 as *const u8, arg3)
        },
        SYS_OPEN => {
            if arg1 != 0 && !validate_user_ptr(arg1 as *const u8, 1) { return EINVAL; }
            do_open(arg1 as *const u8, arg2 as u32, arg3 as u32)
        },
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
        SYS_FORK => do_fork(),
        SYS_WAIT4 => do_wait4(arg1 as isize, arg2 as *mut i32, arg3),
        SYS_KILL => do_kill(arg1 as u32, arg2 as i32),
        SYS_UNLINK => do_unlink(arg1 as *const u8),
        SYS_RMDIR => do_rmdir(arg1 as *const u8),
        SYS_SIGACTION => do_sigaction(arg1, arg2 as *const SigAction, arg3 as *mut SigAction),
        SYS_SIGPROCMASK => do_sigprocmask(arg1 as isize, arg2 as *const u32, arg3 as *mut u32),
        SYS_SIGRETURN => do_sigreturn(),
        SYS_EXECVE => {
            // E7: Validate path pointer is in user space
            if !validate_user_ptr(arg1 as *const u8, 1) { return EINVAL; }
            do_execve(
                arg1 as *const u8,
                arg2 as *const *const u8,
                arg3 as *const *const u8,
            )
        },
        SYS_PIPE => {
            do_pipe(arg1 as *mut i32)
        },
        SYS_MMAP => {
            // D5: For kernel-side allocators we don't have detailed VMA tracking yet;
            // just validate the hint address if non-null.
            if arg1 != 0 && arg1 < 0x8000000 { return EINVAL; }
            do_mmap(arg1, arg2)
        },
        SYS_MUNMAP => {
            // E6: Validate address is in user space before unmapping
            if arg1 < 0x8000000 || arg1 >= 0xFFFF800000000000 { return EINVAL; }
            do_munmap(arg1, arg2)
        },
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
        SYS_GPU_GET_STATS => {
            do_gpu_get_stats(arg1 as *mut crate::kernel::gpu_cmd::GpuStats)
        },

        // -- ANKH networking syscalls (300+) ---------------------------------
        SYS_NET_RECV => {
            if !validate_user_ptr_mut(arg1 as *mut u8, arg2) { return EINVAL; }
            let buf = unsafe { core::slice::from_raw_parts_mut(arg1 as *mut u8, arg2) };
            match crate::kernel::net::recv(buf) {
                Some(n) => n as isize,
                None => 0,
            }
        }
        SYS_NET_SEND => {
            if !validate_user_ptr(arg1 as *const u8, arg2) { return EINVAL; }
            let buf = unsafe { core::slice::from_raw_parts(arg1 as *const u8, arg2) };
            crate::kernel::net::send(buf);
            arg2 as isize
        }
        SYS_NET_GET_IP => {
            if !validate_user_ptr_mut(arg1 as *mut u8, 4) { return EINVAL; }
            let ip = crate::kernel::net::get_ip();
            let dst = unsafe { core::slice::from_raw_parts_mut(arg1 as *mut u8, 4) };
            dst.copy_from_slice(&ip.0);
            4
        }
        SYS_NET_GET_MAC => {
            if !validate_user_ptr_mut(arg1 as *mut u8, 6) { return EINVAL; }
            let mac = crate::kernel::net::get_mac();
            let dst = unsafe { core::slice::from_raw_parts_mut(arg1 as *mut u8, 6) };
            dst.copy_from_slice(&mac.0);
            6
        }
        SYS_NET_PING => {
            let ip = crate::kernel::net::IpAddress::new(
                (arg1 >> 24) as u8, (arg1 >> 16) as u8,
                (arg1 >> 8) as u8, arg1 as u8,
            );
            let seq = arg2 as u16;
            if crate::kernel::net::ping_send(ip, 0x414B, seq) { 1 } else { 0 }
        }
        SYS_NET_TCP_SRV => {
            crate::kernel::net::tcp_echo_server_start();
            crate::kernel::net::tcp_echo_server_tick();
            0
        }
        SYS_NET_UDP_SRV => {
            crate::kernel::net::udp_echo_server_start();
            0
        }
        SYS_NET_TCP_RECV => {
            if !validate_user_ptr_mut(arg1 as *mut u8, arg2) { return EINVAL; }
            let buf = unsafe { core::slice::from_raw_parts_mut(arg1 as *mut u8, arg2) };
            crate::kernel::net::tcp_recv(0, buf) as isize
        }
        SYS_NET_UDP_RECV => {
            if !validate_user_ptr_mut(arg1 as *mut u8, arg2) { return EINVAL; }
            let buf = unsafe { core::slice::from_raw_parts_mut(arg1 as *mut u8, arg2) };
            let (n, _ip, _port) = crate::kernel::net::udp_recv(0, buf);
            n as isize
        }
        SYS_NET_TCP_SEND => {
            if !validate_user_ptr(arg1 as *const u8, arg2) { return EINVAL; }
            let data = unsafe { core::slice::from_raw_parts(arg1 as *const u8, arg2) };
            crate::kernel::net::tcp_client_test(7, data);
            0
        }
        SYS_NET_UDP_SEND => {
            if !validate_user_ptr(arg1 as *const u8, arg2) { return EINVAL; }
            let data = unsafe { core::slice::from_raw_parts(arg1 as *const u8, arg2) };
            crate::kernel::net::udp_client_test(9, data);
            0
        }
        SYS_NET_POLL => {
            crate::kernel::net::netpoll_process();
            0
        }
        SYS_NET_IFDOWN => {
            // No-op for now (NIC shutdown not implemented)
            0
        }
        SYS_NET_IFINIT => {
            if crate::kernel::virtio_net::is_initialized() { 1 } else { 0 }
        }
        SYS_NET_TICK => {
            crate::kernel::net::tcp_echo_server_tick();
            crate::kernel::net::udp_echo_server_tick();
            0
        }

        // -- ANKH process syscalls (320+) ------------------------------------
        SYS_PS => {
            if !validate_user_ptr_mut(arg1 as *mut u8, arg2) { return EINVAL; }
            let buf = unsafe { core::slice::from_raw_parts_mut(arg1 as *mut u8, arg2) };
            let mut pos = 0;
            let header = b"PID  STATE     VIRT      PHYS     NAME\n";
            for &b in header {
                if pos < buf.len() { buf[pos] = b; pos += 1; }
            }
            for i in 0..crate::kernel::process::MAX_PROCESSES {
                if let Some(p) = crate::kernel::process::get_process_by_index(i) {
                    let state_str = match p.state {
                        crate::kernel::process::ProcessState::Created => b"CREATED ",
                        crate::kernel::process::ProcessState::Running => b"RUNNING ",
                        crate::kernel::process::ProcessState::Sleeping => b"SLEEP   ",
                        crate::kernel::process::ProcessState::Stopped => b"STOP    ",
                        crate::kernel::process::ProcessState::Zombie => b"ZOMBIE  ",
                    };
                    let pid_str = u64_to_str(p.pid as u64);
                    // Format: PID STATE VIRT PHYS NAME
                    for &b in pid_str.as_bytes() {
                        if pos < buf.len() { buf[pos] = b; pos += 1; }
                    }
                    while pos % 6 != 0 && pos < buf.len() { buf[pos] = b' '; pos += 1; }
                    for &b in state_str {
                        if pos < buf.len() { buf[pos] = b; pos += 1; }
                    }
                    // Name (raw bytes, not String)
                    for &b in p.name.iter() {
                        if b == 0 { break; }
                        if pos < buf.len() { buf[pos] = b; pos += 1; }
                    }
                    if pos < buf.len() { buf[pos] = b'\n'; pos += 1; }
                }
            }
            pos as isize
        }

        // -- ANKH time syscalls (330+) ---------------------------------------
        SYS_GET_UPTIME_MS => crate::kernel::time::get_uptime_ms() as isize,
        SYS_SLEEP_MS => {
            crate::kernel::time::sleep(arg1 as u64);
            0
        }
        SYS_SCHED_YIELD => {
            unsafe { crate::kernel::scheduler::SCHEDULER.yield_now(); }
            0
        }
        SYS_CHECK_PREEMPT => {
            if crate::kernel::time::check_and_clear_preempt() { 1 } else { 0 }
        }

        // -- ANKH AI syscalls (340+) -----------------------------------------
        SYS_NEURAL_STATS => {
            let stats = crate::kernel::neural_mem::neural_sched_stats();
            if !validate_user_ptr_mut(arg1 as *mut u8, arg2) { return EINVAL; }
            let buf = unsafe { core::slice::from_raw_parts_mut(arg1 as *mut u8, arg2) };
            // Pack stats as raw bytes: events_recorded(4) + inferences(8) + migrations(8) + last_tier(4) + last_confidence(1) + hidden_nonzero(4)
            let mut pos = 0;
            let write_u32 = |buf: &mut [u8], pos: &mut usize, val: u32| {
                let bytes = val.to_le_bytes();
                for &b in &bytes { if *pos < buf.len() { buf[*pos] = b; *pos += 1; } }
            };
            let write_u64 = |buf: &mut [u8], pos: &mut usize, val: u64| {
                let bytes = val.to_le_bytes();
                for &b in &bytes { if *pos < buf.len() { buf[*pos] = b; *pos += 1; } }
            };
            write_u32(buf, &mut pos, stats.events_recorded);
            write_u64(buf, &mut pos, stats.inferences);
            write_u64(buf, &mut pos, stats.migrations);
            write_u32(buf, &mut pos, stats.last_tier as u32);
            if pos < buf.len() { buf[pos] = stats.last_confidence; pos += 1; }
            write_u32(buf, &mut pos, stats.hidden_nonzero);
            pos as isize
        }
        SYS_VEC_STORE => {
            let dim = arg2 as u16;
            if !validate_user_ptr(arg3 as *const u8, dim as usize * 2) { return EINVAL; }
            let data = unsafe { core::slice::from_raw_parts(arg3 as *const i16, dim as usize) };
            if crate::kernel::vec_search::vec_store_put(arg1 as u64, dim, data) { 1 } else { 0 }
        }
        SYS_VEC_SEARCH => {
            let k = arg2 & 0xFFFF;
            let query_dim = (arg2 >> 16) & 0xFFFF;
            let query = unsafe { core::slice::from_raw_parts(arg1 as *const i16, query_dim) };
            let results = unsafe { core::slice::from_raw_parts_mut(arg3 as *mut crate::kernel::vec_search::SearchResult, k) };
            crate::kernel::vec_search::vec_search(query, k, results) as isize
        }
        SYS_VEC_STATS => {
            let stats = crate::kernel::vec_search::vec_stats();
            let buf = unsafe { core::slice::from_raw_parts_mut(arg1 as *mut u8, arg2) };
            let mut pos = 0;
            let write_usize = |buf: &mut [u8], pos: &mut usize, val: usize| {
                let bytes = (val as u64).to_le_bytes();
                for &b in &bytes { if *pos < buf.len() { buf[*pos] = b; *pos += 1; } }
            };
            write_usize(buf, &mut pos, stats.count);
            write_usize(buf, &mut pos, stats.capacity);
            write_usize(buf, &mut pos, stats.store_count as usize);
            write_usize(buf, &mut pos, stats.search_count as usize);
            write_usize(buf, &mut pos, stats.distance_computations as usize);
            pos as isize
        }
        SYS_VEC_DELETE => {
            if crate::kernel::vec_search::vec_delete(arg1 as u64) { 1 } else { 0 }
        }
        SYS_AI_SEC_EVAL => {
            let decision = crate::kernel::ai_security::ai_sec_evaluate(
                arg1 as u32, arg2 as u8, arg3 as u8,
            );
            match decision {
                crate::kernel::ai_security::CapDecision::Allow => 0,
                crate::kernel::ai_security::CapDecision::Deny => 1,
                crate::kernel::ai_security::CapDecision::Monitor => 2,
            }
        }
        SYS_AI_SEC_TOTALS => {
            let (checks, grants, denies, monitored) = crate::kernel::ai_security::ai_sec_totals();
            if !validate_user_ptr_mut(arg1 as *mut u8, arg2) { return EINVAL; }
            let buf = unsafe { core::slice::from_raw_parts_mut(arg1 as *mut u8, arg2) };
            let mut pos = 0;
            let write_u64 = |buf: &mut [u8], pos: &mut usize, val: u64| {
                let bytes = val.to_le_bytes();
                for &b in &bytes { if *pos < buf.len() { buf[*pos] = b; *pos += 1; } }
            };
            write_u64(buf, &mut pos, checks);
            write_u64(buf, &mut pos, grants);
            write_u64(buf, &mut pos, denies);
            write_u64(buf, &mut pos, monitored);
            pos as isize
        }

        // -- ANKH console syscalls (350+) ------------------------------------
        SYS_VGA_CLEAR => {
            unsafe { crate::arch::vga::clear(); }
            0
        }

        // -- Performance counters (370+) --------------------------------------
        SYS_PERF_COUNTERS => do_perf_counters(arg1 as *mut u64),

        // -- Intent-Based Syscall Interface (360+) ----------------------------
        SYS_INTENT_PARSE => {
            if !validate_user_ptr(arg1 as *const u8, arg2) { return EINVAL; }
            let input = unsafe {
                let bytes = core::slice::from_raw_parts(arg1 as *const u8, arg2);
                core::str::from_utf8_unchecked(bytes)
            };
            let intent = crate::kernel::intent::parse_intent(input);
            // Return intent type as the result
            intent.intent_type as isize
        }
        SYS_INTENT_EXEC => {
            if !validate_user_ptr(arg1 as *const u8, arg2) { return EINVAL; }
            let input = unsafe {
                let bytes = core::slice::from_raw_parts(arg1 as *const u8, arg2);
                core::str::from_utf8_unchecked(bytes)
            };
            let (intent, resolved) = crate::kernel::intent::intent_process(input);
            // Write resolved steps to output buffer
            if arg3 != 0 {
                let out = unsafe { core::slice::from_raw_parts_mut(arg3 as *mut u8, 256) };
                let mut pos = 0;
                // Pack: intent_type(1) + step_count(1) + optimized(1) + confidence(1) + steps...
                if pos < out.len() { out[pos] = intent.intent_type as u8; pos += 1; }
                if pos < out.len() { out[pos] = resolved.step_count as u8; pos += 1; }
                if pos < out.len() { out[pos] = resolved.optimized as u8; pos += 1; }
                if pos < out.len() { out[pos] = intent.confidence; pos += 1; }
                // Each step: 4 x u16 (syscall_num, arg1-low, arg2, arg3) = 8 bytes
                for i in 0..resolved.step_count.min(8) {
                    let step = &resolved.steps[i];
                    if pos + 8 <= out.len() {
                        let sn = (step.syscall_num as u16).to_le_bytes();
                        let a1 = ((step.arg1 & 0xFFFF) as u16).to_le_bytes();
                        let a2 = ((step.arg2 & 0xFFFF) as u16).to_le_bytes();
                        let a3 = ((step.arg3 & 0xFFFF) as u16).to_le_bytes();
                        out[pos] = sn[0]; out[pos+1] = sn[1];
                        out[pos+2] = a1[0]; out[pos+3] = a1[1];
                        out[pos+4] = a2[0]; out[pos+5] = a2[1];
                        out[pos+6] = a3[0]; out[pos+7] = a3[1];
                        pos += 8;
                    }
                }
            }
            resolved.step_count as isize
        }
        SYS_INTENT_STATS => {
            let stats = crate::kernel::intent::intent_stats();
            if !validate_user_ptr_mut(arg1 as *mut u8, arg2) { return EINVAL; }
            let buf = unsafe { core::slice::from_raw_parts_mut(arg1 as *mut u8, arg2) };
            let mut pos = 0;
            let write_u64b = |buf: &mut [u8], pos: &mut usize, val: u64| {
                let bytes = val.to_le_bytes();
                for &b in &bytes { if *pos < buf.len() { buf[*pos] = b; *pos += 1; } }
            };
            write_u64b(buf, &mut pos, stats.total_intents);
            write_u64b(buf, &mut pos, stats.cache_hits);
            write_u64b(buf, &mut pos, stats.cache_misses);
            write_u64b(buf, &mut pos, stats.optimized);
            pos as isize
        }

        _ => {
            unsafe {
                crate::kernel::io::early_print("Unknown syscall\n");
            }
            EINVAL
        }
    }
}

pub fn do_perf_counters(buf: *mut u64) -> isize {
    if buf.is_null() {
        return EINVAL;
    }
    if !validate_user_ptr_mut(buf as *mut u8, core::mem::size_of::<u64>() * 8) {
        return EINVAL;
    }
    let (_version, data) = crate::kernel::perfcounters::PERF.dump();
    unsafe {
        core::ptr::copy_nonoverlapping(data.as_ptr(), buf, 8);
    }
    0
}

pub fn init() {
    use crate::kernel::io::early_print;

    // CFI: initialise syscall dispatch integrity cookies
    crate::kernel::cfi::syscall_cfi_init();

    unsafe {
        for i in 0..MAX_OPEN_FILES {
            OPEN_FILES[i] = None;
        }
        OPEN_FILES[0] = Some(FileDescriptor {
            flags: O_RDONLY,
            offset: 0,
            inode: 0,
            is_tty: true,
            is_pipe: false,
        });
        OPEN_FILES[1] = Some(FileDescriptor {
            flags: O_WRONLY,
            offset: 0,
            inode: 0,
            is_tty: true,
            is_pipe: false,
        });
        OPEN_FILES[2] = Some(FileDescriptor {
            flags: O_WRONLY,
            offset: 0,
            inode: 0,
            is_tty: true,
            is_pipe: false,
        });
    }
    early_print("[OK] Syscall handler initialized\n");
}
