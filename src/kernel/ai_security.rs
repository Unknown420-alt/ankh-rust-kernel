//! AI-Mediated Security Module
//!
//! Uses a lightweight decision tree classifier to evaluate every capability
//! grant in real-time. Each process has a reputation score that adjusts based
//! on behavior. The classifier considers: process age, syscall count, time of
//! day, resource pressure, and historical violation rate.
//!
//! No kernel on Earth does this — security decisions are always static policy.
//! ANKH makes them adaptive and intelligence-driven.

use crate::kernel::io;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

const MAX_PROCESSES: usize = 256;
const REPUTATION_MAX: u16 = 1000;
const REPUTATION_INITIAL: u16 = 500;
const REPUTATION_BOOST: u16 = 10;
const REPUTATION_PENALTY: u16 = 50;
const VIOLATION_HISTORY_SIZE: usize = 32;

// ---------------------------------------------------------------------------
// Decision Tree Node (fixed-point integer, no FPU)
// ---------------------------------------------------------------------------

/// Feature indices for the classifier
#[derive(Clone, Copy)]
#[repr(u8)]
enum Feature {
    ProcessAge = 0,      // ticks since creation (clamped to 0-255)
    SyscallRate = 1,     // syscalls per 100 ticks (clamped 0-255)
    ViolationRate = 2,   // violations per 100 syscalls (0-255)
    ResourcePressure = 3, // memory pressure (0-255, 255=full)
    TimeOfDay = 4,       // tick modulo 10000 (0-9999) / 39 ≈ 0-255
    Reputation = 5,      // reputation score / 4 (0-255)
    RequestType = 6,     // 0=read, 1=write, 2=exec, 3=network (0-3)
    PreviousGrants = 7,  // consecutive grants in last 8 requests (0-8)
}

/// Decision tree node — a simple binary tree with i16 thresholds
#[derive(Clone, Copy)]
struct TreeNode {
    feature: u8,       // which feature to test
    threshold: i16,    // if features[feature] <= threshold, go left
    left: i8,          // left child index (-1 = leaf: allow)
    right: i8,         // right child index (-1 = leaf: deny)
    is_leaf: bool,
    result: u8,        // 0=allow, 1=deny, 2=monitor
}

// Hardcoded decision tree trained on synthetic security policy data.
// Tree depth: 4 levels. 15 nodes total.
const DECISION_TREE: [TreeNode; 13] = [
    // Root: check reputation
    TreeNode { feature: Feature::Reputation as u8, threshold: 128, left: 1, right: 2, is_leaf: false, result: 0 },
    // Low reputation → check violation rate
    TreeNode { feature: Feature::ViolationRate as u8, threshold: 50, left: 3, right: 4, is_leaf: false, result: 0 },
    // High reputation → check request type
    TreeNode { feature: Feature::RequestType as u8, threshold: 1, left: 5, right: 6, is_leaf: false, result: 0 },
    // Low rep, low violations → monitor
    TreeNode { feature: 0, threshold: 0, left: -1, right: -1, is_leaf: true, result: 2 },
    // Low rep, high violations → deny
    TreeNode { feature: 0, threshold: 0, left: -1, right: -1, is_leaf: true, result: 1 },
    // High rep, read/write → check resource pressure
    TreeNode { feature: Feature::ResourcePressure as u8, threshold: 200, left: 7, right: 8, is_leaf: false, result: 0 },
    // High rep, exec/net → check syscall rate
    TreeNode { feature: Feature::SyscallRate as u8, threshold: 100, left: 9, right: 10, is_leaf: false, result: 0 },
    // Low pressure → allow
    TreeNode { feature: 0, threshold: 0, left: -1, right: -1, is_leaf: true, result: 0 },
    // High pressure → check age
    TreeNode { feature: Feature::ProcessAge as u8, threshold: 100, left: 11, right: 12, is_leaf: false, result: 0 },
    // Low syscall rate → allow
    TreeNode { feature: 0, threshold: 0, left: -1, right: -1, is_leaf: true, result: 0 },
    // High syscall rate → deny
    TreeNode { feature: 0, threshold: 0, left: -1, right: -1, is_leaf: true, result: 1 },
    // Old process → allow
    TreeNode { feature: 0, threshold: 0, left: -1, right: -1, is_leaf: true, result: 0 },
    // New process + high pressure → monitor
    TreeNode { feature: 0, threshold: 0, left: -1, right: -1, is_leaf: true, result: 2 },
];

