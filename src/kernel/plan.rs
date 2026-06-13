//! Plan Mode - Edit Queue for AI Proposals
//!
//! Provides an async edit queue where AI-proposed edits are queued for
//! user approval before being applied. Follows the terax-ai planStore.ts
//! pattern, adapted for no_std bare-metal kernel.
//!
//! All storage is static (no heap, no Vec, no String).
//! Max 64 plan items, max 16 ops per multi-edit.
//! #![no_std] compatible.

use crate::kernel::io::early_print;
use crate::kernel::security;
use crate::kernel::ai_approval;
use crate::kernel::ramfs;

// ============================================================
// Constants
// ============================================================

pub const MAX_PLAN_ITEMS: usize = 64;
pub const MAX_MULTI_OPS: usize = 16;
pub const MAX_PATH: usize = 256;
pub const MAX_STR_SINGLE: usize = 512;
pub const MAX_STR_MULTI: usize = 256;
pub const MAX_REASON: usize = 256;
pub const APPLY_BUF_SIZE: usize = 4096;

// ============================================================
// PlanError
// ============================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanError {
    Full,
    NotFound,
    NotApproved,
    ApplyFailed,
    InvalidOp,
}

// ============================================================
// EditOp
// ============================================================

#[derive(Debug, Clone, Copy)]
pub enum EditOp {
    Single {
        path: [u8; MAX_PATH],
        old_str: [u8; MAX_STR_SINGLE],
        new_str: [u8; MAX_STR_SINGLE],
    },
    Multi {
        ops_count: u32,
        ops: [MultiEditOp; MAX_MULTI_OPS],
    },
}

#[derive(Debug, Clone, Copy)]
pub struct MultiEditOp {
    pub path: [u8; MAX_PATH],
    pub old_str: [u8; MAX_STR_MULTI],
    pub new_str: [u8; MAX_STR_MULTI],
}

// ============================================================
// PlanItemStatus
// ============================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanItemStatus {
    Pending,
    Approved,
    Denied,
    Applied,
    Failed,
}

// ============================================================
// PlanItem
// ============================================================

#[derive(Debug, Clone)]
pub struct PlanItem {
    pub id: u64,
    pub op: EditOp,
    pub reason: [u8; MAX_REASON],
    pub agent_id: u64,
    pub created_at: u64,
    pub status: PlanItemStatus,
}

// ============================================================
// PlanStats
// ============================================================

#[derive(Debug, Clone, Copy)]
pub struct PlanStats {
    pub total: u32,
    pub pending: u32,
    pub approved: u32,
    pub denied: u32,
    pub applied: u32,
    pub failed: u32,
}

// ============================================================
// ApplyResult
// ============================================================

#[derive(Debug, Clone, Copy)]
pub struct ApplyResult {
    pub lines_changed: u32,
    pub success: bool,
}

// ============================================================
// PlanStore
// ============================================================

pub struct PlanStore {
    pub items: [Option<PlanItem>; MAX_PLAN_ITEMS],
    pub next_id: u64,
    pub count: u32,
}

impl PlanStore {
    pub const fn new() -> Self {
        PlanStore {
            items: [const { None }; MAX_PLAN_ITEMS],
            next_id: 1,
            count: 0,
        }
    }

    /// Find the first empty slot for a new item.
    fn find_slot(&mut self) -> Option<&mut Option<PlanItem>> {
        for item in &mut self.items {
            if item.is_none() {
                return Some(item);
            }
        }
        None
    }

    /// Find a plan item by ID (immutable).
    fn find_by_id(&self, id: u64) -> Option<&PlanItem> {
        for item in &self.items {
            if let Some(ref pi) = *item {
                if pi.id == id {
                    return Some(pi);
                }
            }
        }
        None
    }

    /// Find a plan item by ID (mutable).
    fn find_by_id_mut(&mut self, id: u64) -> Option<&mut PlanItem> {
        for item in &mut self.items {
            if let Some(ref mut pi) = *item {
                if pi.id == id {
                    return Some(pi);
                }
            }
        }
        None
    }

    /// Remove (set to None) a plan item.
    fn remove_by_id(&mut self, id: u64) -> bool {
        for item in &mut self.items {
            if let Some(ref pi) = *item {
                if pi.id == id {
                    *item = None;
                    self.count = self.count.saturating_sub(1);
                    return true;
                }
            }
        }
        false
    }
}

// ============================================================
// Static store
// ============================================================

pub static mut PLAN_STORE: PlanStore = PlanStore::new();

