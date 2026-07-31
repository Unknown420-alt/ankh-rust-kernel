//! Persistent Shell Sessions and Background Process Support for ANKH Kernel
//!
//! Provides a static-allocated session manager for shell environments and
//! background process tracking. All storage is fixed-size arrays — no heap.

use crate::kernel::scheduler::SCHEDULER;
use crate::kernel::time;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

pub const MAX_SESSIONS: usize = 16;
pub const MAX_PROCS: usize = 32;
pub const CWD_SIZE: usize = 256;
pub const ENV_KEY_SIZE: usize = 64;
pub const ENV_VALUE_SIZE: usize = 256;
pub const COMMAND_SIZE: usize = 512;
pub const MAX_ENV_PAIRS: usize = 16;

// ---------------------------------------------------------------------------
// Error & Status enums
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShellError {
    SessionNotFound,
    SessionFull,
    ProcNotFound,
    ProcFull,
    InvalidCwd,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProcStatus {
    Running,
    Completed,
    Terminated,
}

// ---------------------------------------------------------------------------
// Core data structures
// ---------------------------------------------------------------------------

/// A single persistent shell session with its own cwd, environment, and history.
#[derive(Debug, Clone, Copy)]
pub struct ShellSession {
    pub session_id: u64,
    pub working_directory: [u8; CWD_SIZE],         // null-terminated path
    pub environment: [([u8; ENV_KEY_SIZE], [u8; ENV_VALUE_SIZE]); MAX_ENV_PAIRS],
    pub env_count: u8,
    pub created_at: u64,
    pub last_active: u64,
    pub is_active: bool,
}

impl ShellSession {
    const fn new() -> Self {
        ShellSession {
            session_id: 0,
            working_directory: [0u8; CWD_SIZE],
            environment: [([0u8; ENV_KEY_SIZE], [0u8; ENV_VALUE_SIZE]); MAX_ENV_PAIRS],
            env_count: 0,
            created_at: 0,
            last_active: 0,
            is_active: false,
        }
    }
}

/// A spawned background process with lifecycle tracking.
#[derive(Debug, Clone, Copy)]
pub struct BackgroundProc {
    pub proc_id: u64,
    pub command: [u8; COMMAND_SIZE],   // null-terminated command
    pub working_dir: [u8; CWD_SIZE],
    pub status: ProcStatus,
    pub pid: u64,                      // actual process ID from scheduler
    pub started_at: u64,
    pub exit_code: i32,
}

impl BackgroundProc {
    const fn new() -> Self {
        BackgroundProc {
            proc_id: 0,
            command: [0u8; COMMAND_SIZE],
            working_dir: [0u8; CWD_SIZE],
            status: ProcStatus::Completed,
            pid: 0,
            started_at: 0,
            exit_code: 0,
        }
    }
}

/// Global shell session and background process manager.
pub struct ShellSessionManager {
    pub sessions: [Option<ShellSession>; MAX_SESSIONS],
    pub procs: [Option<BackgroundProc>; MAX_PROCS],
    pub next_session_id: u64,
    pub next_proc_id: u64,
}

impl ShellSessionManager {
    const fn new() -> Self {
        ShellSessionManager {
            sessions: [None; MAX_SESSIONS],
            procs: [None; MAX_PROCS],
            next_session_id: 1,
            next_proc_id: 1,
        }
    }

    /// Find the index of an active session by id.
    fn find_session(&self, session_id: u64) -> Option<usize> {
        self.sessions.iter().position(|s| match s {
            Some(ref sess) => sess.is_active && sess.session_id == session_id,
            None => false,
        })
    }

    /// Find the index of a proc by id.
    fn find_proc(&self, proc_id: u64) -> Option<usize> {
        self.procs.iter().position(|p| match p {
            Some(ref proc) => proc.proc_id == proc_id,
            None => false,
        })
    }

    /// Allocate the first free session slot.
    fn alloc_session(&mut self) -> Option<usize> {
        self.sessions.iter().position(|s| s.is_none())
    }

    /// Allocate the first free proc slot.
    fn alloc_proc(&mut self) -> Option<usize> {
        self.procs.iter().position(|p| p.is_none())
    }

    /// Garbage-collect completed procs. Returns count cleaned.
    fn gc_procs(&mut self) -> u32 {
        let mut cleaned = 0u32;
        for p in self.procs.iter_mut() {
            if let Some(ref proc) = p {
                match proc.status {
                    ProcStatus::Completed | ProcStatus::Terminated => {
                        *p = None;
                        cleaned += 1;
                    }
                    ProcStatus::Running => {}
                }
            }
        }
        cleaned
    }

    /// Collect active session IDs into the provided buffer.
    fn collect_session_ids(&self, buf: &mut [u64; MAX_SESSIONS]) -> usize {
        let mut count = 0;
        for s in self.sessions.iter() {
            if let Some(ref sess) = s {
                if sess.is_active && count < MAX_SESSIONS {
                    buf[count] = sess.session_id;
                    count += 1;
                }
            }
        }
        count
    }

    /// Collect all proc IDs into the provided buffer.
    fn collect_proc_ids(&self, buf: &mut [u64; MAX_PROCS]) -> usize {
        let mut count = 0;
        for p in self.procs.iter() {
            if let Some(ref proc) = p {
                if count < MAX_PROCS {
                    buf[count] = proc.proc_id;
                    count += 1;
                }
            }
        }
        count
    }
}

// ---------------------------------------------------------------------------
// Global state
// ---------------------------------------------------------------------------

/// Global shell session manager instance.
pub static mut SHELL_MANAGER: ShellSessionManager = ShellSessionManager::new();

// Reusable output buffers (avoid re-entrancy concerns in bare-metal single-thread).
static mut SESSION_ID_BUF: [u64; MAX_SESSIONS] = [0; MAX_SESSIONS];
static mut PROC_ID_BUF: [u64; MAX_PROCS] = [0; MAX_PROCS];

// ---------------------------------------------------------------------------
// Helper: copy a &str into a fixed-size byte array (null-terminated)
// ---------------------------------------------------------------------------

fn str_into_fixed(src: &str, dst: &mut [u8]) {
    let len = src.len().min(dst.len().saturating_sub(1));
    dst[..len].copy_from_slice(&src.as_bytes()[..len]);
    dst[len] = 0; // null-terminate
}

/// Compare a null-terminated byte array with a &str.
fn fixed_eq_str(fixed: &[u8], s: &str) -> bool {
    let s_bytes = s.as_bytes();
    if s_bytes.len() > fixed.len() {
        return false;
    }
    fixed[..s_bytes.len()] == s_bytes[..]
        && (s_bytes.len() == fixed.len() || fixed[s_bytes.len()] == 0)
}

/// Read a null-terminated byte array into a string slice for display.
fn fixed_as_str(fixed: &[u8]) -> &str {
    let end = fixed.iter().position(|&b| b == 0).unwrap_or(fixed.len());
    core::str::from_utf8(&fixed[..end]).unwrap_or("")
}

// ===========================================================================
// Public API
// ===========================================================================

/// Create a new shell session with the given initial working directory.
///
/// Returns the new session ID on success, or a `ShellError` on failure.
#[no_mangle]
pub fn shell_create_session(cwd: &str) -> Result<u64, ShellError> {
    unsafe {
        let mgr = &mut SHELL_MANAGER;

        let idx = match mgr.alloc_session() {
            Some(i) => i,
            None => return Err(ShellError::SessionFull),
        };

        let mut session = ShellSession::new();
        session.session_id = mgr.next_session_id;
        session.created_at = time::get_uptime_ms();
        session.last_active = session.created_at;
        session.is_active = true;

        // Copy working directory
        str_into_fixed(cwd, &mut session.working_directory);

        // Verify the cwd was non-empty after copy
        if session.working_directory[0] == 0 {
            return Err(ShellError::InvalidCwd);
        }

        let sid = mgr.next_session_id;
        mgr.next_session_id += 1;

        mgr.sessions[idx] = Some(session);
        Ok(sid)
    }
}

/// Close and destroy a shell session.
#[no_mangle]
pub fn shell_close_session(session_id: u64) -> bool {
    unsafe {
        let mgr = &mut SHELL_MANAGER;
        if let Some(idx) = mgr.find_session(session_id) {
            mgr.sessions[idx] = None;
            true
        } else {
            false
        }
    }
}

/// Get a reference to a shell session by ID.
#[no_mangle]
pub fn shell_get_session(session_id: u64) -> Option<&'static ShellSession> {
    unsafe {
        let mgr = &SHELL_MANAGER;
        let idx = mgr.find_session(session_id)?;
        // SAFETY: sessions[idx] is Some, we return a static reference.
        // In bare-metal single-thread this is safe because no concurrent mutation.
        mgr.sessions[idx].as_ref()
    }
}

