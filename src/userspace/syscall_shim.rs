//! Syscall shim for kernel-mode userspace (shell)
//!
//! Routes shell operations through the kernel syscall handler
//! instead of calling kernel internals directly.
//! The shell runs in ring 0 (kernel mode), so we call the
//! `syscall_handler` function directly with appropriate syscall numbers.

use crate::kernel::syscall::{syscall_handler, Stat, SYS_CLOCK_GETTIME, SYS_CLOSE, SYS_EXECVE,
    SYS_KILL, SYS_MKDIR, SYS_OPEN, SYS_READ, SYS_STAT, SYS_TIMES, SYS_WRITE,
    SYS_UNLINK, SYS_RMDIR,
    O_CREAT, O_RDONLY, O_WRONLY, O_TRUNC, Timespec};

/// Print string to stdout via SYS_WRITE to fd 1.
/// Routes through the syscall handler for consistent output to both VGA and serial.
pub fn shim_print(s: &str) {
    if s.is_empty() {
        return;
    }
    unsafe {
        syscall_handler(
            SYS_WRITE,
            1, // fd 1 = stdout
            s.as_ptr() as usize,
            s.len(),
        );
    }
}

/// Write bytes directly to the VGA screen via SYS_WRITE to fd 1.
pub fn shim_write_stdout(data: &[u8]) {
    if !data.is_empty() {
        unsafe {
            syscall_handler(SYS_WRITE, 1, data.as_ptr() as usize, data.len());
        }
    }
}

/// Check whether a file or directory exists via SYS_STAT.
///
/// Replaces: `crate::kernel::ramfs::find_file(path).is_some()`
pub fn shim_path_exists(path: &str) -> bool {
    let mut stat = core::mem::MaybeUninit::<Stat>::uninit();
    let ret = unsafe {
        with_cstr(path, |ptr| {
            syscall_handler(SYS_STAT, ptr as usize, stat.as_mut_ptr() as usize, 0)
        })
    };
    ret >= 0
}

/// Get file metadata via SYS_STAT.
/// Returns (inode, size, is_dir) or None.
///
/// Replaces: `crate::kernel::ramfs::find_file(path)`
pub fn shim_stat(path: &str) -> Option<(u64, i64, bool)> {
    let mut stat = core::mem::MaybeUninit::<Stat>::uninit();
    let ret = unsafe {
        with_cstr(path, |ptr| {
            syscall_handler(SYS_STAT, ptr as usize, stat.as_mut_ptr() as usize, 0)
        })
    };
    if ret >= 0 {
        let s = unsafe { stat.assume_init() };
        let is_dir = (s.st_mode & 0o170000) == 0o040000; // S_IFDIR
        Some((s.st_ino, s.st_size, is_dir))
    } else {
        None
    }
}

/// Helper: copy a &str into a stack buffer with null terminator, then call the syscall.
/// This is needed because Rust &str is NOT null-terminated, but the kernel syscall
/// handlers read C-style strings (until \0).
unsafe fn with_cstr<F, R>(path: &str, f: F) -> R
where
    F: FnOnce(*const u8) -> R,
{
    let mut buf = [0u8; 256];
    let len = path.len().min(255);
    buf[..len].copy_from_slice(path.as_bytes());
    buf[len] = 0; // null terminator
    f(buf.as_ptr())
}

/// Create a directory via SYS_MKDIR.
///
/// Replaces: `crate::kernel::ramfs::create_dir(path)`
pub fn shim_mkdir(path: &str) -> bool {
    let ret = unsafe {
        with_cstr(path, |ptr| {
            syscall_handler(SYS_MKDIR, ptr as usize, 0o755, 0)
        })
    };
    ret >= 0
}

/// Create an empty file via SYS_OPEN with O_CREAT.
///
/// Replaces: `crate::kernel::ramfs::create_file(path, b"")`
pub fn shim_create_file(path: &str) -> bool {
    let ret = unsafe {
        with_cstr(path, |ptr| {
            syscall_handler(SYS_OPEN, ptr as usize, (O_CREAT | O_WRONLY | O_TRUNC) as usize, 0o644)
        })
    };
    if ret >= 0 {
        // Close the fd we just opened for creation
        unsafe {
            syscall_handler(SYS_CLOSE, ret as usize, 0, 0);
        }
        true
    } else {
        false
    }
}

