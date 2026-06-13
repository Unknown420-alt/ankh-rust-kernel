//! AI Approval Queue - Manage pending action approvals
//!
//! Inspired by TERAX's approval flow for dangerous operations.

use crate::kernel::io::early_print;

pub const MAX_APPROVAL_QUEUE: usize = 32;
pub const MAX_AGENT_APPROVALS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Denied,
    Expired,
}

#[derive(Debug, Clone)]
pub struct ApprovalRequest {
    pub id: u64,
    pub tool_name: &'static str,
    pub action: &'static str,
    pub target: &'static str,
    pub details: &'static str,
    pub dangerous: bool,
    pub status: ApprovalStatus,
}

impl ApprovalRequest {
    pub fn new(
        id: u64,
        tool_name: &'static str,
        action: &'static str,
        target: &'static str,
        details: &'static str,
        dangerous: bool,
    ) -> Self {
        ApprovalRequest {
            id,
            tool_name,
            action,
            target,
            details,
            dangerous,
            status: ApprovalStatus::Pending,
        }
    }
}

pub struct ApprovalQueue {
    requests: [Option<ApprovalRequest>; MAX_APPROVAL_QUEUE],
    next_id: u64,
    count: usize,
}

impl ApprovalQueue {
    pub const fn new() -> Self {
        ApprovalQueue {
            requests: [const { None }; MAX_APPROVAL_QUEUE],
            next_id: 1,
            count: 0,
        }
    }

    pub fn push(&mut self, request: ApprovalRequest) -> Option<u64> {
        if self.count >= MAX_APPROVAL_QUEUE {
            return None;
        }

        for i in 0..MAX_APPROVAL_QUEUE {
            if self.requests[i].is_none() {
                self.requests[i] = Some(request);
                self.count += 1;
                return Some(self.next_id);
            }
        }
        None
    }

    pub fn approve(&mut self, id: u64) -> bool {
        for i in 0..MAX_APPROVAL_QUEUE {
            if let Some(ref mut req) = self.requests[i] {
                if req.id == id && req.status == ApprovalStatus::Pending {
                    req.status = ApprovalStatus::Approved;
                    return true;
                }
            }
        }
        false
    }

    pub fn deny(&mut self, id: u64) -> bool {
        for i in 0..MAX_APPROVAL_QUEUE {
            if let Some(ref mut req) = self.requests[i] {
                if req.id == id && req.status == ApprovalStatus::Pending {
                    req.status = ApprovalStatus::Denied;
                    return true;
                }
            }
        }
        false
    }

    pub fn get(&self, id: u64) -> Option<&ApprovalRequest> {
        for i in 0..MAX_APPROVAL_QUEUE {
            if let Some(ref req) = self.requests[i] {
                if req.id == id {
                    return Some(req);
                }
            }
        }
        None
    }

    pub fn get_pending(&self) -> usize {
        let mut pending = 0;
        for i in 0..MAX_APPROVAL_QUEUE {
            if let Some(ref req) = self.requests[i] {
                if req.status == ApprovalStatus::Pending {
                    pending += 1;
                }
            }
        }
        pending
    }

    pub fn pending_requests(&self) -> [&ApprovalRequest; MAX_APPROVAL_QUEUE] {
        let mut result: [Option<&ApprovalRequest>; MAX_APPROVAL_QUEUE] = [None; MAX_APPROVAL_QUEUE];
        let mut idx = 0;

        for i in 0..MAX_APPROVAL_QUEUE {
            if let Some(ref req) = self.requests[i] {
                if req.status == ApprovalStatus::Pending {
                    result[idx] = Some(req);
                    idx += 1;
                }
            }
        }

        unsafe {
            core::mem::transmute(result)
        }
    }

    pub fn clear_expired(&mut self) {
        for i in 0..MAX_APPROVAL_QUEUE {
            if let Some(ref mut req) = self.requests[i] {
                if req.status == ApprovalStatus::Pending && req.dangerous {
                    req.status = ApprovalStatus::Expired;
                }
            }
        }
    }
}

pub static mut APPROVAL_QUEUE: ApprovalQueue = ApprovalQueue::new();

pub fn init() {
    early_print("[APPROVAL] Queue system initialized (max 16 pending)\n");
}