/// Update the working directory for a session.
#[no_mangle]
pub fn shell_set_cwd(session_id: u64, cwd: &str) -> bool {
    unsafe {
        let mgr = &mut SHELL_MANAGER;
        let idx = match mgr.find_session(session_id) {
            Some(i) => i,
            None => return false,
        };
        if let Some(ref mut session) = mgr.sessions[idx] {
            str_into_fixed(cwd, &mut session.working_directory);
            session.last_active = time::get_uptime_ms();
            true
        } else {
            false
        }
    }
}

/// Get an environment variable value by key.
///
/// Returns the value as a 256-byte null-terminated array, or `None` if not found.
#[no_mangle]
pub fn shell_get_env(session_id: u64, key: &str) -> Option<[u8; ENV_VALUE_SIZE]> {
    unsafe {
        let mgr = &SHELL_MANAGER;
        let idx = mgr.find_session(session_id)?;
        let session = mgr.sessions[idx].as_ref()?;
        for i in 0..session.env_count as usize {
            if fixed_eq_str(&session.environment[i].0, key) {
                return Some(session.environment[i].1);
            }
        }
        None
    }
}

/// Set an environment variable in a session.
#[no_mangle]
pub fn shell_set_env(session_id: u64, key: &str, value: &str) -> bool {
    unsafe {
        let mgr = &mut SHELL_MANAGER;
        let idx = match mgr.find_session(session_id) {
            Some(i) => i,
            None => return false,
        };
        let session = match mgr.sessions[idx].as_mut() {
            Some(s) => s,
            None => return false,
        };
        if key.is_empty() || key.len() > ENV_KEY_SIZE - 1 {
            return false;
        }

        // Try to find existing key first
        for i in 0..session.env_count as usize {
            if fixed_eq_str(&session.environment[i].0, key) {
                str_into_fixed(value, &mut session.environment[i].1);
                session.last_active = time::get_uptime_ms();
                return true;
            }
        }

        // Add new entry if space available
        if (session.env_count as usize) < MAX_ENV_PAIRS {
            let i = session.env_count as usize;
            str_into_fixed(key, &mut session.environment[i].0);
            str_into_fixed(value, &mut session.environment[i].1);
            session.env_count += 1;
            session.last_active = time::get_uptime_ms();
            true
        } else {
            false
        }
    }
}

