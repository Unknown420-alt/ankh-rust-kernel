//! Security module - Path deny-list and security utilities
//!
//! Inspired by TERAX's security deny-list for sensitive paths.

use crate::kernel::io::early_print;

pub const DENY_PATTERN_COUNT: usize = 16;
pub const MAX_DENY_LEN: usize = 32;

static DENY_PATTERNS: [&str; DENY_PATTERN_COUNT] = [
    ".env",
    ".ssh",
    "credentials",
    "secrets",
    ".git/config",
    "password",
    "token",
    "key",
    "auth",
    "private",
    ".bash_history",
    ".htaccess",
    ".htpasswd",
    "passwd",
    "shadow",
    ".netrc",
];

static mut DENY_COUNT: usize = DENY_PATTERN_COUNT;

pub fn init() {
    unsafe { DENY_COUNT = DENY_PATTERN_COUNT; }
    early_print("[SECURITY] Deny-list initialized with ");
    print_usize(DENY_PATTERN_COUNT);
    early_print(" patterns\n");
    init_default_rules();
    early_print("[SECURITY] Shell command approval initialized with ");
    unsafe { print_usize(SHELL_MANAGER.count as usize); }
    early_print(" rules\n");
}

fn print_usize(n: usize) {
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

pub fn is_denied_path(path: &str) -> bool {
    for i in 0..DENY_PATTERN_COUNT {
        let pattern = unsafe { DENY_PATTERNS.get_unchecked(i) };
        let mut path_chars = path.as_bytes();
        let mut pattern_chars = pattern.as_bytes();
        if path_chars.len() >= pattern_chars.len() {
            let mut matches = true;
            for j in 0..pattern_chars.len() {
                let pc = pattern_chars[j];
                let pc_lower = if pc >= b'A' && pc <= b'Z' { pc + 32 } else { pc };
                let tc = path_chars[j];
                let tc_lower = if tc >= b'A' && tc <= b'Z' { tc + 32 } else { tc };
                if pc_lower != tc_lower {
                    matches = false;
                    break;
                }
            }
            if matches {
                return true;
            }
        }
    }
    false
}

pub fn check_path_safety(path: &str) -> PathSafetyResult {
    if is_denied_path(path) {
        return PathSafetyResult::Denied {
            reason: "Path matches security deny-list",
        };
    }

    if path.contains("..") {
        return PathSafetyResult::Denied {
            reason: "Path traversal detected (..)",
        };
    }

    if path.starts_with("/etc") || path.starts_with("/sys") || path.starts_with("/proc") {
        return PathSafetyResult::Denied {
            reason: "System directories not accessible",
        };
    }

    PathSafetyResult::Safe
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathSafetyResult {
    Safe,
    Denied { reason: &'static str },
    Warning { message: &'static str },
}

impl PathSafetyResult {
    pub fn is_safe(&self) -> bool {
        matches!(self, PathSafetyResult::Safe)
    }

    pub fn is_denied(&self) -> bool {
        matches!(self, PathSafetyResult::Denied { .. })
    }
}

pub fn sanitize_filename(name: &str) -> bool {
    if name.is_empty() || name.len() > 255 {
        return false;
    }

    for c in name.chars() {
        if c == '/' || c == '\\' || c == '\0' || c == ':' || c == '*' || c == '?' || c == '"' || c == '<' || c == '>' || c == '|' {
            return false;
        }
    }
    true
}

pub fn check_content_safety(content: &str) -> bool {
    let dangerous = ["rm -rf", "format", "del /f", "mkfs", "dd if="];
    for pattern in dangerous {
        if content.contains(pattern) {
            return false;
        }
    }
    true
}

// ============================================================
// Shell Command Approval System
// ============================================================

/// Approval identifier type for shell command approval requests.
pub type ApprovalId = u64;

/// Danger level classification for shell commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellDangerLevel {
    /// Read-only, safe commands (e.g. ls, grep, find)
    Safe,
    /// File writes, benign tools (e.g. cp, mv, npm)
    Moderate,
    /// Destructive, network, system modification (e.g. curl, chmod)
    Dangerous,
    /// Arbitrary code execution, admin operations (e.g. rm, dd, mkfs)
    Critical,
}

/// Profile metadata for a known shell command.
#[repr(C)]
pub struct ShellCommandProfile {
    pub command: [u8; 64],           // null-terminated command name
    pub danger_level: ShellDangerLevel,
    pub requires_approval: bool,
    pub approval_context_hint: [u8; 128], // human-readable reason template
}

/// A rule for shell command approval, stored in the security manager.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct ShellApprovalRule {
    pub id: u64,
    pub command_pattern: [u8; 64],   // null-terminated (exact match)
    pub danger_level: ShellDangerLevel,
    pub auto_approve: bool,          // true = skip approval
    pub description: [u8; 128],      // human-readable description
}

impl ShellApprovalRule {
    /// Create an empty/invalid rule (id == 0).
    pub const fn empty() -> Self {
        ShellApprovalRule {
            id: 0,
            command_pattern: [0u8; 64],
            danger_level: ShellDangerLevel::Safe,
            auto_approve: false,
            description: [0u8; 128],
        }
    }

    /// Check if this is an empty/uninitialized rule.
    pub fn is_empty(&self) -> bool {
        self.id == 0
    }
}

/// Errors that can occur during shell security rule management.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellSecurityError {
    /// Rule storage is full (max 32 rules).
    RulesFull,
    /// No rule found with the given ID.
    RuleNotFound,
    /// Command name is empty or too long (max 63 chars).
    InvalidCommand,
}

/// Maximum number of shell approval rules.
const MAX_SHELL_RULES: usize = 32;

/// Static shell security manager — manages approval rules and batch mode.
pub struct ShellSecurityManager {
    pub rules: [ShellApprovalRule; MAX_SHELL_RULES],
    pub default_danger_level: ShellDangerLevel,
    pub count: u8,
    pub next_id: u64,
    /// When true, commands at Safe/Moderate level skip approval.
    pub batch_auto_approve: bool,
}

impl ShellSecurityManager {
    pub const fn new() -> Self {
        ShellSecurityManager {
            rules: [ShellApprovalRule::empty(); MAX_SHELL_RULES],
            default_danger_level: ShellDangerLevel::Moderate,
            count: 0,
            next_id: 1,
            batch_auto_approve: false,
        }
    }
}

/// The global shell security manager instance.
static mut SHELL_MANAGER: ShellSecurityManager = ShellSecurityManager::new();

// ------------------------------------------------------------------
// Internal helpers
// ------------------------------------------------------------------

/// Copy a `&str` into a fixed-size byte array with null termination.
fn str_to_fixed(src: &str, dst: &mut [u8]) {
    let len = src.len().min(dst.len() - 1);
    let src_bytes = src.as_bytes();
    dst[..len].copy_from_slice(&src_bytes[..len]);
    dst[len] = 0;
}

/// Compare a null-terminated `[u8; 64]` pattern against a command string
/// (case-insensitive ASCII).
fn matches_command(pattern: &[u8; 64], cmd: &str) -> bool {
    let cmd_bytes = cmd.as_bytes();
    for (i, &pb) in pattern.iter().enumerate() {
        if pb == 0 {
            // Reached end of pattern — cmd must also be at this length
            return i == cmd_bytes.len();
        }
        if i >= cmd_bytes.len() {
            return false;
        }
        let cb = cmd_bytes[i];
        let pb_lower = if pb >= b'A' && pb <= b'Z' { pb + 32 } else { pb };
        let cb_lower = if cb >= b'A' && cb <= b'Z' { cb + 32 } else { cb };
        if pb_lower != cb_lower {
            return false;
        }
    }
    // Pattern is full 64 bytes (no null) — cmd must be exactly 64 bytes
    cmd_bytes.len() == 64
}

/// Look up a rule by command name (exact match, case-insensitive).
/// Returns the index in `SHELL_MANAGER.rules` or `None`.
fn find_rule_by_command(command: &str) -> Option<usize> {
    unsafe {
        for i in 0..SHELL_MANAGER.count as usize {
            if matches_command(&SHELL_MANAGER.rules[i].command_pattern, command) {
                return Some(i);
            }
        }
    }
    None
}

// ------------------------------------------------------------------
// Default rule initialization
// ------------------------------------------------------------------

/// Populate `SHELL_MANAGER` with the built-in default command rules.
fn init_default_rules() {
    // (command, danger_level, auto_approve, description)
    struct DefaultRule {
        cmd: &'static str,
        level: ShellDangerLevel,
        auto: bool,
        desc: &'static str,
    }

    const DEFAULTS: &[DefaultRule] = &[
        DefaultRule { cmd: "rm",     level: ShellDangerLevel::Critical, auto: false, desc: "Remove files/directories — permanently deletes data" },
        DefaultRule { cmd: "del",    level: ShellDangerLevel::Critical, auto: false, desc: "Delete files — permanent removal" },
        DefaultRule { cmd: "rd",     level: ShellDangerLevel::Critical, auto: false, desc: "Remove directory — permanent deletion" },
        DefaultRule { cmd: "mkfs",   level: ShellDangerLevel::Critical, auto: false, desc: "Format/make filesystem — destructive operation" },
        DefaultRule { cmd: "dd",     level: ShellDangerLevel::Critical, auto: false, desc: "Disk duplication — can overwrite entire disk" },
        DefaultRule { cmd: "fdisk",  level: ShellDangerLevel::Critical, auto: false, desc: "Partition table manipulation — system critical" },
        DefaultRule { cmd: "curl",   level: ShellDangerLevel::Dangerous, auto: false, desc: "Network data transfer — external data source" },
        DefaultRule { cmd: "wget",   level: ShellDangerLevel::Dangerous, auto: false, desc: "Network downloader — external data source" },
        DefaultRule { cmd: "nc",     level: ShellDangerLevel::Dangerous, auto: false, desc: "Netcat — raw network I/O" },
        DefaultRule { cmd: "chmod",  level: ShellDangerLevel::Dangerous, auto: false, desc: "Change file permissions — security impact" },
        DefaultRule { cmd: "chown",  level: ShellDangerLevel::Dangerous, auto: false, desc: "Change file owner — security impact" },
        DefaultRule { cmd: "npm",    level: ShellDangerLevel::Moderate,  auto: true,  desc: "Node.js package manager — installs packages" },
        DefaultRule { cmd: "pip",    level: ShellDangerLevel::Moderate,  auto: true,  desc: "Python package manager — installs packages" },
        DefaultRule { cmd: "cargo",  level: ShellDangerLevel::Moderate,  auto: true,  desc: "Rust package manager — builds and installs" },
        DefaultRule { cmd: "git",    level: ShellDangerLevel::Safe,      auto: true,  desc: "Version control — source management" },
        DefaultRule { cmd: "grep",   level: ShellDangerLevel::Safe,      auto: true,  desc: "Text search — read-only file inspection" },
        DefaultRule { cmd: "find",   level: ShellDangerLevel::Safe,      auto: true,  desc: "File search — read-only file system traversal" },
    ];

    for r in DEFAULTS {
        add_rule_internal(r.cmd, r.level, r.auto, r.desc);
    }
}

/// Internal: add a rule without validation (used during init).
fn add_rule_internal(cmd: &str, level: ShellDangerLevel, auto_approve: bool, desc: &str) {
    unsafe {
        let idx = SHELL_MANAGER.count as usize;
        if idx >= MAX_SHELL_RULES {
            return;
        }

        let id = SHELL_MANAGER.next_id;
        SHELL_MANAGER.next_id += 1;

        let mut rule = ShellApprovalRule::empty();
        rule.id = id;
        rule.danger_level = level;
        rule.auto_approve = auto_approve;
        str_to_fixed(cmd, &mut rule.command_pattern);
        str_to_fixed(desc, &mut rule.description);

        SHELL_MANAGER.rules[idx] = rule;
        SHELL_MANAGER.count += 1;
    }
}

// ------------------------------------------------------------------
// Public API
// ------------------------------------------------------------------

/// Lookup the danger level of a shell command.
/// Returns `None` if the command is not in the rule list.
#[no_mangle]
pub fn shell_command_danger_level(command: &str) -> ShellDangerLevel {
    if let Some(idx) = find_rule_by_command(command) {
        unsafe { SHELL_MANAGER.rules[idx].danger_level }
    } else {
        unsafe { SHELL_MANAGER.default_danger_level }
    }
}

/// Check if a shell command requires user approval before execution.
///
/// Returns `true` if the command is classified as Dangerous or Critical
/// and is not auto-approved by rule or batch mode.
#[no_mangle]
pub fn shell_needs_approval(command: &str) -> bool {
    unsafe {
        if let Some(idx) = find_rule_by_command(command) {
            let rule = &SHELL_MANAGER.rules[idx];
            if rule.auto_approve {
                return false;
            }
            // Batch mode auto-approves Safe and Moderate
            if SHELL_MANAGER.batch_auto_approve
                && (rule.danger_level == ShellDangerLevel::Safe
                    || rule.danger_level == ShellDangerLevel::Moderate)
            {
                return false;
            }
            rule.danger_level == ShellDangerLevel::Dangerous
                || rule.danger_level == ShellDangerLevel::Critical
        } else {
            // No rule — use default level
            let level = SHELL_MANAGER.default_danger_level;
            if SHELL_MANAGER.batch_auto_approve
                && (level == ShellDangerLevel::Safe || level == ShellDangerLevel::Moderate)
            {
                return false;
            }
            level == ShellDangerLevel::Dangerous || level == ShellDangerLevel::Critical
        }
    }
}

/// Get a human-readable approval hint for a shell command.
///
/// Returns a `&'static str` referencing the description stored in the
/// matching rule, or a fallback string if no rule matches.
#[no_mangle]
pub fn shell_get_approval_hint(command: &str) -> &'static str {
    unsafe {
        if let Some(idx) = find_rule_by_command(command) {
            let desc = &SHELL_MANAGER.rules[idx].description as *const [u8; 128];
            let len = (0..128).find(|&i| (*desc)[i] == 0).unwrap_or(128);
            let slice = core::slice::from_raw_parts(desc as *const u8, len);
            return core::str::from_utf8(slice).unwrap_or("Command requires security approval");
        }
        "Unknown command — requires security check"
    }
}