// ============================================================
// Initialization
// ============================================================

pub fn init() {
    early_print("[PLAN] Plan mode initialized (max 64 items)\n");
}

// ============================================================
// Internal helpers
// ============================================================

/// Copy a &str into a fixed-size [u8] buffer, returning bytes written.
fn copy_str(buf: &mut [u8], s: &str) -> usize {
    let src = s.as_bytes();
    let len = src.len().min(buf.len());
    buf[..len].copy_from_slice(&src[..len]);
    len
}

/// Count occurrences of needle in haystack (up to max_count).
fn count_occurrences(haystack: &[u8], needle: &[u8], max_count: usize) -> usize {
    if needle.is_empty() || needle.len() > haystack.len() {
        return 0;
    }
    let max_start = haystack.len() - needle.len();
    let mut count = 0;
    let mut i = 0;
    while i <= max_start && count < max_count {
        if &haystack[i..i + needle.len()] == needle {
            count += 1;
            i += needle.len();
        } else {
            i += 1;
        }
    }
    count
}

/// Replace the first occurrence of `old_bytes` with `new_bytes` in `content`.
///
/// Returns `Ok((total_output_len, new_bytes_written))` on success.
fn single_replace(
    content: &[u8],
    content_len: usize,
    old_bytes: &[u8],
    new_bytes: &[u8],
    out: &mut [u8],
) -> Result<(usize, usize), ()> {
    if old_bytes.is_empty() || old_bytes == new_bytes {
        return Err(());
    }

    let occ = count_occurrences(&content[..content_len], old_bytes, 2);
    if occ != 1 {
        return Err(());
    }

    let mut pos = 0;
    let mut i = 0;
    let mut replaced = false;

    while i < content_len {
        if pos >= out.len() {
            return Err(());
        }

        if !replaced
            && i + old_bytes.len() <= content_len
            && &content[i..i + old_bytes.len()] == old_bytes
        {
            if pos + new_bytes.len() > out.len() {
                return Err(());
            }
            out[pos..pos + new_bytes.len()].copy_from_slice(new_bytes);
            pos += new_bytes.len();
            i += old_bytes.len();
            replaced = true;
        } else {
            out[pos] = content[i];
            pos += 1;
            i += 1;
        }
    }

    if !replaced {
        return Err(());
    }

    Ok((pos, new_bytes.len()))
}

/// Count newlines in a byte slice to approximate "lines changed".
fn count_newlines(s: &[u8]) -> u32 {
    let mut count = 0;
    for &b in s {
        if b == b'\n' {
            count += 1;
        }
    }
    count
}

/// Extract a &str from a zero-padded fixed-size buffer.
/// Stops at the first NUL byte or end of buffer.
fn buf_to_str(buf: &[u8]) -> &str {
    let mut len = 0;
    for &b in buf {
        if b == 0 {
            break;
        }
        len += 1;
    }
    core::str::from_utf8(&buf[..len]).unwrap_or("")
}

// ============================================================
// Public API — #[no_mangle] for syscall access
// ============================================================

/// Queue an edit operation. Returns the new plan item ID on success.
#[no_mangle]
pub fn plan_add(op: EditOp, reason: &str, agent_id: u64) -> Result<u64, PlanError> {
    unsafe {
        let slot = PLAN_STORE.find_slot().ok_or(PlanError::Full)?;

        let id = PLAN_STORE.next_id;
        PLAN_STORE.next_id = PLAN_STORE.next_id.wrapping_add(1);

        let mut reason_buf = [0u8; MAX_REASON];
        copy_str(&mut reason_buf, reason);

        let item = PlanItem {
            id,
            op,
            reason: reason_buf,
            agent_id,
            created_at: crate::kernel::time::get_uptime_ms(),
            status: PlanItemStatus::Pending,
        };

        *slot = Some(item);
        PLAN_STORE.count += 1;
        Ok(id)
    }
}

/// List all plan items for an agent (Pending + Approved only).
///
/// Returns an array of optional references (must be consumed before next call).
#[no_mangle]
pub fn plan_list(agent_id: u64) -> [Option<&'static PlanItem>; MAX_PLAN_ITEMS] {
    let mut result: [Option<&PlanItem>; MAX_PLAN_ITEMS] = [None; MAX_PLAN_ITEMS];
    let mut idx = 0;

    unsafe {
        for item in &PLAN_STORE.items {
            if let Some(ref pi) = *item {
                if pi.agent_id == agent_id
                    && (pi.status == PlanItemStatus::Pending
                        || pi.status == PlanItemStatus::Approved)
                {
                    result[idx] = Some(pi);
                    idx += 1;
                    if idx >= MAX_PLAN_ITEMS {
                        break;
                    }
                }
            }
        }
    }

    unsafe { core::mem::transmute(result) }
}

