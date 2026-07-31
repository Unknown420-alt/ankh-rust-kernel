//! Userspace syscall wrapper library
//!
//! Provides safe typed wrappers around the ANKH kernel's syscall interface.
//! This is the userspace counterpart to the kernel's `syscall.rs`.
//!
//! ## x86_64 syscall calling convention
//!
//! | Register | Purpose         |
//! |----------|-----------------|
//! | `rax`    | Syscall number  |
//! | `rdi`    | 1st argument    |
//! | `rsi`    | 2nd argument    |
//! | `rdx`    | 3rd argument    |
//! | `r10`    | 4th argument    |
//! | `r8`     | 5th argument    |
//! | `r9`     | 6th argument    |
//! | `rax`    | Return value    |
//!
//! Return values: zero or positive indicates success; negative values encode
//! an errno (use `-retval` to extract the error code).

#![allow(non_upper_case_globals)]

use core::arch::asm;

// ─── Errno ────────────────────────────────────────────────────────────────

/// A syscall error code.
///
/// Returned by syscall wrappers when the kernel indicates failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Errno(pub i32);

impl Errno {
    /// Return the raw POSIX error number (e.g. `EINVAL` = 22).
    pub const fn as_i32(self) -> i32 {
        self.0
    }
}

// ─── Syscall numbers (must match `src/kernel/syscall.rs`) ─────────────────

pub const SYS_READ: usize = 0;
pub const SYS_WRITE: usize = 1;
pub const SYS_OPEN: usize = 2;
pub const SYS_CLOSE: usize = 3;
pub const SYS_MMAP: usize = 9;
pub const SYS_MUNMAP: usize = 11;
pub const SYS_EXIT: usize = 60;
pub const SYS_GETPID: usize = 39;
pub const SYS_BRK: usize = 45;
pub const SYS_SIGACTION: usize = 67;
pub const SYS_SIGRETURN: usize = 78;

// ─── Open flags ───────────────────────────────────────────────────────────

pub const O_RDONLY: u32 = 0;
pub const O_WRONLY: u32 = 1;
pub const O_RDWR: u32 = 2;
pub const O_CREAT: u32 = 64;
pub const O_EXCL: u32 = 128;
pub const O_TRUNC: u32 = 512;
pub const O_APPEND: u32 = 1024;

// ─── Memory protection flags ──────────────────────────────────────────────

pub const PROT_NONE: i32 = 0;
pub const PROT_READ: i32 = 1;
pub const PROT_WRITE: i32 = 2;
pub const PROT_EXEC: i32 = 4;

// ─── mmap flags ───────────────────────────────────────────────────────────

pub const MAP_SHARED: i32 = 1;
pub const MAP_PRIVATE: i32 = 2;
pub const MAP_ANONYMOUS: i32 = 32;
pub const MAP_FAILED: isize = -1;

// ─── Signal constants ─────────────────────────────────────────────────────

/// Default signal disposition – the kernel takes the default action.
pub const SIG_DFL: usize = 0;

/// Ignore the signal.
pub const SIG_IGN: usize = 1;

pub const SIGABRT: i32 = 6;
pub const SIGFPE: i32 = 8;
pub const SIGILL: i32 = 4;
pub const SIGINT: i32 = 2;
pub const SIGSEGV: i32 = 11;
pub const SIGTERM: i32 = 15;
pub const SIGKILL: i32 = 9;
pub const SIGSTOP: i32 = 19;
pub const SIGCONT: i32 = 18;
pub const SIGCHLD: i32 = 17;
pub const SIGUSR1: i32 = 10;
pub const SIGUSR2: i32 = 12;

/// Signal disposition flags
pub const SA_NOCLDSTOP: u32 = 1;
pub const SA_RESTART: u32 = 0x10000000;

/// POSIX sigaction structure – must match the kernel's layout in
/// `src/kernel/syscall.rs`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct SigAction {
    /// SIG_DFL (0), SIG_IGN (1), or address of user-space handler.
    pub sa_handler: usize,
    /// Signal mask to block during handler execution.
    pub sa_mask: u32,
    /// Behaviour flags (`SA_RESTART`, etc.).
    pub sa_flags: u32,
}

impl SigAction {
    pub const fn new() -> Self {
        SigAction {
            sa_handler: SIG_DFL,
            sa_mask: 0,
            sa_flags: 0,
        }
    }
}

// ─── Internal: raw syscall helpers ────────────────────────────────────────

/// Convert a raw `isize` return value into a `Result`.
///
/// The kernel encodes errors as negative numbers (e.g. `-EINVAL`); this
/// helper translates zero-or-positive to `Ok` and negative to `Err(errno)`.
#[inline(always)]
fn retval_to_result(ret: isize) -> Result<isize, Errno> {
    if ret < 0 {
        Err(Errno((-ret) as i32))
    } else {
        Ok(ret)
    }
}