/// Read a file into a caller-provided buffer.
/// Returns the number of bytes read, or None on failure.
///
/// Replaces: `crate::kernel::ramfs::read_file_by_name()` + `get_file_data()`
pub fn shim_read_file(path: &str, buf: &mut [u8]) -> Option<usize> {
    // Open the file read-only
    let fd = unsafe {
        with_cstr(path, |ptr| {
            syscall_handler(SYS_OPEN, ptr as usize, O_RDONLY as usize, 0)
        })
    };
    if fd < 0 {
        return None;
    }
    let fd = fd as usize;

    // Read content
    let count = buf.len();
    let ret = unsafe {
        syscall_handler(SYS_READ, fd, buf.as_mut_ptr() as usize, count)
    };

    // Close the file
    unsafe {
        syscall_handler(SYS_CLOSE, fd, 0, 0);
    }

    if ret >= 0 {
        Some(ret as usize)
    } else {
        None
    }
}

/// Write data to a file. Creates it if needed. Returns bytes written.
pub fn shim_write_file(path: &str, data: &[u8]) -> usize {
    let fd = unsafe {
        with_cstr(path, |ptr| {
            syscall_handler(SYS_OPEN, ptr as usize, (O_CREAT | O_WRONLY | O_TRUNC) as usize, 0o644)
        })
    };
    if fd < 0 { return 0; }
    let fd = fd as usize;
    let ret = unsafe {
        syscall_handler(SYS_WRITE, fd, data.as_ptr() as usize, data.len())
    };
    unsafe { syscall_handler(SYS_CLOSE, fd, 0, 0); }
    if ret >= 0 { ret as usize } else { 0 }
}

/// Get system ticks via SYS_TIMES.
///
/// Replaces: `crate::kernel::time::get_ticks()`
pub fn shim_get_ticks() -> u64 {
    let mut tbuf: u64 = 0;
    unsafe {
        syscall_handler(SYS_TIMES, &mut tbuf as *mut u64 as usize, 0, 0);
    }
    tbuf
}

/// Get clock time via SYS_CLOCK_GETTIME.
/// Returns (seconds, nanoseconds) since boot.
pub fn shim_clock_gettime() -> (i64, i64) {
    let mut ts = core::mem::MaybeUninit::<Timespec>::uninit();
    unsafe {
        syscall_handler(SYS_CLOCK_GETTIME, 0, ts.as_mut_ptr() as usize, 0);
        let ts = ts.assume_init();
        (ts.tv_sec, ts.tv_nsec)
    }
}

/// Kill a process via SYS_KILL.
///
/// Replaces: `crate::kernel::process::kill_process(pid, sig)`
pub fn shim_kill(pid: u32, sig: i32) -> bool {
    let ret = unsafe {
        syscall_handler(SYS_KILL, pid as usize, sig as usize, 0)
    };
    ret >= 0
}

/// Execute a program via SYS_EXECVE.
///
/// Replaces: `crate::kernel::syscall::do_execve()`
pub fn shim_execve(path: &str) -> isize {
    let path_bytes = path.as_bytes();
    let mut path_buf = [0u8; 256];
    let len = path_bytes.len().min(255);
    path_buf[..len].copy_from_slice(&path_bytes[..len]);
    path_buf[len] = 0;

    // argv[0] = path, argv[1] = null
    let argv: [*const u8; 2] = [path_buf.as_ptr(), core::ptr::null()];
    let envp: [*const u8; 1] = [core::ptr::null()];

    unsafe {
        syscall_handler(SYS_EXECVE, path_buf.as_ptr() as usize, argv.as_ptr() as usize, envp.as_ptr() as usize)
    }
}

// ---------------------------------------------------------------------------
// Network syscalls (300+)
// ---------------------------------------------------------------------------

use crate::kernel::syscall::{
    SYS_NET_RECV, SYS_NET_SEND, SYS_NET_GET_IP, SYS_NET_GET_MAC, SYS_NET_PING,
    SYS_NET_TCP_SRV, SYS_NET_UDP_SRV, SYS_NET_TCP_RECV, SYS_NET_UDP_RECV,
    SYS_NET_TCP_SEND, SYS_NET_UDP_SEND, SYS_NET_POLL, SYS_NET_IFDOWN,
    SYS_NET_IFINIT, SYS_NET_TICK,
};

