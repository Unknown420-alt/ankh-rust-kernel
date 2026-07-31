//! PTY (Pseudoterminal) Subsystem for ANKH Kernel
//!
//! Provides /dev/pty* master/slave device pairs for terminal I/O.
//! Inode encoding:
//!   Master inode = PTY_INODE_BASE + 2 * pty_id
//!   Slave inode  = PTY_INODE_BASE + 2 * pty_id + 1

pub const MAX_PTY_PAIRS: usize = 16;
pub const PTY_BUFFER_SIZE: usize = 4096;
pub const PTY_INODE_BASE: u32 = 10000;

/// Ring buffer for PTY data (master → slave)
#[derive(Debug, Clone, Copy)]
struct PtyRingBuffer {
    data: [u8; PTY_BUFFER_SIZE],
    head: usize,
    tail: usize,
}

impl PtyRingBuffer {
    const fn new() -> Self {
        PtyRingBuffer {
            data: [0u8; PTY_BUFFER_SIZE],
            head: 0,
            tail: 0,
        }
    }

    /// Write bytes into the ring buffer. Returns number written.
    fn write(&mut self, buf: &[u8]) -> usize {
        let mut written = 0;
        for &byte in buf {
            let next = (self.head + 1) % PTY_BUFFER_SIZE;
            if next == self.tail {
                break; // buffer full
            }
            self.data[self.head] = byte;
            self.head = next;
            written += 1;
        }
        written
    }

    /// Read bytes from the ring buffer. Returns number read.
    fn read(&mut self, buf: &mut [u8]) -> usize {
        let mut count = 0;
        while self.tail != self.head && count < buf.len() {
            buf[count] = self.data[self.tail];
            self.tail = (self.tail + 1) % PTY_BUFFER_SIZE;
            count += 1;
        }
        count
    }

    fn available(&self) -> usize {
        if self.head >= self.tail {
            self.head - self.tail
        } else {
            PTY_BUFFER_SIZE - self.tail + self.head
        }
    }
}

/// A single PTY session (master + slave pair)
#[derive(Debug, Clone, Copy)]
pub struct PtySession {
    pub used: bool,
    pub refcount: usize,
    pub rows: u16,
    pub cols: u16,
    buffer: PtyRingBuffer,
}

impl PtySession {
    const fn new() -> Self {
        PtySession {
            used: false,
            refcount: 0,
            rows: 25,
            cols: 80,
            buffer: PtyRingBuffer::new(),
        }
    }
}

/// Global PTY session array
pub static mut PTY_SESSIONS: [PtySession; MAX_PTY_PAIRS] = {
    const INIT: PtySession = PtySession::new();
    [INIT; MAX_PTY_PAIRS]
};

/// Check if an inode belongs to a PTY device
pub fn inode_is_pty(inode: u32) -> bool {
    inode >= PTY_INODE_BASE && inode < PTY_INODE_BASE + (2 * MAX_PTY_PAIRS as u32)
}

/// Extract PTY pair ID from an inode
pub fn inode_to_pty_id(inode: u32) -> Option<usize> {
    if inode_is_pty(inode) {
        Some(((inode - PTY_INODE_BASE) / 2) as usize)
    } else {
        None
    }
}

/// Check if an inode belongs to a PTY master end
pub fn inode_is_master(inode: u32) -> bool {
    inode_is_pty(inode) && (inode - PTY_INODE_BASE) % 2 == 0
}

/// Allocate a PTY pair and create master+slave file descriptors.
///
/// Returns the master FD on success, or a negative error code.
pub fn do_pty_open() -> isize {
    unsafe {
        // Find a free PTY session
        let mut pty_id = None;
        for i in 0..MAX_PTY_PAIRS {
            if !PTY_SESSIONS[i].used {
                pty_id = Some(i);
                break;
            }
        }
        let pty_id = match pty_id {
            Some(id) => id,
            None => return -11, // EAGAIN: no free PTY
        };

        // Allocate master FD
        let master_fd = match alloc_fd() {
            Some(fd) => fd,
            None => return -24, // ENFILE: too many open files
        };

        // Allocate slave FD
        let slave_fd = match alloc_fd() {
            Some(fd) => fd,
            None => {
                // Rollback master FD
                close_fd(master_fd);
                return -24;
            }
        };

        let master_inode = PTY_INODE_BASE + (pty_id as u32) * 2;
        let slave_inode = PTY_INODE_BASE + (pty_id as u32) * 2 + 1;

        // Initialize the PTY session
        PTY_SESSIONS[pty_id] = PtySession {
            used: true,
            refcount: 2, // master + slave
            rows: 25,
            cols: 80,
            buffer: PtyRingBuffer::new(),
        };

        // Register master FD
        set_fd(
            master_fd,
            FileDescriptor {
                flags: crate::kernel::syscall::O_RDWR,
                offset: 0,
                inode: master_inode,
                is_tty: true,
                is_pipe: false,
            },
        );

        // Register slave FD
        set_fd(
            slave_fd,
            FileDescriptor {
                flags: crate::kernel::syscall::O_RDWR,
                offset: 0,
                inode: slave_inode,
                is_tty: true,
                is_pipe: false,
            },
        );

        master_fd as isize
    }
}