/// Add a new shell approval rule.
///
/// Returns the new rule's ID on success, or a `ShellSecurityError`.
#[no_mangle]
pub fn shell_add_rule(
    command: &str,
    level: ShellDangerLevel,
    auto_approve: bool,
    desc: &str,
) -> Result<u64, ShellSecurityError> {
    unsafe {
        let count = SHELL_MANAGER.count as usize;
        if count >= MAX_SHELL_RULES {
            return Err(ShellSecurityError::RulesFull);
        }
        if command.is_empty() || command.len() >= 64 {
            return Err(ShellSecurityError::InvalidCommand);
        }

        let id = SHELL_MANAGER.next_id;
        SHELL_MANAGER.next_id += 1;

        let mut rule = ShellApprovalRule::empty();
        rule.id = id;
        rule.danger_level = level;
        rule.auto_approve = auto_approve;
        str_to_fixed(command, &mut rule.command_pattern);
        str_to_fixed(desc, &mut rule.description);

        SHELL_MANAGER.rules[count] = rule;
        SHELL_MANAGER.count += 1;

        Ok(id)
    }
}

/// Remove a shell approval rule by its ID.
///
/// Returns `true` if the rule was found and removed.
#[no_mangle]
pub fn shell_remove_rule(rule_id: u64) -> bool {
    unsafe {
        let count = SHELL_MANAGER.count as usize;
        for i in 0..count {
            if SHELL_MANAGER.rules[i].id == rule_id {
                // Shift remaining rules left to fill the gap
                for j in i..(count - 1) {
                    SHELL_MANAGER.rules[j] = SHELL_MANAGER.rules[j + 1];
                }
                SHELL_MANAGER.rules[count - 1] = ShellApprovalRule::empty();
                SHELL_MANAGER.count -= 1;
                return true;
            }
        }
        false
    }
}