fn print_u64(n: u64) {
    if n == 0 {
        early_print("0");
        return;
    }
    let mut buf = [0u8; 32];
    let mut pos = 31;
    let mut v = n;
    while v > 0 {
        pos -= 1;
        buf[pos] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    early_print(core::str::from_utf8(&buf[pos..]).unwrap_or("0"));
}

pub fn create_approval(
    tool_name: &'static str,
    action: &'static str,
    target: &'static str,
    details: &'static str,
    dangerous: bool,
) -> Option<u64> {
    unsafe {
        let id = APPROVAL_QUEUE.next_id;
        let request = ApprovalRequest::new(id, tool_name, action, target, details, dangerous);
        APPROVAL_QUEUE.next_id += 1;
        APPROVAL_QUEUE.push(request)
    }
}

pub fn approve_action(id: u64) -> bool {
    unsafe { APPROVAL_QUEUE.approve(id) }
}

pub fn deny_action(id: u64) -> bool {
    unsafe { APPROVAL_QUEUE.deny(id) }
}

pub fn is_approved(id: u64) -> bool {
    unsafe {
        if let Some(req) = APPROVAL_QUEUE.get(id) {
            req.status == ApprovalStatus::Approved
        } else {
            false
        }
    }
}

pub fn pending_count() -> usize {
    unsafe { APPROVAL_QUEUE.get_pending() }
}

pub fn list_pending() -> [&'static ApprovalRequest; MAX_APPROVAL_QUEUE] {
    unsafe { APPROVAL_QUEUE.pending_requests() }
}

// ============================================================
// Agent Approval Integration — wired from ai_tools.rs
// ============================================================

/// Dangerous tool variants — each maps to a tool name that requires
/// human approval before execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DangerousTool {
    EditFile,
    WriteFile,
    MultiEdit,
    Exec,
    SubagentSpawn,
    Terminal,
}

impl DangerousTool {
    /// Map a tool name string to its DangerousTool variant.
    /// Returns None for tools that never require approval.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "edit_file" => Some(DangerousTool::EditFile),
            "write_file" => Some(DangerousTool::WriteFile),
            "multi_edit" => Some(DangerousTool::MultiEdit),
            "run_command" => Some(DangerousTool::Exec),
            "subagent_spawn" => Some(DangerousTool::SubagentSpawn),
            "terminal" => Some(DangerousTool::Terminal),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            DangerousTool::EditFile => "edit_file",
            DangerousTool::WriteFile => "write_file",
            DangerousTool::MultiEdit => "multi_edit",
            DangerousTool::Exec => "run_command",
            DangerousTool::SubagentSpawn => "subagent_spawn",
            DangerousTool::Terminal => "terminal",
        }
    }
}

/// Context passed along with an approval request so the human
/// (or supervising agent) can make an informed decision.
#[derive(Debug, Clone)]
pub struct ApprovalContext {
    pub tool: DangerousTool,
    pub reason: [u8; 256],
    pub reason_len: usize,
    pub calling_agent: u64,
    pub tool_args: [u8; 512],
    pub tool_args_len: usize,
}

/// Internal storage entry that pairs an ApprovalRequest (in the
/// existing queue) with the dynamic context fields that cannot
/// be represented in the original &'static str based struct.
#[derive(Debug, Clone)]
struct AgentApprovalEntry {
    approval_id: u64,
    tool: DangerousTool,
    reason: [u8; 256],
    reason_len: usize,
    calling_agent: u64,
    tool_args: [u8; 512],
    tool_args_len: usize,
}

/// Secondary static storage for agent-specific approval context.
static mut AGENT_APPROVALS: [Option<AgentApprovalEntry>; MAX_AGENT_APPROVALS] = [const { None }; MAX_AGENT_APPROVALS];