/// Spawn a command as a background process within a session.
///
/// Returns the background process ID on success.
#[no_mangle]
pub fn shell_bg_start(session_id: u64, command: &str) -> Result<u64, ShellError> {
    unsafe {
        let mgr = &mut SHELL_MANAGER;
        // Validate session exists
        let session_idx = match mgr.find_session(session_id) {
            Some(i) => i,
            None => return Err(ShellError::SessionNotFound),
        };

        // Allocate proc slot
        let proc_idx = match mgr.alloc_proc() {
            Some(i) => i,
            None => return Err(ShellError::ProcFull),
        };

        // Get the working dir from the session to store in proc
        let cwd = mgr.sessions[session_idx]
            .as_ref()
            .map(|s| s.working_directory)
            .unwrap_or([0u8; CWD_SIZE]);

        // Spawn a kernel task via the scheduler (placeholder integration)
        // H8: Use a valid function pointer instead of 0 (entry point 0 = guaranteed crash)
        fn _shell_bg_placeholder() { loop { crate::kernel::time::sleep(100); } }
        let pid = {
            let sched = &mut SCHEDULER;
            sched.spawn_kernel(_shell_bg_placeholder as *const () as usize).unwrap_or(0) as u64
        };

        let mut proc = BackgroundProc::new();
        proc.proc_id = mgr.next_proc_id;
        proc.pid = pid;
        proc.started_at = time::get_uptime_ms();
        proc.status = ProcStatus::Running;
        str_into_fixed(command, &mut proc.command);
        proc.working_dir = cwd;

        let pid_out = mgr.next_proc_id;
        mgr.next_proc_id += 1;

        mgr.procs[proc_idx] = Some(proc);
        Ok(pid_out)
    }
}