pub fn shim_net_recv(buf: &mut [u8]) -> usize {
    let r = unsafe { syscall_handler(SYS_NET_RECV, buf.as_mut_ptr() as usize, buf.len(), 0) };
    if r > 0 { r as usize } else { 0 }
}

pub fn shim_net_send(buf: &[u8]) {
    unsafe { syscall_handler(SYS_NET_SEND, buf.as_ptr() as usize, buf.len(), 0); }
}

pub fn shim_net_get_ip() -> [u8; 4] {
    let mut ip = [0u8; 4];
    unsafe { syscall_handler(SYS_NET_GET_IP, ip.as_mut_ptr() as usize, 4, 0); }
    ip
}

pub fn shim_net_get_mac() -> [u8; 6] {
    let mut mac = [0u8; 6];
    unsafe { syscall_handler(SYS_NET_GET_MAC, mac.as_mut_ptr() as usize, 6, 0); }
    mac
}

pub fn shim_net_ping(ip: [u8; 4], seq: u16) -> bool {
    let packed = ((ip[0] as usize) << 24) | ((ip[1] as usize) << 16) | ((ip[2] as usize) << 8) | (ip[3] as usize);
    unsafe { syscall_handler(SYS_NET_PING, packed, seq as usize, 0) != 0 }
}

pub fn shim_net_tcp_server() {
    unsafe { syscall_handler(SYS_NET_TCP_SRV, 0, 0, 0); }
}

pub fn shim_net_udp_server() {
    unsafe { syscall_handler(SYS_NET_UDP_SRV, 0, 0, 0); }
}

pub fn shim_net_tcp_recv(buf: &mut [u8]) -> usize {
    let r = unsafe { syscall_handler(SYS_NET_TCP_RECV, buf.as_mut_ptr() as usize, buf.len(), 0) };
    if r > 0 { r as usize } else { 0 }
}

pub fn shim_net_udp_recv(buf: &mut [u8]) -> usize {
    let r = unsafe { syscall_handler(SYS_NET_UDP_RECV, buf.as_mut_ptr() as usize, buf.len(), 0) };
    if r > 0 { r as usize } else { 0 }
}

pub fn shim_net_tcp_send(data: &[u8]) {
    unsafe { syscall_handler(SYS_NET_TCP_SEND, data.as_ptr() as usize, data.len(), 0); }
}

pub fn shim_net_udp_send(data: &[u8]) {
    unsafe { syscall_handler(SYS_NET_UDP_SEND, data.as_ptr() as usize, data.len(), 0); }
}

pub fn shim_net_poll() {
    unsafe { syscall_handler(SYS_NET_POLL, 0, 0, 0); }
}

pub fn shim_net_ifdown() {
    unsafe { syscall_handler(SYS_NET_IFDOWN, 0, 0, 0); }
}

pub fn shim_net_is_initialized() -> bool {
    unsafe { syscall_handler(SYS_NET_IFINIT, 0, 0, 0) != 0 }
}

pub fn shim_net_tick() {
    unsafe { syscall_handler(SYS_NET_TICK, 0, 0, 0); }
}

// ---------------------------------------------------------------------------
// Process syscalls (320+)
// ---------------------------------------------------------------------------

use crate::kernel::syscall::SYS_PS;

pub fn shim_ps(buf: &mut [u8]) -> usize {
    let r = unsafe { syscall_handler(SYS_PS, buf.as_mut_ptr() as usize, buf.len(), 0) };
    if r > 0 { r as usize } else { 0 }
}

// ---------------------------------------------------------------------------
// Time syscalls (330+)
// ---------------------------------------------------------------------------

use crate::kernel::syscall::{SYS_GET_UPTIME_MS, SYS_SLEEP_MS, SYS_SCHED_YIELD, SYS_CHECK_PREEMPT};

pub fn shim_get_uptime_ms() -> u64 {
    unsafe { syscall_handler(SYS_GET_UPTIME_MS, 0, 0, 0) as u64 }
}

pub fn shim_sleep_ms(ms: u64) {
    unsafe { syscall_handler(SYS_SLEEP_MS, ms as usize, 0, 0); }
}

pub fn shim_yield() {
    unsafe { syscall_handler(SYS_SCHED_YIELD, 0, 0, 0); }
}

pub fn shim_check_preempt() -> bool {
    unsafe { syscall_handler(SYS_CHECK_PREEMPT, 0, 0, 0) != 0 }
}

// ---------------------------------------------------------------------------
// AI syscalls (340+)
// ---------------------------------------------------------------------------