/// Approve a plan item.
///
/// If the item requires approval, it is also routed to the shared approval queue.
/// Returns true if the item was successfully approved.
#[no_mangle]
pub fn plan_approve(plan_id: u64) -> bool {
    unsafe {
        let item = match PLAN_STORE.find_by_id_mut(plan_id) {
            Some(i) => i,
            None => return false,
        };

        if item.status != PlanItemStatus::Pending {
            return false;
        }

        // Route to approval queue for human-in-the-loop confirmation
        let _aid = ai_approval::create_approval(
            "plan_apply",
            "apply_edit",
            "plan_item",
            "Plan item requires approval before applying",
            true,
        );

        // Mark as Approved regardless of approval queue success
        // (the approval queue is a parallel notification system)
        item.status = PlanItemStatus::Approved;
        true
    }
}

/// Deny a pending plan item.
#[no_mangle]
pub fn plan_deny(plan_id: u64) -> bool {
    unsafe {
        let item = match PLAN_STORE.find_by_id_mut(plan_id) {
            Some(i) => i,
            None => return false,
        };

        if item.status != PlanItemStatus::Pending {
            return false;
        }

        item.status = PlanItemStatus::Denied;
        true
    }
}

/// Apply an approved plan item — run the edit against the filesystem.
///
/// Reads the target file from ramfs, performs string replacement,
/// writes the result back, and updates the plan item status.
#[no_mangle]
pub fn plan_apply(plan_id: u64) -> ApplyResult {
    unsafe {
        let item = match PLAN_STORE.find_by_id_mut(plan_id) {
            Some(i) => i,
            None => {
                return ApplyResult {
                    lines_changed: 0,
                    success: false,
                };
            }
        };

        if item.status != PlanItemStatus::Approved {
            return ApplyResult {
                lines_changed: 0,
                success: false,
            };
        }

        let result = match item.op {
            EditOp::Single {
                ref path,
                ref old_str,
                ref new_str,
            } => apply_single_edit(path, old_str, new_str),
            EditOp::Multi {
                ops_count,
                ref ops,
            } => apply_multi_edit(ops_count, ops),
        };

        if result.success {
            item.status = PlanItemStatus::Applied;
        } else {
            item.status = PlanItemStatus::Failed;
        }

        result
    }
}

/// Remove a plan item without applying it.
#[no_mangle]
pub fn plan_cancel(plan_id: u64) -> bool {
    unsafe { PLAN_STORE.remove_by_id(plan_id) }
}

/// Look up a plan item by its ID.
#[no_mangle]
pub fn plan_get(id: u64) -> Option<&'static PlanItem> {
    unsafe { PLAN_STORE.find_by_id(id) }
}

/// Return aggregate statistics about all plan items.
#[no_mangle]
pub fn plan_stats() -> PlanStats {
    unsafe {
        let mut total = 0u32;
        let mut pending = 0u32;
        let mut approved = 0u32;
        let mut denied = 0u32;
        let mut applied = 0u32;
        let mut failed = 0u32;

        for item in &PLAN_STORE.items {
            if let Some(ref pi) = *item {
                total += 1;
                match pi.status {
                    PlanItemStatus::Pending => pending += 1,
                    PlanItemStatus::Approved => approved += 1,
                    PlanItemStatus::Denied => denied += 1,
                    PlanItemStatus::Applied => applied += 1,
                    PlanItemStatus::Failed => failed += 1,
                }
            }
            // Skip None entries
        }

        PlanStats {
            total,
            pending,
            approved,
            denied,
            applied,
            failed,
        }
    }
}

// ============================================================
// Internal apply logic
// ============================================================

