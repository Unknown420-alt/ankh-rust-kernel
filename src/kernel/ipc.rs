//! IPC Mechanisms - Pipes and Capability Notify for ANKH Kernel

use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicUsize, Ordering};

pub const PIPE_SIZE: usize = 4096;
pub const MAX_PIPES: usize = 64;

pub struct Pipe {
    pub buffer: [u8; PIPE_SIZE],
    pub read_pos: AtomicUsize,
    pub write_pos: AtomicUsize,
    pub readable: AtomicUsize,
    pub writable: AtomicUsize,
    pub readers: AtomicUsize,
    pub writers: AtomicUsize,
}

impl Pipe {
    pub const fn new() -> Self {
        Pipe {
            buffer: [0u8; PIPE_SIZE],
            read_pos: AtomicUsize::new(0),
            write_pos: AtomicUsize::new(0),
            readable: AtomicUsize::new(0),
            writable: AtomicUsize::new(PIPE_SIZE),
            readers: AtomicUsize::new(0),
            writers: AtomicUsize::new(0),
        }
    }

    pub fn write(&self, data: &[u8]) -> usize {
        let writable = self.writable.load(Ordering::Acquire);
        if writable == 0 {
            return 0;
        }

        let write_pos = self.write_pos.load(Ordering::Acquire);
        let mut written = 0usize;
        let mut remaining = writable;

        for &byte in data {
            if remaining == 0 {
                break;
            }
            unsafe {
                let ptr = self.buffer.as_ptr() as *mut u8;
                ptr.add((write_pos + written) % PIPE_SIZE)
                    .write_volatile(byte);
            }
            written += 1;
            remaining -= 1;
        }

        self.write_pos
            .store((write_pos + written) % PIPE_SIZE, Ordering::Release);
        self.writable
            .store(writable.wrapping_sub(written), Ordering::Release);
        self.readable.fetch_add(written, Ordering::Release);

        written
    }

    pub fn read(&self, buffer: &mut [u8]) -> usize {
        let readable = self.readable.load(Ordering::Acquire);
        if readable == 0 {
            return 0;
        }

        let read_pos = self.read_pos.load(Ordering::Acquire);
        let mut read = 0usize;
        let mut remaining = readable;

        for byte in buffer.iter_mut() {
            if remaining == 0 {
                break;
            }
            unsafe {
                *byte = self
                    .buffer
                    .as_ptr()
                    .add((read_pos + read) % PIPE_SIZE)
                    .read_volatile();
            }
            read += 1;
            remaining -= 1;
        }

        self.read_pos
            .store((read_pos + read) % PIPE_SIZE, Ordering::Release);
        self.readable
            .store(readable.wrapping_sub(read), Ordering::Release);
        self.writable.fetch_add(read, Ordering::Release);

        read
    }
}

pub static mut PIPES: MaybeUninit<[Option<Pipe>; MAX_PIPES]> = MaybeUninit::uninit();

pub fn create_pipe() -> Option<usize> {
    unsafe {
        let pipes = PIPES.assume_init_mut();
        for i in 0..MAX_PIPES {
            if pipes[i].is_none() {
                pipes[i] = Some(Pipe::new());
                return Some(i);
            }
        }
    }
    None
}

pub fn write_pipe(pipe_id: usize, data: &[u8]) -> Option<usize> {
    unsafe {
        let pipes = PIPES.assume_init_ref();
        if let Some(pipe) = pipes.get(pipe_id) {
            if let Some(p) = pipe {
                // Check if there are readers — if not, return 0 to signal SIGPIPE
                if p.readers.load(core::sync::atomic::Ordering::Acquire) == 0 {
                    return Some(0);
                }
                return Some(p.write(data));
            }
        }
    }
    None
}

pub fn read_pipe(pipe_id: usize, buffer: &mut [u8]) -> Option<usize> {
    unsafe {
        let pipes = PIPES.assume_init_ref();
        if let Some(pipe) = pipes.get(pipe_id) {
            if let Some(p) = pipe {
                return Some(p.read(buffer));
            }
        }
    }
    None
}

// ============================================================================
// Capability-Based Notify System (replaces POSIX signals)
// ============================================================================

pub const MAX_PENDING_NOTIFICATIONS: usize = 16;

#[derive(Debug, Clone, Copy)]
pub enum NotifyType {
    Notify,
    DataReady,
    CapTransfer,
    Terminated,
    Custom(u8),
}

#[derive(Debug, Clone, Copy)]
pub struct CapNotification {
    pub notify_type: NotifyType,
    pub source_pid: u32,
    pub source_namespace: u32,
    pub capability_id: u64,
    pub data: usize,
}

impl CapNotification {
    pub fn new(
        notify_type: NotifyType,
        source_pid: u32,
        source_namespace: u32,
        capability_id: u64,
        data: usize,
    ) -> Self {
        CapNotification {
            notify_type,
            source_pid,
            source_namespace,
            capability_id,
            data,
        }
    }
}