macro_rules! define_syscall {
    ($name:ident, $nargs:expr) => {
        #[inline(always)]
        unsafe fn $name(nr: usize $(, a: usize)*) -> isize {
            let ret: isize;
            asm!(
                "syscall",
                inlateout("rax") nr => ret,
                $(in($reg_arg[$nargs - 1]) a,)*
                lateout("rcx") _,
                lateout("r11") _,
                options(nostack),
            );
            ret
        }
    };
}

// Note: we use explicit functions instead of the macro above because each
// argument register slot is positional (rdi, rsi, rdx, r10, r8, r9) and
// cannot easily be expressed with a simple repetition in stable (or even
// nightly) asm! without cfg-dispatch.

/// Raw syscall with 0 arguments.
#[inline(always)]
unsafe fn syscall0(nr: usize) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr => ret,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack),
    );
    ret
}

/// Raw syscall with 1 argument (`rdi`).
#[inline(always)]
unsafe fn syscall1(nr: usize, a1: usize) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr => ret,
        in("rdi") a1,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack),
    );
    ret
}

/// Raw syscall with 2 arguments (`rdi`, `rsi`).
#[inline(always)]
unsafe fn syscall2(nr: usize, a1: usize, a2: usize) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr => ret,
        in("rdi") a1,
        in("rsi") a2,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack),
    );
    ret
}

/// Raw syscall with 3 arguments (`rdi`, `rsi`, `rdx`).
#[inline(always)]
unsafe fn syscall3(nr: usize, a1: usize, a2: usize, a3: usize) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr => ret,
        in("rdi") a1,
        in("rsi") a2,
        in("rdx") a3,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack),
    );
    ret
}

/// Raw syscall with 4 arguments (`rdi`, `rsi`, `rdx`, `r10`).
#[inline(always)]
unsafe fn syscall4(nr: usize, a1: usize, a2: usize, a3: usize, a4: usize) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr => ret,
        in("rdi") a1,
        in("rsi") a2,
        in("rdx") a3,
        in("r10") a4,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack),
    );
    ret
}

/// Raw syscall with 5 arguments (`rdi` … `r8`).
#[inline(always)]
#[allow(unused)]
unsafe fn syscall5(
    nr: usize,
    a1: usize,
    a2: usize,
    a3: usize,
    a4: usize,
    a5: usize,
) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr => ret,
        in("rdi") a1,
        in("rsi") a2,
        in("rdx") a3,
        in("r10") a4,
        in("r8") a5,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack),
    );
    ret
}

/// Raw syscall with 6 arguments (`rdi` … `r9`).
#[inline(always)]
#[allow(unused)]
unsafe fn syscall6(
    nr: usize,
    a1: usize,
    a2: usize,
    a3: usize,
    a4: usize,
    a5: usize,
    a6: usize,
) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr => ret,
        in("rdi") a1,
        in("rsi") a2,
        in("rdx") a3,
        in("r10") a4,
        in("r8") a5,
        in("r9") a6,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack),
    );
    ret
}

// ─── Internal: null-terminated string helper ──────────────────────────────

/// Stack-allocated null-terminated string buffer for passing to the kernel.
///
/// The maximum path length is 256 bytes (including the null terminator).
/// This is a common limit in many OS kernels for path operations.
const MAX_PATH_LEN: usize = 256;

/// Helper to create a null-terminated copy of a `&str` for kernel syscalls.
///
/// Returns a stack-allocated buffer containing the null-terminated string.
/// Panics if the string exceeds `MAX_PATH_LEN - 1` bytes.
fn with_cstr<F, R>(path: &str, f: F) -> R
where
    F: FnOnce(*const u8) -> R,
{
    let bytes = path.as_bytes();
    assert!(
        bytes.len() < MAX_PATH_LEN,
        "path too long: {} >= {}",
        bytes.len(),
        MAX_PATH_LEN
    );

    // Create a stack buffer with space for the null terminator
    let mut buf = [0u8; MAX_PATH_LEN];
    buf[..bytes.len()].copy_from_slice(bytes);
    buf[bytes.len()] = 0; // null-terminate

    f(buf.as_ptr())
}

// ─── Public API ───────────────────────────────────────────────────────────

// ── I/O ───────────────────────────────────────────────────────────────────

/// Read up to `buf.len()` bytes from file descriptor `fd`.
///
/// Returns the number of bytes actually read, or an `Errno`.
pub fn read(fd: i32, buf: &mut [u8]) -> Result<isize, Errno> {
    if fd < 0 {
        return Err(Errno(9)); // EBADF
    }
    let ret = unsafe { syscall3(SYS_READ, fd as usize, buf.as_mut_ptr() as usize, buf.len()) };
    retval_to_result(ret)
}