use crate::kernel::syscall::{SYS_NEURAL_STATS, SYS_VEC_STORE, SYS_VEC_SEARCH, SYS_VEC_STATS, SYS_VEC_DELETE, SYS_AI_SEC_EVAL, SYS_AI_SEC_TOTALS};

pub struct ShimNeuralStats {
    pub events_recorded: u32,
    pub inferences: u64,
    pub migrations: u64,
    pub last_tier: usize,
    pub last_confidence: u8,
    pub hidden_nonzero: u32,
}

pub fn shim_neural_stats() -> ShimNeuralStats {
    let mut buf = [0u8; 29];
    unsafe { syscall_handler(SYS_NEURAL_STATS, buf.as_mut_ptr() as usize, buf.len(), 0); }
    let events_recorded = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
    let inferences = u64::from_le_bytes([buf[4], buf[5], buf[6], buf[7], buf[8], buf[9], buf[10], buf[11]]);
    let migrations = u64::from_le_bytes([buf[12], buf[13], buf[14], buf[15], buf[16], buf[17], buf[18], buf[19]]);
    let last_tier = u32::from_le_bytes([buf[20], buf[21], buf[22], buf[23]]) as usize;
    let last_confidence = buf[24];
    let hidden_nonzero = u32::from_le_bytes([buf[25], buf[26], buf[27], buf[28]]);
    ShimNeuralStats { events_recorded, inferences, migrations, last_tier, last_confidence, hidden_nonzero }
}

pub fn shim_vec_store(id: u64, dim: u16, data: &[i16]) -> bool {
    unsafe { syscall_handler(SYS_VEC_STORE, id as usize, dim as usize, data.as_ptr() as usize) != 0 }
}

pub struct ShimSearchResult {
    pub id: u64,
    pub distance: u32,
}

pub fn shim_vec_search(query: &[i16], k: usize, results: &mut [ShimSearchResult]) -> usize {
    let packed = k | ((query.len() & 0xFFFF) << 16);
    let r = unsafe { syscall_handler(SYS_VEC_SEARCH, query.as_ptr() as usize, packed, results.as_mut_ptr() as usize) };
    if r > 0 { r as usize } else { 0 }
}

pub fn shim_vec_delete(id: u64) -> bool {
    unsafe { syscall_handler(SYS_VEC_DELETE, id as usize, 0, 0) != 0 }
}

pub fn shim_ai_sec_eval(pid: u32, req_type: u8, mem_pressure: u8) -> u8 {
    unsafe { syscall_handler(SYS_AI_SEC_EVAL, pid as usize, req_type as usize, mem_pressure as usize) as u8 }
}

pub fn shim_ai_sec_totals() -> (u64, u64, u64, u64) {
    let mut buf = [0u8; 32];
    unsafe { syscall_handler(SYS_AI_SEC_TOTALS, buf.as_mut_ptr() as usize, buf.len(), 0); }
    let checks = u64::from_le_bytes([buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7]]);
    let grants = u64::from_le_bytes([buf[8], buf[9], buf[10], buf[11], buf[12], buf[13], buf[14], buf[15]]);
    let denies = u64::from_le_bytes([buf[16], buf[17], buf[18], buf[19], buf[20], buf[21], buf[22], buf[23]]);
    let monitored = u64::from_le_bytes([buf[24], buf[25], buf[26], buf[27], buf[28], buf[29], buf[30], buf[31]]);
    (checks, grants, denies, monitored)
}

// ---------------------------------------------------------------------------
// Console syscalls (350+)
// ---------------------------------------------------------------------------

use crate::kernel::syscall::SYS_VGA_CLEAR;

pub fn shim_vga_clear() {
    unsafe { syscall_handler(SYS_VGA_CLEAR, 0, 0, 0); }
}

// ---------------------------------------------------------------------------
// File deletion
// ---------------------------------------------------------------------------

pub fn shim_unlink(path: &str) -> bool {
    let ret = unsafe {
        with_cstr(path, |ptr| {
            syscall_handler(SYS_UNLINK, ptr as usize, 0, 0)
        })
    };
    ret >= 0
}

pub fn shim_rmdir(path: &str) -> bool {
    let ret = unsafe {
        with_cstr(path, |ptr| {
            syscall_handler(SYS_RMDIR, ptr as usize, 0, 0)
        })
    };
    ret >= 0
}