/// List all registered shell approval rules.
///
/// Returns a slice of the active rules (first `count` entries).
#[no_mangle]
pub fn shell_list_rules() -> &'static [ShellApprovalRule] {
    unsafe {
        let len = SHELL_MANAGER.count as usize;
        let ptr = SHELL_MANAGER.rules.as_ptr();
        core::slice::from_raw_parts(ptr, len)
    }
}

/// Queue a shell command for approval via the existing approval queue.
///
/// Returns an `ApprovalId` that can be used with `shell_check_approval()`.
/// Returns `0` if the approval queue is full.
#[no_mangle]
pub fn shell_approve_command(command: &str) -> ApprovalId {
    let hint = shell_get_approval_hint(command);
    match crate::kernel::ai_approval::create_approval(
        "shell_command",
        "execute",
        "terminal",
        hint,
        true,
    ) {
        Some(id) => id,
        None => 0,
    }
}

/// Check the status of a shell command approval request.
#[no_mangle]
pub fn shell_check_approval(approval_id: ApprovalId) -> crate::kernel::ai_approval::ApprovalStatus {
    if approval_id == 0 {
        return crate::kernel::ai_approval::ApprovalStatus::Denied;
    }
    if crate::kernel::ai_approval::is_approved(approval_id) {
        crate::kernel::ai_approval::ApprovalStatus::Approved
    } else if crate::kernel::ai_approval::is_denied(approval_id) {
        crate::kernel::ai_approval::ApprovalStatus::Denied
    } else {
        crate::kernel::ai_approval::ApprovalStatus::Pending
    }
}

/// Enable batch auto-approve mode.
///
/// When enabled, commands classified as `Safe` or `Moderate` will
/// skip user approval. Dangerous and Critical commands still require
/// approval.
#[no_mangle]
pub fn shell_auto_approve_batch() {
    unsafe {
        SHELL_MANAGER.batch_auto_approve = true;
    }
}

/// Disable batch auto-approve mode.
///
/// All commands that match a rule will require approval regardless
/// of danger level (unless the rule has `auto_approve` set).
#[no_mangle]
pub fn shell_revoke_auto_approve() {
    unsafe {
        SHELL_MANAGER.batch_auto_approve = false;
    }
}