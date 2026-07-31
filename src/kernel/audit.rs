//! Security Audit Logging
//! Logs security-relevant events for forensic analysis

const MAX_AUDIT_ENTRIES: usize = 256;

#[derive(Clone, Copy)]
pub struct AuditEntry {
    pub timestamp: u64,
    pub pid: u32,
    pub event_type: u8,
    pub data: [u8; 52],
}

pub static mut AUDIT_LOG: [AuditEntry; MAX_AUDIT_ENTRIES] = [AuditEntry {
    timestamp: 0,
    pid: 0,
    event_type: 0,
    data: [0u8; 52],
}; MAX_AUDIT_ENTRIES];

pub static mut AUDIT_POS: usize = 0;

pub fn log_event(event_type: u8, pid: u32, data: &[u8]) {
    unsafe {
        let ts = crate::kernel::time::get_uptime_seconds();
        let pos = AUDIT_POS % MAX_AUDIT_ENTRIES;
        AUDIT_LOG[pos].timestamp = ts;
        AUDIT_LOG[pos].pid = pid;
        AUDIT_LOG[pos].event_type = event_type;
        let copy_len = data.len().min(52);
        AUDIT_LOG[pos].data[..copy_len].copy_from_slice(&data[..copy_len]);
        AUDIT_POS += 1;
    }
}

// Event types
pub const EVT_FORK: u8 = 1;
pub const EVT_EXEC: u8 = 2;
pub const EVT_EXIT: u8 = 3;
pub const EVT_KILL: u8 = 4;
pub const EVT_OPEN: u8 = 5;
pub const EVT_WRITE: u8 = 6;
pub const EVT_MOUNT: u8 = 7;
pub const EVT_SIGNAL: u8 = 8;