pub struct NotificationQueue {
    pending: [Option<CapNotification>; MAX_PENDING_NOTIFICATIONS],
    head: usize,
    tail: usize,
    count: usize,
}

impl NotificationQueue {
    pub const fn new() -> Self {
        NotificationQueue {
            pending: [None; MAX_PENDING_NOTIFICATIONS],
            head: 0,
            tail: 0,
            count: 0,
        }
    }

    pub fn push(&mut self, notification: CapNotification) -> bool {
        if self.count >= MAX_PENDING_NOTIFICATIONS {
            return false;
        }
        self.pending[self.tail] = Some(notification);
        self.tail = (self.tail + 1) % MAX_PENDING_NOTIFICATIONS;
        self.count += 1;
        true
    }

    pub fn pop(&mut self) -> Option<CapNotification> {
        if self.count == 0 {
            return None;
        }
        let notification = self.pending[self.head].take();
        self.head = (self.head + 1) % MAX_PENDING_NOTIFICATIONS;
        self.count -= 1;
        notification
    }

    pub fn peek(&self) -> Option<&CapNotification> {
        if self.count == 0 {
            return None;
        }
        self.pending[self.head].as_ref()
    }

    pub fn has_pending(&self) -> bool {
        self.count > 0
    }
}

// Use raw pointer for notification queues - allocate at init time
pub static mut NOTIFICATION_QUEUES: *mut NotificationQueue = core::ptr::null_mut();

pub fn send_notification(target_pid: u32, notification: CapNotification) -> bool {
    unsafe {
        if !NOTIFICATION_QUEUES.is_null() && (target_pid as usize) < crate::kernel::process::MAX_PROCESSES {
            return NOTIFICATION_QUEUES
                .add(target_pid as usize)
                .as_mut()
                .map(|q| q.push(notification))
                .unwrap_or(false);
        }
        false
    }
}

pub fn receive_notification(pid: u32) -> Option<CapNotification> {
    unsafe {
        if !NOTIFICATION_QUEUES.is_null() && (pid as usize) < crate::kernel::process::MAX_PROCESSES {
            return NOTIFICATION_QUEUES.add(pid as usize).as_mut()?.pop();
        }
        None
    }
}

pub fn has_pending_notifications(pid: u32) -> bool {
    unsafe {
        if !NOTIFICATION_QUEUES.is_null() && (pid as usize) < 256 {
            return NOTIFICATION_QUEUES
                .add(pid as usize)
                .as_ref()
                .map(|q| q.has_pending())
                .unwrap_or(false);
        }
        false
    }
}

// Legacy POSIX signal constants
pub const SIG_MAX: usize = 32;
pub const SIG_DFL: usize = 0;
pub const SIG_IGN: usize = 1;

pub const SIGHUP: usize = 1;
pub const SIGINT: usize = 2;
pub const SIGQUIT: usize = 3;
pub const SIGILL: usize = 4;
pub const SIGTRAP: usize = 5;
pub const SIGABRT: usize = 6;
pub const SIGKILL: usize = 9;
pub const SIGSEGV: usize = 11;
pub const SIGPIPE: usize = 13;
pub const SIGALRM: usize = 14;
pub const SIGTERM: usize = 15;
pub const SIGUSR1: usize = 10;
pub const SIGUSR2: usize = 12;
pub const SIGCHLD: usize = 17;
pub const SIGCONT: usize = 18;
pub const SIGSTOP: usize = 19;
pub const SIGTSTP: usize = 20;
pub const SIGTTIN: usize = 21;
pub const SIGTTOU: usize = 22;

#[derive(Debug, Clone, Copy)]
pub struct SignalHandler {
    pub handler: usize,
    pub mask: u32,
    pub flags: u32,
}

impl SignalHandler {
    pub const fn new() -> Self {
        SignalHandler {
            handler: SIG_DFL,
            mask: 0,
            flags: 0,
        }
    }
}

pub fn init() {
    use crate::kernel::heap::kmalloc;
    use crate::kernel::io::early_print;

    // Initialize pipe array (each slot to None)
    unsafe {
        let base = PIPES.as_mut_ptr() as *mut Option<Pipe>;
        for i in 0..MAX_PIPES {
            core::ptr::write(base.add(i), None);
        }
    }

    // Allocate notification queues
    unsafe {
        let size = 256 * core::mem::size_of::<NotificationQueue>();
        let ptr = kmalloc(size);
        if ptr.is_null() {
            early_print("[IPC] WARNING: Failed to allocate notification queues\n");
        } else {
            NOTIFICATION_QUEUES = ptr as *mut NotificationQueue;
            core::ptr::write_bytes(ptr, 0, size);
            for i in 0..256 {
                NOTIFICATION_QUEUES.add(i).write(NotificationQueue::new());
            }
        }
    }

    early_print("[OK] IPC (pipes, capability notify) initialized\n");
}