/// Queue a new agent approval request.
///
/// Creates both the backward-compatible `ApprovalRequest` (visible to
/// the existing `list_pending` / `approve_action` helpers) and an
/// internal `AgentApprovalEntry` that carries the dynamic context.
///
/// Returns the approval ID that the caller should use to poll the
/// decision.
pub fn request_approval(ctx: ApprovalContext) -> u64 {
    unsafe {
        let id = APPROVAL_QUEUE.next_id;
        APPROVAL_QUEUE.next_id += 1;

        // Create the backward-compatible ApprovalRequest
        let tool_name = ctx.tool.as_str();
        let request = ApprovalRequest::new(
            id,
            tool_name,
            "execute",
            tool_name,
            "Agent tool requires human approval",
            true,
        );

        // Push into the existing queue
        for i in 0..MAX_APPROVAL_QUEUE {
            if APPROVAL_QUEUE.requests[i].is_none() {
                APPROVAL_QUEUE.requests[i] = Some(request);
                APPROVAL_QUEUE.count += 1;
                break;
            }
        }

        // Store the extended context
        for i in 0..MAX_AGENT_APPROVALS {
            if AGENT_APPROVALS[i].is_none() {
                AGENT_APPROVALS[i] = Some(AgentApprovalEntry {
                    approval_id: id,
                    tool: ctx.tool,
                    reason: ctx.reason,
                    reason_len: ctx.reason_len,
                    calling_agent: ctx.calling_agent,
                    tool_args: ctx.tool_args,
                    tool_args_len: ctx.tool_args_len,
                });
                break;
            }
        }

        id
    }
}

/// Return all pending `ApprovalRequest` references belonging to a
/// specific agent.
///
/// Follows the same transmute pattern used by `pending_requests()`.
pub fn get_pending_approvals(agent_id: u64) -> [&'static ApprovalRequest; MAX_AGENT_APPROVALS] {
    unsafe {
        let mut result: [Option<&'static ApprovalRequest>; MAX_AGENT_APPROVALS] =
            [None; MAX_AGENT_APPROVALS];
        let mut idx = 0;

        // Walk the agent-approval entries and cross-reference with the
        // main approval-queue by `approval_id`.
        for i in 0..MAX_AGENT_APPROVALS {
            if idx >= MAX_AGENT_APPROVALS {
                break;
            }
            if let Some(ref entry) = AGENT_APPROVALS[i] {
                if entry.calling_agent == agent_id {
                    // Find the matching ApprovalRequest in the main queue
                    for j in 0..MAX_APPROVAL_QUEUE {
                        if let Some(ref req) = APPROVAL_QUEUE.requests[j] {
                            if req.id == entry.approval_id && req.status == ApprovalStatus::Pending
                            {
                                result[idx] = Some(req);
                                idx += 1;
                                break;
                            }
                        }
                    }
                }
            }
        }

        core::mem::transmute(result)
    }
}

/// Approve a pending request, verifying it belongs to the calling
/// agent.
pub fn approve_request(id: u64, agent_id: u64) -> bool {
    unsafe {
        // Verify ownership
        let mut owned = false;
        for i in 0..MAX_AGENT_APPROVALS {
            if let Some(ref entry) = AGENT_APPROVALS[i] {
                if entry.approval_id == id && entry.calling_agent == agent_id {
                    owned = true;
                    break;
                }
            }
        }
        if !owned {
            return false;
        }
        APPROVAL_QUEUE.approve(id)
    }
}

/// Deny a pending request, verifying it belongs to the calling
/// agent.
pub fn deny_request(id: u64, agent_id: u64) -> bool {
    unsafe {
        let mut owned = false;
        for i in 0..MAX_AGENT_APPROVALS {
            if let Some(ref entry) = AGENT_APPROVALS[i] {
                if entry.approval_id == id && entry.calling_agent == agent_id {
                    owned = true;
                    break;
                }
            }
        }
        if !owned {
            return false;
        }
        APPROVAL_QUEUE.deny(id)
    }
}

/// Check whether a request has been resolved (approved or denied).
pub fn is_resolved(id: u64) -> bool {
    unsafe {
        if let Some(req) = APPROVAL_QUEUE.get(id) {
            req.status == ApprovalStatus::Approved || req.status == ApprovalStatus::Denied
        } else {
            false
        }
    }
}

/// Check whether a request was denied.
pub fn is_denied(id: u64) -> bool {
    unsafe {
        if let Some(req) = APPROVAL_QUEUE.get(id) {
            req.status == ApprovalStatus::Denied
        } else {
            false
        }
    }
}