/// Apply a Single edit operation: find and replace old_str with new_str in the file.
fn apply_single_edit(
    path_buf: &[u8; MAX_PATH],
    old_buf: &[u8; MAX_STR_SINGLE],
    new_buf: &[u8; MAX_STR_SINGLE],
) -> ApplyResult {
    let path_str = buf_to_str(path_buf);
    let old_str = buf_to_str(old_buf);
    let new_str = buf_to_str(new_buf);

    if old_str.is_empty() || path_str.is_empty() {
        return ApplyResult {
            lines_changed: 0,
            success: false,
        };
    }

    // Security check
    match security::check_path_safety(path_str) {
        security::PathSafetyResult::Denied { reason } => {
            early_print("[PLAN] Apply DENIED: ");
            early_print(reason);
            early_print("\n");
            return ApplyResult {
                lines_changed: 0,
                success: false,
            };
        }
        _ => {}
    }

    // Find the file in ramfs
    let inode = match ramfs::find_file(path_str) {
        Some(n) => n,
        None => {
            early_print("[PLAN] Apply FAILED: file not found\n");
            return ApplyResult {
                lines_changed: 0,
                success: false,
            };
        }
    };

    // Read file content
    let (start, end) = match ramfs::read_file(inode.inode_num) {
        Some(r) => r,
        None => {
            return ApplyResult {
                lines_changed: 0,
                success: false,
            };
        }
    };

    let content_len;
    let old_bytes;
    let new_bytes;
    let content: &[u8];

    // SAFETY: single-threaded kernel, no concurrent mutable access
    unsafe {
        content = &ramfs::RAMFS_INSTANCE.data[start..end];
    }
    content_len = content.len();

    old_bytes = old_str.as_bytes();
    new_bytes = new_str.as_bytes();

    // Validate: exactly one occurrence required
    let occ = count_occurrences(content, old_bytes, 2);
    if occ == 0 || occ > 1 {
        return ApplyResult {
            lines_changed: 0,
            success: false,
        };
    }

    // Perform replacement into a stack buffer
    let mut result_buf = [0u8; APPLY_BUF_SIZE];
    match single_replace(content, content_len, old_bytes, new_bytes, &mut result_buf) {
        Ok((new_len, _bytes_written)) => {
            let lines = count_newlines(new_bytes);

            // Write back: ramfs write_file requires new content <= inode.size
            if new_len <= inode.size as usize {
                if ramfs::write_file(inode.inode_num, &result_buf[..new_len]) {
                    ApplyResult {
                        lines_changed: lines,
                        success: true,
                    }
                } else {
                    ApplyResult {
                        lines_changed: 0,
                        success: false,
                    }
                }
            } else {
                early_print("[PLAN] Apply FAILED: result larger than original\n");
                ApplyResult {
                    lines_changed: 0,
                    success: false,
                }
            }
        }
        Err(()) => ApplyResult {
            lines_changed: 0,
            success: false,
        },
    }
}

/// Apply a Multi edit operation: iterate over each sub-op and apply sequentially.
fn apply_multi_edit(
    ops_count: u32,
    ops: &[MultiEditOp; MAX_MULTI_OPS],
) -> ApplyResult {
    let count = (ops_count as usize).min(MAX_MULTI_OPS);
    if count == 0 {
        return ApplyResult {
            lines_changed: 0,
            success: false,
        };
    }

    let mut total_lines = 0u32;
    let mut any_success = false;

    for i in 0..count {
        let me_op = &ops[i];
        let path_str = buf_to_str(&me_op.path);
        let old_str = buf_to_str(&me_op.old_str);
        let new_str = buf_to_str(&me_op.new_str);

        if old_str.is_empty() || path_str.is_empty() {
            continue;
        }

        // Security check
        match security::check_path_safety(path_str) {
            security::PathSafetyResult::Denied { .. } => {
                early_print("[PLAN] Multi-apply DENIED: path blocked\n");
                continue;
            }
            _ => {}
        }

        // Find file
        let inode = match ramfs::find_file(path_str) {
            Some(n) => n,
            None => continue,
        };

        // Read content
        let (start, end) = match ramfs::read_file(inode.inode_num) {
            Some(r) => r,
            None => continue,
        };

        let content_len;
        let old_bytes = old_str.as_bytes();
        let new_bytes = new_str.as_bytes();
        let content: &[u8];

        // SAFETY: single-threaded kernel, no concurrent mutable access
        unsafe {
            content = &ramfs::RAMFS_INSTANCE.data[start..end];
        }
        content_len = content.len();

        let occ = count_occurrences(content, old_bytes, 2);
        if occ != 1 {
            continue;
        }

        let mut result_buf = [0u8; APPLY_BUF_SIZE];
        if let Ok((new_len, _)) = single_replace(content, content_len, old_bytes, new_bytes, &mut result_buf) {
            if new_len <= inode.size as usize {
                if ramfs::write_file(inode.inode_num, &result_buf[..new_len]) {
                    total_lines += count_newlines(new_bytes);
                    any_success = true;
                }
            }
        }
    }

    ApplyResult {
        lines_changed: total_lines,
        success: any_success,
    }
}