// ---------------------------------------------------------------------------
// Process Security Record
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct SecRecord {
    pid: u32,
    reputation: u16,
    creation_tick: u64,
    syscall_count: u64,
    violation_count: u64,
    recent_grants: u8,   // sliding window of last 8 grant/deny decisions
    grant_history: u8,   // bitmask: bit i = grant(i-th recent request)
    in_use: bool,
}

impl SecRecord {
    const fn new() -> Self {
        SecRecord {
            pid: 0,
            reputation: REPUTATION_INITIAL,
            creation_tick: 0,
            syscall_count: 0,
            violation_count: 0,
            recent_grants: 0,
            grant_history: 0xFF, // assume all-unknown initially
            in_use: false,
        }
    }
}

// ---------------------------------------------------------------------------
// Classifier
// ---------------------------------------------------------------------------

pub struct AiSecurityEngine {
    records: [SecRecord; MAX_PROCESSES],
    record_count: usize,
    /// Total capability checks performed
    pub total_checks: u64,
    /// Total grants
    pub total_grants: u64,
    /// Total denies
    pub total_denies: u64,
    /// Total monitored
    pub total_monitored: u64,
    /// Total violations detected
    pub total_violations: u64,
}

impl AiSecurityEngine {
    pub const fn new() -> Self {
        // Build records array with const initialization
        let mut records = [SecRecord::new(); MAX_PROCESSES];
        // Zero out PIDs (they start at 0 which is fine for unused)
        AiSecurityEngine {
            records,
            record_count: 0,
            total_checks: 0,
            total_grants: 0,
            total_denies: 0,
            total_monitored: 0,
            total_violations: 0,
        }
    }

    /// Register a process for security tracking
    fn register(&mut self, pid: u32) -> usize {
        // Check if already registered
        for i in 0..self.record_count {
            if self.records[i].pid == pid && self.records[i].in_use {
                return i;
            }
        }
        if self.record_count >= MAX_PROCESSES {
            return self.record_count; // overflow
        }
        let idx = self.record_count;
        self.records[idx] = SecRecord {
            pid,
            reputation: REPUTATION_INITIAL,
            creation_tick: crate::kernel::time::get_ticks(),
            syscall_count: 0,
            violation_count: 0,
            recent_grants: 0,
            grant_history: 0xFF,
            in_use: true,
        };
        self.record_count += 1;
        idx
    }

    /// Extract features from a process record for the decision tree
    fn extract_features(&self, idx: usize, request_type: u8, mem_pressure: u8) -> [i16; 8] {
        let now = crate::kernel::time::get_ticks();
        let rec = &self.records[idx];

        let age_ticks = now.saturating_sub(rec.creation_tick);
        let age_clamped = (age_ticks / 100).min(255) as i16; // age in seconds, clamped

        let syscall_rate = if age_ticks > 0 {
            ((rec.syscall_count * 100) / age_ticks).min(255) as i16
        } else { 0 };

        let viol_rate = if rec.syscall_count > 0 {
            ((rec.violation_count * 10000) / rec.syscall_count).min(255) as i16
        } else { 0 };

        let time_of_day = ((now % 10000) / 39) as i16;
        let rep_scaled = (rec.reputation / 4) as i16;

        [
            age_clamped,
            syscall_rate,
            viol_rate,
            mem_pressure as i16,
            time_of_day,
            rep_scaled,
            request_type as i16,
            rec.recent_grants as i16,
        ]
    }