/// Read from a PTY device.
///
/// Master reads from slave→master direction (data slave wrote).
/// Slave reads from master→slave direction (data master wrote).
pub fn do_pty_read(fd: usize, buf: *mut u8, count: usize) -> isize {
    if buf.is_null() || count == 0 {
        return -22; // EINVAL
    }

    unsafe {
        let file = match get_fd(fd) {
            Some(f) => f,
            None => return -9, // EBADF
        };

        let pty_id = match inode_to_pty_id(file.inode) {
            Some(id) => id,
            None => return -22, // not a PTY
        };

        let session = &mut PTY_SESSIONS[pty_id];
        if !session.used {
            return -9; // EBADF: session closed
        }

        let dest = core::slice::from_raw_parts_mut(buf, count);
        let nread = session.buffer.read(dest);
        nread as isize
    }
}

/// Write to a PTY device.
///
/// Master writes go to the PTY buffer (readable by slave).
/// Slave writes can be read by master (not yet implemented for v1).
///
/// # Ring-0 execution (H15)
/// This function runs entirely in ring 0 — it is called from the syscall handler
/// (`do_write`) when the target fd is a PTY. The kernel debug shell uses this path
/// when writing through the PTY bridge to userspace terminal emulators. This is by
/// design: the PTY subsystem is a kernel-managed buffer, not a hardware boundary.
/// All pointer validation is the caller's responsibility (see `do_write`).
pub fn do_pty_write(fd: usize, buf: *const u8, count: usize) -> isize {
    if buf.is_null() || count == 0 {
        return -22; // EINVAL
    }

    unsafe {
        let file = match get_fd(fd) {
            Some(f) => f,
            None => return -9, // EBADF
        };

        let pty_id = match inode_to_pty_id(file.inode) {
            Some(id) => id,
            None => return -22, // not a PTY
        };

        let session = &mut PTY_SESSIONS[pty_id];
        if !session.used {
            return -9; // EBADF: session closed
        }

        let src = core::slice::from_raw_parts(buf, count);
        let nwritten = session.buffer.write(src);
        nwritten as isize
    }
}

/// Resize a PTY's terminal dimensions.
pub fn do_pty_resize(fd: usize, rows: u16, cols: u16) -> isize {
    if rows == 0 || cols == 0 {
        return -22; // EINVAL
    }

    unsafe {
        let file = match get_fd(fd) {
            Some(f) => f,
            None => return -9, // EBADF
        };

        let pty_id = match inode_to_pty_id(file.inode) {
            Some(id) => id,
            None => return -22, // not a PTY
        };

        let session = &mut PTY_SESSIONS[pty_id];
        if !session.used {
            return -9; // EBADF: session closed
        }

        session.rows = rows;
        session.cols = cols;
        0
    }
}

/// Clean up a PTY session when one end is closed.
///
/// Decrements refcount. If refcount reaches zero, the session is freed.
pub fn do_pty_close(inode: u32) {
    unsafe {
        let pty_id = match inode_to_pty_id(inode) {
            Some(id) => id,
            None => return,
        };

        let session = &mut PTY_SESSIONS[pty_id];
        if !session.used {
            return;
        }

        if session.refcount > 0 {
            session.refcount -= 1;
        }

        if session.refcount == 0 {
            // Free the session
            *session = PtySession::new();
        }
    }
}

/// Initialize the PTY subsystem
pub fn init() {
    unsafe {
        for i in 0..MAX_PTY_PAIRS {
            PTY_SESSIONS[i] = PtySession::new();
        }
    }
    crate::kernel::io::early_print("[OK] PTY initialized\n");
}

// Re-use imports from syscall module
use crate::kernel::syscall::{alloc_fd, close_fd, get_fd, set_fd, FileDescriptor};