/// Write up to `buf.len()` bytes to file descriptor `fd`.
///
/// Returns the number of bytes actually written, or an `Errno`.
pub fn write(fd: i32, buf: &[u8]) -> Result<isize, Errno> {
    if fd < 0 {
        return Err(Errno(9)); // EBADF
    }
    let ret = unsafe { syscall3(SYS_WRITE, fd as usize, buf.as_ptr() as usize, buf.len()) };
    retval_to_result(ret)
}

/// Open (and possibly create) a file.
///
/// The path is automatically null-terminated before passing to the kernel.
/// The returned file descriptor should be closed with [`close`].
pub fn open(path: &str, flags: u32, mode: u32) -> Result<i32, Errno> {
    with_cstr(path, |ptr| {
        let ret = unsafe { syscall3(SYS_OPEN, ptr as usize, flags as usize, mode as usize) };
        retval_to_result(ret).map(|v| v as i32)
    })
}

/// Close a file descriptor previously returned by [`open`].
pub fn close(fd: i32) -> Result<(), Errno> {
    if fd < 0 {
        return Err(Errno(9)); // EBADF
    }
    let ret = unsafe { syscall1(SYS_CLOSE, fd as usize) };
    retval_to_result(ret).map(|_| ())
}

// ── Process control ──────────────────────────────────────────────────────

/// Terminate the current process with `code`.
///
/// This function never returns.
pub fn exit(code: i32) -> ! {
    unsafe { syscall1(SYS_EXIT, code as usize) };
    // The kernel should never return here, but if it does, halt.
    loop {
        unsafe {
            asm!("hlt");
        }
    }
}

/// Return the process ID of the current process.
pub fn getpid() -> Result<i32, Errno> {
    let ret = unsafe { syscall0(SYS_GETPID) };
    retval_to_result(ret).map(|v| v as i32)
}

// ── Memory management ────────────────────────────────────────────────────

/// Set the program break (heap resizing).
///
/// If `addr` is null, returns the current break address.
/// Otherwise attempts to set the break to `addr`.
pub fn brk(addr: *mut u8) -> Result<*mut u8, Errno> {
    let ret = unsafe { syscall1(SYS_BRK, addr as usize) };
    retval_to_result(ret).map(|v| v as *mut u8)
}

/// Map pages into the process address space.
///
/// On success returns a pointer to the mapped region.
/// On failure returns an `Errno` (note: *not* `MAP_FAILED`).
pub fn mmap(
    addr: *mut u8,
    length: usize,
    prot: i32,
    flags: i32,
    fd: i32,
    offset: i64,
) -> Result<*mut u8, Errno> {
    if fd < 0 {
        return Err(Errno(9)); // EBADF
    }
    if offset < 0 {
        return Err(Errno(22)); // EINVAL
    }
    let ret = unsafe {
        syscall6(
            SYS_MMAP,
            addr as usize,
            length,
            prot as usize,
            flags as usize,
            fd as usize,
            offset as usize,
        )
    };
    retval_to_result(ret).map(|v| v as *mut u8)
}

/// Unmap previously mapped pages.
pub fn munmap(addr: *mut u8, length: usize) -> Result<(), Errno> {
    let ret = unsafe { syscall2(SYS_MUNMAP, addr as usize, length) };
    retval_to_result(ret).map(|_| ())
}

// ── Signals ──────────────────────────────────────────────────────────────

/// Examine and/or change a signal action.
///
/// * `signum` – the signal number (e.g. `SIGINT`, `SIGTERM`).
/// * `act`    – if `Some`, the new disposition is installed.
/// * `oldact` – if `Some`, the previous disposition is written here.
pub fn sigaction(
    signum: i32,
    act: Option<&SigAction>,
    oldact: Option<&mut SigAction>,
) -> Result<(), Errno> {
    let act_ptr = act
        .map(|a| a as *const SigAction as usize)
        .unwrap_or(0);
    let oldact_ptr = oldact
        .map(|a| a as *mut SigAction as usize)
        .unwrap_or(0);
    let ret = unsafe { syscall3(SYS_SIGACTION, signum as usize, act_ptr, oldact_ptr) };
    retval_to_result(ret).map(|_| ())
}

/// Return from a signal handler (sigreturn stub).
///
/// This function never returns normally – it restores the interrupted
/// context and resumes execution at the point where the signal was
/// delivered.
pub fn sigreturn() -> ! {
    unsafe { syscall0(SYS_SIGRETURN) };
    loop {
        unsafe {
            asm!("hlt");
        }
    }
}