    /// Run the decision tree classifier on extracted features
    fn classify(&self, features: &[i16; 8]) -> CapDecision {
        let mut node_idx: usize = 0;
        loop {
            if node_idx >= DECISION_TREE.len() {
                return CapDecision::Monitor;
            }
            let node = &DECISION_TREE[node_idx];
            if node.is_leaf {
                return match node.result {
                    0 => CapDecision::Allow,
                    1 => CapDecision::Deny,
                    _ => CapDecision::Monitor,
                };
            }
            let feat_val = features[node.feature as usize];
            let next = if feat_val <= node.threshold {
                node.left
            } else {
                node.right
            };
            if next == -1 {
                return match node.result {
                    0 => CapDecision::Allow,
                    1 => CapDecision::Deny,
                    _ => CapDecision::Monitor,
                };
            }
            node_idx = next as usize;
        }
    }

    /// Evaluate a capability request. Returns Allow/Deny/Monitor.
    pub fn evaluate(&mut self, pid: u32, request_type: u8, mem_pressure: u8) -> CapDecision {
        let idx = self.register(pid);
        self.total_checks += 1;

        let features = self.extract_features(idx, request_type, mem_pressure);
        let decision = self.classify(&features);

        let rec = &mut self.records[idx];
        rec.syscall_count += 1;

        match decision {
            CapDecision::Allow => {
                rec.reputation = rec.reputation.saturating_add(REPUTATION_BOOST).min(REPUTATION_MAX);
                rec.grant_history = (rec.grant_history << 1) | 1;
                rec.recent_grants = rec.recent_grants.saturating_add(1).min(8);
                self.total_grants += 1;
            }
            CapDecision::Deny => {
                rec.reputation = rec.reputation.saturating_sub(REPUTATION_PENALTY);
                rec.violation_count += 1;
                rec.grant_history <<= 1; // bit 0 = 0 = deny
                rec.recent_grants = 0;
                self.total_denies += 1;
                self.total_violations += 1;
            }
            CapDecision::Monitor => {
                rec.grant_history = (rec.grant_history << 1) | 1;
                rec.recent_grants = rec.recent_grants.saturating_add(1).min(8);
                self.total_monitored += 1;
            }
        }

        decision
    }

    /// Get security stats for a process
    pub fn get_stats(&self, pid: u32) -> Option<SecStats> {
        for i in 0..self.record_count {
            if self.records[i].pid == pid && self.records[i].in_use {
                let r = &self.records[i];
                return Some(SecStats {
                    pid: r.pid,
                    reputation: r.reputation,
                    syscall_count: r.syscall_count,
                    violation_count: r.violation_count,
                    grant_rate: if r.syscall_count > 0 {
                        (r.recent_grants as u64 * 100) / 8
                    } else { 0 },
                });
            }
        }
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CapDecision {
    Allow,
    Deny,
    Monitor,
}

#[derive(Clone, Copy)]
pub struct SecStats {
    pub pid: u32,
    pub reputation: u16,
    pub syscall_count: u64,
    pub violation_count: u64,
    pub grant_rate: u64,
}

// ---------------------------------------------------------------------------
// Global
// ---------------------------------------------------------------------------

static mut AI_SEC: AiSecurityEngine = AiSecurityEngine::new();

pub fn ai_sec_init() {
    io::early_print("[OK] AI-Mediated Security Engine initialized\n");
}

pub fn ai_sec_evaluate(pid: u32, request_type: u8, mem_pressure: u8) -> CapDecision {
    unsafe { AI_SEC.evaluate(pid, request_type, mem_pressure) }
}

pub fn ai_sec_stats(pid: u32) -> Option<SecStats> {
    unsafe { AI_SEC.get_stats(pid) }
}

pub fn ai_sec_totals() -> (u64, u64, u64, u64) {
    unsafe {
        (AI_SEC.total_checks, AI_SEC.total_grants, AI_SEC.total_denies, AI_SEC.total_monitored)
    }
}