/// Check the status of a background process without blocking.
#[no_mangle]
pub fn shell_bg_status(proc_id: u64) -> ProcStatus {
    unsafe {
        let mgr = &SHELL_MANAGER;
        match mgr.find_proc(proc_id) {
            Some(idx) => mgr.procs[idx]
                .as_ref()
                .map(|p| p.status)
                .unwrap_or(ProcStatus::Terminated),
            None => ProcStatus::Terminated,
        }
    }
}

/// Block until a background process completes, then return its exit code.
///
/// If the process is not found, returns -1.
#[no_mangle]
pub fn shell_bg_wait(proc_id: u64) -> i32 {
    unsafe {
        let mgr = &mut SHELL_MANAGER;
        let idx = match mgr.find_proc(proc_id) {
            Some(i) => i,
            None => return -1,
        };
        let started = time::get_uptime_ms();
        // Poll with HLT until the process completes or terminates
        loop {
            let status = mgr.procs[idx]
                .as_ref()
                .map(|p| p.status)
                .unwrap_or(ProcStatus::Terminated);
            match status {
                ProcStatus::Completed | ProcStatus::Terminated => {
                    break mgr.procs[idx]
                        .as_ref()
                        .map(|p| p.exit_code)
                        .unwrap_or(-1);
                }
                ProcStatus::Running => {
                    // Yield CPU while waiting
                    core::arch::asm!("hlt");
                }
            }
            // Safety timeout: if the proc never completes, break after ~10s
            if time::get_uptime_ms() - started > 10_000 {
                break -1;
            }
        }
    }
}

/// Terminate a background process.
#[no_mangle]
pub fn shell_bg_kill(proc_id: u64) -> bool {
    unsafe {
        let mgr = &mut SHELL_MANAGER;
        let idx = match mgr.find_proc(proc_id) {
            Some(i) => i,
            None => return false,
        };
        if let Some(ref mut proc) = mgr.procs[idx] {
            // Mark as terminated; the scheduler side would handle actual task
            // termination when integrated with full fork/exec.
            proc.status = ProcStatus::Terminated;
            proc.exit_code = -1;
            true
        } else {
            false
        }
    }
}

/// Return a slice of all active session IDs.
#[no_mangle]
pub fn shell_list_sessions() -> &'static [u64] {
    unsafe {
        let count = SHELL_MANAGER.collect_session_ids(&mut SESSION_ID_BUF);
        &SESSION_ID_BUF[..count]
    }
}

/// Return a slice of all process IDs.
#[no_mangle]
pub fn shell_list_procs() -> &'static [u64] {
    unsafe {
        let count = SHELL_MANAGER.collect_proc_ids(&mut PROC_ID_BUF);
        &PROC_ID_BUF[..count]
    }
}

/// Garbage-collect completed/terminated processes. Returns number cleaned.
#[no_mangle]
pub fn shell_gc() -> u32 {
    unsafe { SHELL_MANAGER.gc_procs() }
}
