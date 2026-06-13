//! AI Tools - Tool definitions inspired by TERAX
//!
//! Provides tools for AI agents: read_file, write_file, exec, search, list_dir,
//! edit_file, multi_edit, glob, subagent_spawn, terminal, todo
//!
//! Each tool has ToolMetadata registered in TOOL_REGISTRY with category,
//! approval requirements, and size limits.
//!
//! Pure no_std — no heapless, no alloc, no Box, no Vec, no String.

use crate::kernel::io::early_print;
use crate::kernel::security;
use crate::kernel::ai_approval;
use crate::kernel::time;

// ============================================================
// ToolCategory
// ============================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolCategory {
    Read,
    Write,
    Edit,
    Search,
    Shell,
    System,
    Fs,
}

// ============================================================
// ToolMetadata
// ============================================================

#[derive(Debug, Clone, Copy)]
pub struct ToolMetadata {
    pub name: &'static str,
    pub description: &'static str,
    pub category: ToolCategory,
    pub read_before_write: bool,
    pub requires_approval: bool,
    pub max_file_size: usize,
}

// ============================================================
// ToolResult enum (existing — unchanged)
// ============================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolResult {
    Success,
    Failure,
    NeedsApproval,
    Denied,
}

pub const MAX_TOOL_OUTPUT: usize = 1024;

// ============================================================
// ToolOutput struct (existing — unchanged)
// ============================================================

#[derive(Debug, Clone)]
pub struct ToolOutput {
    pub result: ToolResult,
    pub data: [u8; MAX_TOOL_OUTPUT],
    pub data_len: usize,
}

impl ToolOutput {
    pub fn success(msg: &str) -> Self {
        let mut buf = [0u8; MAX_TOOL_OUTPUT];
        let len = msg.len().min(MAX_TOOL_OUTPUT - 1);
        buf[..len].copy_from_slice(msg.as_bytes());
        ToolOutput { result: ToolResult::Success, data: buf, data_len: len }
    }

    pub fn failure(msg: &str) -> Self {
        let mut buf = [0u8; MAX_TOOL_OUTPUT];
        let len = msg.len().min(MAX_TOOL_OUTPUT - 1);
        buf[..len].copy_from_slice(msg.as_bytes());
        ToolOutput { result: ToolResult::Failure, data: buf, data_len: len }
    }

    pub fn needs_approval(msg: &str) -> Self {
        let mut buf = [0u8; MAX_TOOL_OUTPUT];
        let len = msg.len().min(MAX_TOOL_OUTPUT - 1);
        buf[..len].copy_from_slice(msg.as_bytes());
        ToolOutput { result: ToolResult::NeedsApproval, data: buf, data_len: len }
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.data[..self.data_len]).unwrap_or("")
    }
}

// ============================================================
// Grep and Glob Result Types
// ============================================================

pub const MAX_GREP_MATCHES: usize = 50;
pub const MAX_GLOB_RESULTS: usize = 100;

#[derive(Debug, Clone, Copy)]
pub struct GrepFlags {
    pub case_sensitive: bool,
    pub use_gitignore: bool,
    pub use_glob: bool,
    pub regex: bool,
    pub include_hidden: bool,
}

impl GrepFlags {
    pub const fn default() -> Self {
        GrepFlags {
            case_sensitive: false,
            use_gitignore: false,
            use_glob: false,
            regex: false,
            include_hidden: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct GrepMatch {
    pub path: [u8; 256],
    pub line_number: u32,
    pub line_content: [u8; 512],
}

const GREP_MATCH_INIT: GrepMatch = GrepMatch {
    path: [0u8; 256],
    line_number: 0,
    line_content: [0u8; 512],
};

#[derive(Debug, Clone, Copy)]
pub struct GrepResultArray {
    pub count: usize,
    pub matches: [GrepMatch; MAX_GREP_MATCHES],
}

#[derive(Debug, Clone, Copy)]
pub struct GlobResultArray {
    pub count: usize,
    pub paths: [[u8; 256]; MAX_GLOB_RESULTS],
}

// ============================================================
// ToolResultExtended — enhanced return for execute_tool
// ============================================================

#[derive(Debug, Clone)]
pub struct ToolResultExtended {
    pub success: bool,
    pub output: ToolOutput,
    pub tool_name: &'static str,
    pub execution_time_us: u64,
}

impl ToolResultExtended {
    pub fn success(output: ToolOutput, tool_name: &'static str, elapsed_us: u64) -> Self {
        ToolResultExtended {
            success: true,
            output,
            tool_name,
            execution_time_us: elapsed_us,
        }
    }

    pub fn failure(msg: &str, tool_name: &'static str, elapsed_us: u64) -> Self {
        ToolResultExtended {
            success: false,
            output: ToolOutput::failure(msg),
            tool_name,
            execution_time_us: elapsed_us,
        }
    }

    pub fn needs_approval(msg: &str, tool_name: &'static str, elapsed_us: u64) -> Self {
        ToolResultExtended {
            success: false,
            output: ToolOutput::needs_approval(msg),
            tool_name,
            execution_time_us: elapsed_us,
        }
    }

    pub fn output_str(&self) -> &str {
        self.output.as_str()
    }
}

// ============================================================
// Tool name constants
// ============================================================

pub const TOOL_NAME_READ: &str = "read_file";
pub const TOOL_NAME_WRITE: &str = "write_file";
pub const TOOL_NAME_EXEC: &str = "run_command";
pub const TOOL_NAME_LIST: &str = "list_directory";
pub const TOOL_NAME_SEARCH: &str = "search";
pub const TOOL_NAME_GREP: &str = "grep";
pub const TOOL_NAME_EDIT: &str = "edit_file";
pub const TOOL_NAME_MULTI_EDIT: &str = "multi_edit";
pub const TOOL_NAME_GLOB: &str = "glob";
pub const TOOL_NAME_SUBAGENT: &str = "subagent_spawn";
pub const TOOL_NAME_TERMINAL: &str = "terminal";
pub const TOOL_NAME_TODO: &str = "todo";

// ============================================================
// TOOL_REGISTRY — metadata for all tools
// ============================================================

pub const TOOL_REGISTRY: &[ToolMetadata] = &[
    ToolMetadata {
        name: TOOL_NAME_READ,
        description: "Read file contents from the filesystem",
        category: ToolCategory::Read,
        read_before_write: false,
        requires_approval: false,
        max_file_size: 1024 * 1024,
    },
    ToolMetadata {
        name: TOOL_NAME_WRITE,
        description: "Write content to a file (requires user approval)",
        category: ToolCategory::Write,
        read_before_write: false,
        requires_approval: true,
        max_file_size: 1024 * 1024,
    },
    ToolMetadata {
        name: TOOL_NAME_EXEC,
        description: "Execute a shell command (dangerous commands require approval)",
        category: ToolCategory::Shell,
        read_before_write: false,
        requires_approval: false,
        max_file_size: 0,
    },
    ToolMetadata {
        name: TOOL_NAME_LIST,
        description: "List directory contents",
        category: ToolCategory::Fs,
        read_before_write: false,
        requires_approval: false,
        max_file_size: 0,
    },
    ToolMetadata {
        name: TOOL_NAME_SEARCH,
        description: "Search for content in files using pattern matching",
        category: ToolCategory::Search,
        read_before_write: false,
        requires_approval: false,
        max_file_size: 0,
    },
    ToolMetadata {
        name: TOOL_NAME_EDIT,
        description: "Replace an exact string in a file. Reads file first. old_str must be unique. Requires user approval.",
        category: ToolCategory::Edit,
        read_before_write: true,
        requires_approval: true,
        max_file_size: 1024 * 1024,
    },
    ToolMetadata {
        name: TOOL_NAME_MULTI_EDIT,
        description: "Apply several exact-string replacements to a file atomically. Each edit applied in order; batch aborts on first failure.",
        category: ToolCategory::Edit,
        read_before_write: true,
        requires_approval: true,
        max_file_size: 1024 * 1024,
    },
    ToolMetadata {
        name: TOOL_NAME_GLOB,
        description: "Find files matching a glob pattern. Supports * (any chars except /) and ** (any chars including /).",
        category: ToolCategory::Search,
        read_before_write: false,
        requires_approval: false,
        max_file_size: 0,
    },
    ToolMetadata {
        name: TOOL_NAME_SUBAGENT,
        description: "Spawn a sub-agent to perform a task with a specific agent type and instructions",
        category: ToolCategory::System,
        read_before_write: false,
        requires_approval: true,
        max_file_size: 0,
    },
    ToolMetadata {
        name: TOOL_NAME_TERMINAL,
        description: "Execute a command in the AI shell terminal context and return output",
        category: ToolCategory::Shell,
        read_before_write: false,
        requires_approval: false,
        max_file_size: 0,
    },
    ToolMetadata {
        name: TOOL_NAME_TODO,
        description: "Manage TODO items: add, list, done, delete. Returns current todo state.",
        category: ToolCategory::System,
        read_before_write: false,
        requires_approval: false,
        max_file_size: 0,
    },
];

// ============================================================
// Static storage for new tools
// ============================================================

const MAX_TODOS: usize = 32;

#[derive(Debug, Clone, Copy)]
struct TodoItem {
    id: u64,
    description: [u8; 128],
    desc_len: usize,
    done: bool,
}

#[derive(Debug, Clone, Copy)]
struct TodoList {
    items: [Option<TodoItem>; MAX_TODOS],
    next_id: u64,
    count: usize,
}

const EMPTY_TODO: Option<TodoItem> = None;

impl TodoList {
    const fn new() -> Self {
        TodoList {
            items: [EMPTY_TODO; MAX_TODOS],
            next_id: 1,
            count: 0,
        }
    }

    fn add(&mut self, description: &str) -> Result<u64, &'static str> {
        if self.count >= MAX_TODOS {
            return Err("Todo list is full (max 32 items)");
        }
        if description.is_empty() {
            return Err("Description cannot be empty");
        }
        let id = self.next_id;
        self.next_id += 1;
        let bytes = description.as_bytes();
        let len = bytes.len().min(127);
        let mut desc_buf = [0u8; 128];
        desc_buf[..len].copy_from_slice(&bytes[..len]);
        let item = TodoItem {
            id,
            description: desc_buf,
            desc_len: len,
            done: false,
        };
        for i in 0..MAX_TODOS {
            if self.items[i].is_none() {
                self.items[i] = Some(item);
                self.count += 1;
                return Ok(id);
            }
        }
        Err("Todo list internal error")
    }

    fn mark_done(&mut self, id: u64) -> Result<(), &'static str> {
        for i in 0..MAX_TODOS {
            if let Some(ref mut item) = self.items[i] {
                if item.id == id {
                    item.done = true;
                    return Ok(());
                }
            }
        }
        Err("Todo item not found")
    }

    fn delete(&mut self, id: u64) -> Result<(), &'static str> {
        for i in 0..MAX_TODOS {
            if let Some(ref item) = self.items[i] {
                if item.id == id {
                    self.items[i] = None;
                    self.count -= 1;
                    return Ok(());
                }
            }
        }
        Err("Todo item not found")
    }

    fn format(&self, buf: &mut [u8]) -> usize {
        let mut pos = 0;
        let header = b"Todo items:\n";
        if pos + header.len() <= buf.len() {
            buf[pos..pos + header.len()].copy_from_slice(header);
            pos += header.len();
        }
        if self.count == 0 {
            let empty = b"  (no items)\n";
            if pos + empty.len() <= buf.len() {
                buf[pos..pos + empty.len()].copy_from_slice(empty);
                pos += empty.len();
            }
            return pos;
        }
        let mut id_str = [0u8; 20];
        for i in 0..MAX_TODOS {
            if let Some(ref item) = self.items[i] {
                let marker = if item.done { b"[x] " } else { b"[ ] " };
                let id_len = u64_to_buf(item.id, &mut id_str);
                let id_bytes = &id_str[..id_len];

                let prefix = b"  ";
                let colon = b": ";
                let newline = b"\n";
                let total = prefix.len() + id_bytes.len() + colon.len() + marker.len()
                    + item.desc_len + newline.len();
                if pos + total > buf.len() {
                    break;
                }
                buf[pos..pos + prefix.len()].copy_from_slice(prefix);
                pos += prefix.len();
                buf[pos..pos + id_bytes.len()].copy_from_slice(id_bytes);
                pos += id_bytes.len();
                buf[pos..pos + colon.len()].copy_from_slice(colon);
                pos += colon.len();
                buf[pos..pos + marker.len()].copy_from_slice(marker);
                pos += marker.len();
                buf[pos..pos + item.desc_len].copy_from_slice(&item.description[..item.desc_len]);
                pos += item.desc_len;
                buf[pos..pos + newline.len()].copy_from_slice(newline);
                pos += newline.len();
            }
        }
        pos
    }
}

static mut TODO_LIST: TodoList = TodoList::new();
static mut SUBAGENT_NEXT_ID: u64 = 1000;

// ============================================================
// Track read history for read-before-edit enforcement
// ============================================================

const READ_HISTORY_SIZE: usize = 16;

struct ReadHistory {
    paths: [[u8; 64]; READ_HISTORY_SIZE],
    lengths: [usize; READ_HISTORY_SIZE],
    count: usize,
}

impl ReadHistory {
    const fn new() -> Self {
        ReadHistory {
            paths: [[0u8; 64]; READ_HISTORY_SIZE],
            lengths: [0; READ_HISTORY_SIZE],
            count: 0,
        }
    }

    fn record(&mut self, path: &str) {
        if self.count < READ_HISTORY_SIZE {
            let bytes = path.as_bytes();
            let len = bytes.len().min(63);
            self.paths[self.count][..len].copy_from_slice(&bytes[..len]);
            self.lengths[self.count] = len;
            self.count += 1;
        }
    }

    fn was_read(&self, path: &str) -> bool {
        let bytes = path.as_bytes();
        for i in 0..self.count {
            if self.lengths[i] == bytes.len() {
                if &self.paths[i][..bytes.len()] == bytes {
                    return true;
                }
            }
        }
        false
    }
}

static mut READ_HISTORY: ReadHistory = ReadHistory::new();

// ============================================================
// TOOL_LIST_STR (updated with new tools)
// ============================================================

pub const TOOL_LIST_STR: &[u8] = b"Available AI tools:\n\
  read_file <path>           - Read file contents\n\
  write_file <path> <content> - Write to file (requires approval)\n\
  list_directory <path>       - List directory contents\n\
  run_command <cmd>           - Execute shell command\n\
  search <query> [path]       - Search for content in files\n\
  edit_file <path> <old> <new> - Replace text in file (requires approval)\n\
  multi_edit <path> <edits>   - Apply batch edits atomically\n\
  glob <pattern> [path]       - Find files with glob pattern\n\
  subagent_spawn <task> <type> [instr] - Spawn sub-agent\n\
  terminal <cmd>              - Execute in terminal context\n\
  todo <action> [id] [desc]   - Manage todo items\n";

// ============================================================
// Helper: u64-to-buffer (no alloc)
// ============================================================

/// Write a u64 decimal into `buf`, return length written.
fn u64_to_buf(n: u64, buf: &mut [u8]) -> usize {
    if n == 0 {
        if buf.len() >= 1 {
            buf[0] = b'0';
            return 1;
        }
        return 0;
    }
    let mut tmp = [0u8; 20];
    let mut pos = 20;
    let mut v = n;
    while v > 0 {
        pos -= 1;
        tmp[pos] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    let len = 20 - pos;
    if len <= buf.len() {
        buf[..len].copy_from_slice(&tmp[pos..]);
    }
    len
}

/// Write a u64 into a static buffer and return a &str.
fn u64_to_str(n: u64) -> &'static str {
    static mut BUF: [u8; 20] = [0u8; 20];
    unsafe {
        let len = u64_to_buf(n, &mut BUF);
        core::str::from_utf8(&BUF[..len]).unwrap_or("0")
    }
}

/// Write a usize into a static buffer and return a &str.
fn usize_to_str(n: usize) -> &'static str {
    u64_to_str(n as u64)
}

// ============================================================
// Helper: print_u64 (existing)
// ============================================================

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

fn print_usize(n: usize) {
    print_u64(n as u64);
}

// ============================================================
// Init
// ============================================================

pub fn init() {
    early_print("[AI_TOOLS] Tool system initialized\n");
    early_print("  Available: read_file, write_file, run_command, list_directory,\n");
    early_print("  search, edit_file, multi_edit, glob, subagent_spawn,\n");
    early_print("  terminal, todo\n");
    early_print("[AI_TOOLS] Tool registry initialized with ");
    print_usize(TOOL_REGISTRY.len());
    early_print(" tools\n");
}

// ============================================================
// String operation helpers (no_std, no alloc)
// ============================================================

/// Find first occurrence of needle in haystack. Returns index or None.
fn find_first(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    let max_start = haystack.len() - needle.len();
    let mut i = 0;
    while i <= max_start {
        if &haystack[i..i + needle.len()] == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Count occurrences of needle in haystack (up to a max).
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

/// Perform the actual string replacement on raw bytes.
/// Writes result into `out` buffer.
/// Returns: Ok((bytes_written, replacement_count)) or Err message.
fn str_replace(
    content: &[u8],
    content_len: usize,
    old_str: &[u8],
    new_str: &[u8],
    replace_all: bool,
    out: &mut [u8],
) -> Result<(usize, usize), &'static str> {
    if old_str.is_empty() {
        return Err("old_str cannot be empty");
    }
    if old_str == new_str {
        return Err("old_str and new_str are identical");
    }

    // Count occurrences
    let occ = count_occurrences(&content[..content_len], old_str, 2);
    if occ == 0 {
        return Err("old_str not found in file content");
    }
    if !replace_all && occ > 1 {
        return Err("old_str is not unique. Provide more surrounding context.");
    }

    // Build output
    let mut pos = 0;
    let mut replacements: usize = 0;
    let mut i = 0;

    while i < content_len {
        // Check for match at position i
        if i + old_str.len() <= content_len && &content[i..i + old_str.len()] == old_str {
            // Copy new_str
            if pos + new_str.len() > out.len() {
                return Err("Output buffer would overflow (result too large)");
            }
            out[pos..pos + new_str.len()].copy_from_slice(new_str);
            pos += new_str.len();
            i += old_str.len();
            replacements += 1;
            if !replace_all {
                // Copy remaining content and done
                let remaining = content_len - i;
                if pos + remaining > out.len() {
                    return Err("Output buffer would overflow (result too large)");
                }
                out[pos..pos + remaining].copy_from_slice(&content[i..content_len]);
                pos += remaining;
                return Ok((pos, replacements));
            }
        } else {
            // Copy single byte
            if pos >= out.len() {
                return Err("Output buffer would overflow (result too large)");
            }
            out[pos] = content[i];
            pos += 1;
            i += 1;
        }
    }

    Ok((pos, replacements))
}

// ============================================================
// Glob pattern matching
// ============================================================

/// Match a pattern against a name string.
/// Supports: * (any chars except /), ** (any chars including /)
fn glob_match(pattern: &[u8], name: &[u8]) -> bool {
    glob_match_recursive(pattern, name, 0, 0)
}

fn glob_match_recursive(pattern: &[u8], name: &[u8], pi: usize, ni: usize) -> bool {
    // If both consumed, match
    if pi >= pattern.len() && ni >= name.len() {
        return true;
    }
    // If pattern consumed but name remains, no match
    if pi >= pattern.len() {
        return false;
    }

    let p = pattern[pi];

    // Handle ** (matches everything including path separators)
    if p == b'*' && pi + 1 < pattern.len() && pattern[pi + 1] == b'*' {
        // Skip the **
        let mut new_pi = pi + 2;
        // Skip any trailing /
        if new_pi < pattern.len() && pattern[new_pi] == b'/' {
            new_pi += 1;
        }
        // Try matching ** against any suffix of name
        let mut i = ni;
        loop {
            if glob_match_recursive(pattern, name, new_pi, i) {
                return true;
            }
            if i >= name.len() {
                break;
            }
            i += 1;
        }
        return false;
    }

    // Handle * (matches any chars except /)
    if p == b'*' {
        // Skip consecutive * chars
        let mut new_pi = pi;
        while new_pi < pattern.len() && pattern[new_pi] == b'*' {
            new_pi += 1;
        }
        // Try matching * against any suffix of name, but not crossing /
        let mut i = ni;
        loop {
            if glob_match_recursive(pattern, name, new_pi, i) {
                return true;
            }
            if i >= name.len() || name[i] == b'/' {
                break;
            }
            i += 1;
        }
        return false;
    }

    // If name consumed but pattern still has non-wildcard chars, no match
    if ni >= name.len() {
        return false;
    }

    // Handle '?' (matches any single char except /)
    if p == b'?' {
        if name[ni] == b'/' {
            return false;
        }
        return glob_match_recursive(pattern, name, pi + 1, ni + 1);
    }

    // Literal character match (case-insensitive)
    let pc = if p >= b'A' && p <= b'Z' { p + 32 } else { p };
    let nc = if name[ni] >= b'A' && name[ni] <= b'Z' { name[ni] + 32 } else { name[ni] };
    if pc == nc {
        return glob_match_recursive(pattern, name, pi + 1, ni + 1);
    }

    false
}

// ============================================================
// Helper: assemble a result message from byte slices
// ============================================================

/// Concatenate byte slices into `buf`, return written length.
fn assemble_msg(buf: &mut [u8], parts: &[&[u8]]) -> usize {
    let mut pos = 0;
    for part in parts {
        let p = *part;
        if pos + p.len() > buf.len() - 1 {
            break;
        }
        buf[pos..pos + p.len()].copy_from_slice(p);
        pos += p.len();
    }
    pos
}

// ============================================================
// Existing tool implementations (unchanged)
// ============================================================

pub fn tool_read_file(path: &str) -> ToolOutput {
    early_print("[TOOL] read_file: ");
    early_print(path);
    early_print("\n");

    // Record in read history for read-before-edit enforcement
    unsafe {
        READ_HISTORY.record(path);
    }

    match security::check_path_safety(path) {
        security::PathSafetyResult::Denied { reason } => {
            early_print("[TOOL] DENIED: ");
            early_print(reason);
            early_print("\n");
            ToolOutput::failure("Access denied: path matches deny-list")
        }
        _ => {
            ToolOutput::success("File read placeholder - integrate with ramfs")
        }
    }
}

pub fn tool_list_directory(path: &str) -> ToolOutput {
    early_print("[TOOL] list_directory: ");
    early_print(path);
    early_print("\n");

    let mut buf = [0u8; MAX_TOOL_OUTPUT];
    let msg = b"Directory listing (placeholder)\n  /bin\n  /etc\n  /home\n";
    let len = msg.len().min(MAX_TOOL_OUTPUT - 1);
    buf[..len].copy_from_slice(msg);
    ToolOutput { result: ToolResult::Success, data: buf, data_len: len }
}

pub fn tool_write_file(path: &str, content: &str) -> ToolOutput {
    early_print("[TOOL] write_file: ");
    early_print(path);
    early_print(" (");
    print_usize(content.len());
    early_print(" bytes)\n");

    match security::check_path_safety(path) {
        security::PathSafetyResult::Denied { reason } => {
            early_print("[TOOL] DENIED: ");
            early_print(reason);
            early_print("\n");
            return ToolOutput::failure("Access denied: path matches deny-list");
        }
        _ => {}
    }

    if !security::check_content_safety(content) {
        early_print("[TOOL] WARNING: Content contains potentially dangerous commands\n");
    }

    if !security::check_path_safety(path).is_safe() {
        return ToolOutput::failure("Path not safe");
    }

    early_print("[TOOL] Write action created (approval simulation)\n");
    let mut buf = [0u8; MAX_TOOL_OUTPUT];
    let msg = b"Write action created - approval system active";
    let len = msg.len().min(MAX_TOOL_OUTPUT - 1);
    buf[..len].copy_from_slice(msg);
    ToolOutput { result: ToolResult::NeedsApproval, data: buf, data_len: len }
}

pub fn tool_run_command(cmd: &str) -> ToolOutput {
    early_print("[TOOL] run_command: ");
    early_print(cmd);
    early_print("\n");

    let is_dangerous = cmd.starts_with("rm ") || cmd.starts_with("dd ") ||
                      cmd.starts_with("mkfs") || cmd.starts_with("format");

    if is_dangerous {
        early_print("[TOOL] Dangerous command detected - approval required\n");
        let mut buf = [0u8; MAX_TOOL_OUTPUT];
        let msg = b"Dangerous command - approval required";
        let len = msg.len().min(MAX_TOOL_OUTPUT - 1);
        buf[..len].copy_from_slice(msg);
        return ToolOutput { result: ToolResult::NeedsApproval, data: buf, data_len: len };
    }

    ToolOutput::success("[TOOL] Command execution placeholder")
}

pub fn tool_search(query: &str, path: &str) -> ToolOutput {
    early_print("[TOOL] search: '");
    early_print(query);
    early_print("' in ");
    early_print(path);
    early_print("\n");

    let mut buf = [0u8; MAX_TOOL_OUTPUT];
    let msg = b"Search results placeholder\n  No matches found\n";
    let len = msg.len().min(MAX_TOOL_OUTPUT - 1);
    buf[..len].copy_from_slice(msg);
    ToolOutput { result: ToolResult::Success, data: buf, data_len: len }
}

// ============================================================
// NEW tool: edit_file
// ============================================================

pub fn tool_edit_file(path: &str, old_str: &str, new_str: &str) -> ToolOutput {
    early_print("[TOOL] edit_file: ");
    early_print(path);
    early_print("\n");

    // Security check
    match security::check_path_safety(path) {
        security::PathSafetyResult::Denied { reason } => {
            early_print("[TOOL] DENIED: ");
            early_print(reason);
            early_print("\n");
            return ToolOutput::failure("Access denied: path matches deny-list");
        }
        _ => {}
    }

    // Read-before-edit warning
    let was_read = unsafe { READ_HISTORY.was_read(path) };
    if !was_read {
        early_print("[TOOL] WARNING: read_file was not called on this path in this session\n");
    }

    // Read file (simulated — ramfs integration pending)
    let file_content = b"placeholder file content for kernel development";
    let content_len = file_content.len();

    // Validate inputs
    if old_str.is_empty() {
        return ToolOutput::failure("old_str cannot be empty");
    }
    if old_str == new_str {
        return ToolOutput::failure("old_str and new_str are identical");
    }

    let old_bytes = old_str.as_bytes();
    let new_bytes = new_str.as_bytes();

    // Check occurrences
    let occ = count_occurrences(&file_content[..content_len], old_bytes, 2);
    if occ == 0 {
        return ToolOutput::failure("old_str not found in file content");
    }
    if occ > 1 {
        return ToolOutput::failure(
            "old_str is not unique. Provide more surrounding context."
        );
    }

    // Perform replacement
    let mut result_buf = [0u8; MAX_TOOL_OUTPUT];
    match str_replace(
        file_content,
        content_len,
        old_bytes,
        new_bytes,
        false,
        &mut result_buf,
    ) {
        Ok((_bytes_written, replacements)) => {
            let mut out = [0u8; MAX_TOOL_OUTPUT];
            let rep_str = u64_to_str(replacements as u64);
            let parts: &[&[u8]] = &[
                b"Successfully replaced ",
                rep_str.as_bytes(),
                b" occurrence(s) in ",
                path.as_bytes(),
                b"\n",
            ];
            let pos = assemble_msg(&mut out, parts);

            early_print("[TOOL] edit_file: replacement successful\n");
            ToolOutput {
                result: ToolResult::NeedsApproval,
                data: out,
                data_len: pos,
            }
        }
        Err(e) => ToolOutput::failure(e),
    }
}

// ============================================================
// NEW tool: multi_edit
// ============================================================

pub fn tool_multi_edit(path: &str, edits: &[(&str, &str)]) -> ToolOutput {
    early_print("[TOOL] multi_edit: ");
    early_print(path);
    early_print(" with ");
    print_usize(edits.len());
    early_print(" edits\n");

    // Security check
    match security::check_path_safety(path) {
        security::PathSafetyResult::Denied { reason } => {
            early_print("[TOOL] DENIED: ");
            early_print(reason);
            early_print("\n");
            return ToolOutput::failure("Access denied: path matches deny-list");
        }
        _ => {}
    }

    if edits.is_empty() {
        return ToolOutput::failure("No edits provided");
    }

    // Read-before-edit warning
    let was_read = unsafe { READ_HISTORY.was_read(path) };
    if !was_read {
        early_print("[TOOL] WARNING: read_file not called on this path\n");
    }

    // Simulate reading the file content
    let file_content = b"placeholder file content for kernel development";
    let content_len = file_content.len();

    // Apply edits sequentially to a running buffer
    let mut work_buf = [0u8; MAX_TOOL_OUTPUT];
    work_buf[..content_len].copy_from_slice(&file_content[..content_len]);
    let mut work_len = content_len;

    let mut total_replacements: usize = 0;
    let mut applied_count: usize = 0;

    for (old_str, new_str) in edits {
        if old_str.is_empty() {
            return ToolOutput::failure("Edit error: old_str cannot be empty");
        }
        if old_str == new_str {
            return ToolOutput::failure("Edit error: old_str and new_str are identical");
        }

        let old_bytes = old_str.as_bytes();
        let new_bytes = new_str.as_bytes();

        // Check presence
        let occ = count_occurrences(&work_buf[..work_len], old_bytes, 2);
        if occ == 0 {
            // Build error message: "Edit failed (not found): <old_str>"
            let mut err_buf = [0u8; 256];
            let prefix = b"Edit failed (not found): ";
            let mut pos = 0;
            if prefix.len() <= err_buf.len() {
                err_buf[pos..pos + prefix.len()].copy_from_slice(prefix);
                pos += prefix.len();
            }
            let old_len = old_bytes.len().min(err_buf.len().saturating_sub(pos).saturating_sub(1));
            if old_len > 0 {
                err_buf[pos..pos + old_len].copy_from_slice(&old_bytes[..old_len]);
                pos += old_len;
            }
            let msg = core::str::from_utf8(&err_buf[..pos]).unwrap_or("Edit failed");
            return ToolOutput::failure(msg);
        }
        if occ > 1 {
            let mut err_buf = [0u8; 256];
            let prefix = b"Edit failed (not unique): ";
            let mut pos = 0;
            if prefix.len() <= err_buf.len() {
                err_buf[pos..pos + prefix.len()].copy_from_slice(prefix);
                pos += prefix.len();
            }
            let old_len = old_bytes.len().min(err_buf.len().saturating_sub(pos).saturating_sub(1));
            if old_len > 0 {
                err_buf[pos..pos + old_len].copy_from_slice(&old_bytes[..old_len]);
                pos += old_len;
            }
            let msg = core::str::from_utf8(&err_buf[..pos]).unwrap_or("Edit failed");
            return ToolOutput::failure(msg);
        }

        // Perform replacement
        let mut next_buf = [0u8; MAX_TOOL_OUTPUT];
        match str_replace(
            &work_buf[..work_len],
            work_len,
            old_bytes,
            new_bytes,
            false,
            &mut next_buf,
        ) {
            Ok((new_len, replacements)) => {
                work_buf[..new_len].copy_from_slice(&next_buf[..new_len]);
                work_len = new_len;
                total_replacements += replacements;
                applied_count += 1;
            }
            Err(e) => {
                return ToolOutput::failure(e);
            }
        }
    }

    // Build success message
    let mut out = [0u8; MAX_TOOL_OUTPUT];
    let parts: &[&[u8]] = &[
        b"Applied ",
        usize_to_str(applied_count).as_bytes(),
        b" of ",
        usize_to_str(edits.len()).as_bytes(),
        b" edits (",
        usize_to_str(total_replacements).as_bytes(),
        b" replacements) to ",
        path.as_bytes(),
        b"\n",
    ];
    let pos = assemble_msg(&mut out, parts);

    early_print("[TOOL] multi_edit: batch successful\n");
    ToolOutput::needs_approval(
        core::str::from_utf8(&out[..pos]).unwrap_or("Edits applied")
    )
}

// ============================================================
// NEW tool: glob
// ============================================================

pub fn tool_glob(pattern: &str, base_path: &str) -> ToolOutput {
    early_print("[TOOL] glob: '");
    early_print(pattern);
    early_print("' in ");
    early_print(base_path);
    early_print("\n");

    let pattern_bytes = pattern.as_bytes();
    let mut out = [0u8; MAX_TOOL_OUTPUT];

    let mut pos = 0;
    let header = b"Matching files:\n";
    if pos + header.len() <= MAX_TOOL_OUTPUT - 1 {
        out[pos..pos + header.len()].copy_from_slice(header);
        pos += header.len();
    }

    // Simulated file listings for the kernel environment
    let simulated_files: &[&[u8]] = &[
        b"/bin/shell.elf",
        b"/bin/init.elf",
        b"/etc/config.ini",
        b"/etc/hosts",
        b"/home/user/.bashrc",
        b"/home/user/readme.txt",
        b"/lib/libcore.o",
        b"/lib/libui.o",
        b"/boot/kernel.bin",
        b"/boot/ramdisk.img",
        b"/dev/ttyS0",
        b"/dev/fb0",
        b"/proc/cpuinfo",
        b"/proc/meminfo",
        b"/sys/devices/system/cpu",
    ];

    let mut matched_count = 0;
    for file in simulated_files {
        if glob_match(pattern_bytes, file) {
            let prefix = b"  ";
            let newline = b"\n";
            let total = prefix.len() + file.len() + newline.len();
            if pos + total > MAX_TOOL_OUTPUT - 1 {
                break;
            }
            out[pos..pos + prefix.len()].copy_from_slice(prefix);
            pos += prefix.len();
            out[pos..pos + file.len()].copy_from_slice(file);
            pos += file.len();
            out[pos..pos + newline.len()].copy_from_slice(newline);
            pos += newline.len();
            matched_count += 1;
        }
    }

    if matched_count == 0 {
        let none = b"  (no matches)\n";
        if pos + none.len() <= MAX_TOOL_OUTPUT - 1 {
            out[pos..pos + none.len()].copy_from_slice(none);
            pos += none.len();
        }
    }

    ToolOutput { result: ToolResult::Success, data: out, data_len: pos }
}

// ============================================================
// NEW tool: grep — file content search with flags
// ============================================================

/// Case-fold compare two bytes (ASCII only)
fn case_fold_eq(a: u8, b: u8) -> bool {
    let la = if a >= b'A' && a <= b'Z' { a + 32 } else { a };
    let lb = if b >= b'A' && b <= b'Z' { b + 32 } else { b };
    la == lb
}

/// Substring match with optional case sensitivity (no alloc, no std)
fn substring_match(pattern: &[u8], text: &[u8], case_sensitive: bool) -> bool {
    if pattern.is_empty() {
        return true;
    }
    if pattern.len() > text.len() {
        return false;
    }
    let max_start = text.len() - pattern.len();
    let mut start = 0;
    while start <= max_start {
        let mut matched = true;
        for i in 0..pattern.len() {
            if case_sensitive {
                if text[start + i] != pattern[i] {
                    matched = false;
                    break;
                }
            } else if !case_fold_eq(text[start + i], pattern[i]) {
                matched = false;
                break;
            }
        }
        if matched {
            return true;
        }
        start += 1;
    }
    false
}

/// Very simple regex matcher supporting ., .*, ^, $ anchors
fn regex_match(pattern: &[u8], text: &[u8], case_sensitive: bool) -> bool {
    regex_match_recursive(pattern, text, 0, 0, case_sensitive)
}

fn regex_match_recursive(
    pat: &[u8],
    text: &[u8],
    pi: usize,
    ti: usize,
    case_sensitive: bool,
) -> bool {
    // Both exhausted -> match
    if pi >= pat.len() && ti >= text.len() {
        return true;
    }
    // Pattern exhausted but text remains -> no match
    if pi >= pat.len() {
        return false;
    }

    let p = pat[pi];

    // $ anchor at end
    if p == b'$' && pi + 1 == pat.len() {
        return ti >= text.len();
    }

    // ^ anchor at start
    if p == b'^' && pi == 0 {
        if ti != 0 {
            return false;
        }
        return regex_match_recursive(pat, text, pi + 1, ti, case_sensitive);
    }

    // .* any sequence (including empty)
    if p == b'.' && pi + 1 < pat.len() && pat[pi + 1] == b'*' {
        let new_pi = pi + 2;
        let mut i = ti;
        loop {
            if regex_match_recursive(pat, text, new_pi, i, case_sensitive) {
                return true;
            }
            if i >= text.len() {
                break;
            }
            i += 1;
        }
        return false;
    }

    // Text exhausted — remaining pattern must all be nullable
    if ti >= text.len() {
        let mut j = pi;
        while j < pat.len() {
            if j + 1 < pat.len() && pat[j] == b'.' && pat[j + 1] == b'*' {
                j += 2;
            } else {
                return false;
            }
        }
        return true;
    }

    // . any single char (not newline, but we match line-by-line so no \n here)
    if p == b'.' {
        return regex_match_recursive(pat, text, pi + 1, ti + 1, case_sensitive);
    }

    // Literal character match
    let pc = if !case_sensitive && p >= b'A' && p <= b'Z' { p + 32 } else { p };
    let tc = if !case_sensitive && text[ti] >= b'A' && text[ti] <= b'Z' { text[ti] + 32 } else { text[ti] };
    if pc == tc {
        return regex_match_recursive(pat, text, pi + 1, ti + 1, case_sensitive);
    }

    false
}

/// Check if `path` starts with `prefix` (directory path). Handles both
/// "/etc" and "etc" style prefixes for ramfs naming.
fn path_starts_with(path: &str, prefix: &str) -> bool {
    let pbytes = path.as_bytes();
    let prbytes = prefix.as_bytes();

    // Root "/" (or empty) matches everything
    if prbytes.is_empty() || (prbytes.len() == 1 && prbytes[0] == b'/') {
        return true;
    }

    // Strip leading '/' from prefix (ramfs names have no leading /)
    let prefix_start = if prbytes[0] == b'/' { 1 } else { 0 };
    let pr = &prbytes[prefix_start..];

    // Strip trailing '/'
    let pr = if pr.len() > 0 && pr[pr.len() - 1] == b'/' { &pr[..pr.len() - 1] } else { pr };

    if pr.is_empty() {
        return true;
    }

    if pbytes.len() < pr.len() {
        return false;
    }

    &pbytes[..pr.len()] == pr
}

/// Check if the last path component starts with '.'
fn is_hidden_file(path: &str) -> bool {
    let bytes = path.as_bytes();
    for i in (0..bytes.len()).rev() {
        if bytes[i] == b'/' {
            return i + 1 < bytes.len() && bytes[i + 1] == b'.';
        }
    }
    bytes.first() == Some(&b'.')
}

/// Check if a path matches gitignore patterns using our glob_match
fn gitignore_matches(path: &str, patterns: &[&[u8]]) -> bool {
    let path_bytes = path.as_bytes();
    for pat in patterns {
        if pat.is_empty() || pat[0] == b'#' {
            continue;
        }
        // Strip trailing /
        let p = if pat[pat.len() - 1] == b'/' { &pat[..pat.len() - 1] } else { pat };
        if p.is_empty() {
            continue;
        }
        if glob_match(p, path_bytes) {
            return true;
        }
    }
    false
}

/// Try to load .gitignore patterns from the VFS. Returns number of patterns loaded.
fn load_gitignore(buf: &mut [&[u8]; 32]) -> usize {
    if let Some(inode) = crate::kernel::ramfs::find_file(".gitignore") {
        if inode.file_type == crate::kernel::vfs::FileType::File {
            let start = inode.data;
            let end = start + inode.size as usize;
            if let Some(data) = crate::kernel::ramfs::get_file_data(start, end) {
                let mut count = 0;
                let mut line_start = 0;
                for i in 0..data.len() {
                    if data[i] == b'\n' || i == data.len() - 1 {
                        let raw_line = if data[i] == b'\n' {
                            &data[line_start..i]
                        } else {
                            &data[line_start..=i]
                        };
                        // Trim trailing whitespace
                        let mut end_pos = raw_line.len();
                        while end_pos > 0
                            && (raw_line[end_pos - 1] == b' '
                                || raw_line[end_pos - 1] == b'\t'
                                || raw_line[end_pos - 1] == b'\r')
                        {
                            end_pos -= 1;
                        }
                        let line = &raw_line[..end_pos];
                        // Skip empty lines and comments
                        if !line.is_empty() && line[0] != b'#' && count < 32 {
                            buf[count] = line;
                            count += 1;
                        }
                        line_start = i + 1;
                    }
                }
                return count;
            }
        }
    }
    0
}

/// Search file contents in the VFS using a pattern.
///
/// * `root_path` — directory to search under ("" or "/" for all)
/// * `pattern` — literal or regex pattern to match
/// * `flags` — matching flags
///
/// Returns up to 50 matches.
pub fn tool_grep(root_path: &str, pattern: &str, flags: GrepFlags) -> GrepResultArray {
    let mut result = GrepResultArray {
        count: 0,
        matches: [GREP_MATCH_INIT; MAX_GREP_MATCHES],
    };

    let pattern_bytes = pattern.as_bytes();
    if pattern_bytes.is_empty() {
        return result;
    }

    // Load gitignore patterns if required
    let mut gitignore_buf: [&[u8]; 32] = [&[]; 32];
    let gitignore_count = if flags.use_gitignore {
        load_gitignore(&mut gitignore_buf)
    } else {
        0
    };

    // Normalize root path
    let root = if root_path.is_empty() { "/" } else { root_path };

    // Iterate all files via VFS
    crate::kernel::ramfs::for_each_file(|name, is_dir| {
        if result.count >= MAX_GREP_MATCHES {
            return;
        }
        if is_dir {
            return;
        }

        // Filter by root path prefix
        if !path_starts_with(name, root) {
            return;
        }

        // Skip hidden files unless included
        if !flags.include_hidden && is_hidden_file(name) {
            return;
        }

        // Filter by gitignore
        if gitignore_count > 0 && gitignore_matches(name, &gitignore_buf[..gitignore_count]) {
            return;
        }

        // If use_glob, match pattern as glob against path
        if flags.use_glob {
            if !glob_match(pattern_bytes, name.as_bytes()) {
                return;
            }
        }

        // Read file content
        if let Some((start, end)) = crate::kernel::ramfs::read_file_by_name(name) {
            if let Some(data) = crate::kernel::ramfs::get_file_data(start, end) {
                // Quick binary content check (null bytes in first 1KB suggest binary)
                let max_check = if data.len() > 1024 { 1024 } else { data.len() };
                for i in 0..max_check {
                    if data[i] == 0 {
                        return;
                    }
                }

                // Line-by-line search
                let mut line_num: u32 = 1;
                let mut line_start = 0;
                for i in 0..data.len() {
                    if data[i] == b'\n' || i == data.len() - 1 {
                        let line_end = if data[i] == b'\n' { i } else { i + 1 };
                        let line = &data[line_start..line_end];

                        let matched = if flags.regex {
                            regex_match(pattern_bytes, line, flags.case_sensitive)
                        } else {
                            substring_match(pattern_bytes, line, flags.case_sensitive)
                        };

                        if matched {
                            let idx = result.count;
                            // Copy path (null-terminated)
                            let name_bytes = name.as_bytes();
                            let plen = name_bytes.len().min(255);
                            result.matches[idx].path[..plen].copy_from_slice(&name_bytes[..plen]);
                            result.matches[idx].line_number = line_num;
                            // Copy line content (null-terminated)
                            let llen = line.len().min(511);
                            result.matches[idx].line_content[..llen].copy_from_slice(&line[..llen]);
                            result.count += 1;
                            if result.count >= MAX_GREP_MATCHES {
                                return;
                            }
                        }

                        line_start = i + 1;
                        line_num += 1;
                    }
                }
            }
        }
    });

    result
}

// ============================================================
// NEW tool: glob_filesystem — glob matching on real VFS
// ============================================================

/// Find files under `base_path` matching a glob `pattern`.
///
/// * `base_path` — root directory to search ("" or "/" for all)
/// * `pattern` — glob pattern with `*` (single component) and `**` (recursive)
///
/// Returns up to 100 matching file paths.
pub fn tool_glob_filesystem(base_path: &str, pattern: &str) -> GlobResultArray {
    let mut result = GlobResultArray {
        count: 0,
        paths: [[0u8; 256]; MAX_GLOB_RESULTS],
    };

    let pattern_bytes = pattern.as_bytes();
    if pattern_bytes.is_empty() {
        return result;
    }

    let root = if base_path.is_empty() { "/" } else { base_path };

    crate::kernel::ramfs::for_each_file(|name, is_dir| {
        if result.count >= MAX_GLOB_RESULTS {
            return;
        }

        // Filter by root path
        if !path_starts_with(name, root) {
            return;
        }

        // Match glob pattern
        if glob_match(pattern_bytes, name.as_bytes()) {
            let idx = result.count;
            let name_bytes = name.as_bytes();
            let plen = name_bytes.len().min(255);
            result.paths[idx][..plen].copy_from_slice(&name_bytes[..plen]);
            result.count += 1;
        }
    });

    result
}

// ============================================================
// NEW tool: subagent_spawn
// ============================================================

pub fn tool_subagent_spawn(task: &str, agent_type: &str, instructions: &str) -> ToolOutput {
    early_print("[TOOL] subagent_spawn: task='");
    early_print(task);
    early_print("' type='");
    early_print(agent_type);
    early_print("'\n");

    let id = unsafe {
        let id = SUBAGENT_NEXT_ID;
        SUBAGENT_NEXT_ID += 1;
        id
    };

    let mut out = [0u8; MAX_TOOL_OUTPUT];
    let id_str = u64_to_str(id);
    let mut pos = 0;

    let lines: &[&[u8]] = &[
        b"Sub-agent spawned:\n",
        b"  ID: ",
        id_str.as_bytes(),
        b"\n",
        b"  Type: ",
        agent_type.as_bytes(),
        b"\n",
        b"  Task: ",
        task.as_bytes(),
        b"\n",
        b"  Instructions: ",
        instructions.as_bytes(),
        b"\n",
        b"  Status: pending\n",
    ];

    for line in lines {
        if pos + line.len() > MAX_TOOL_OUTPUT - 1 {
            break;
        }
        out[pos..pos + line.len()].copy_from_slice(line);
        pos += line.len();
    }

    ToolOutput { result: ToolResult::Success, data: out, data_len: pos }
}

// ============================================================
// NEW tool: terminal
// ============================================================

pub fn tool_terminal(command: &str) -> ToolOutput {
    early_print("[TOOL] terminal: ");
    early_print(command);
    early_print("\n");

    let is_dangerous = command.starts_with("rm ") || command.starts_with("dd ") ||
                      command.starts_with("mkfs") || command.starts_with("format");

    if is_dangerous {
        early_print("[TOOL] Dangerous terminal command detected - approval required\n");
        let mut buf = [0u8; MAX_TOOL_OUTPUT];
        let msg = b"Dangerous command - approval required";
        let len = msg.len().min(MAX_TOOL_OUTPUT - 1);
        buf[..len].copy_from_slice(msg);
        return ToolOutput { result: ToolResult::NeedsApproval, data: buf, data_len: len };
    }

    let mut out = [0u8; MAX_TOOL_OUTPUT];
    let mut pos = 0;

    let lines: &[&[u8]] = &[
        b"[Terminal] Executing in shell context: ",
        command.as_bytes(),
        b"\n",
        b"[Terminal] CWD: /\n",
        b"[Terminal] Output:\n",
        b"  (command execution placeholder)\n",
        b"  Exit code: 0\n",
    ];

    for line in lines {
        if pos + line.len() > MAX_TOOL_OUTPUT - 1 {
            break;
        }
        out[pos..pos + line.len()].copy_from_slice(line);
        pos += line.len();
    }

    ToolOutput { result: ToolResult::Success, data: out, data_len: pos }
}

// ============================================================
// NEW tool: todo
// ============================================================

pub fn tool_todo(action: &str, task_id: Option<u64>, description: &str) -> ToolOutput {
    early_print("[TOOL] todo: action='");
    early_print(action);
    early_print("'\n");

    let mut out = [0u8; MAX_TOOL_OUTPUT];

    unsafe {
        match action {
            "add" | "create" => {
                match TODO_LIST.add(description) {
                    Ok(id) => {
                        let id_str = u64_to_str(id);
                        let parts: &[&[u8]] = &[
                            b"Todo item added:\n",
                            b"  ID: ",
                            id_str.as_bytes(),
                            b"\n",
                            b"  Description: ",
                            description.as_bytes(),
                            b"\n",
                        ];
                        let pos = assemble_msg(&mut out, parts);
                        ToolOutput {
                            result: ToolResult::Success,
                            data: out,
                            data_len: pos,
                        }
                    }
                    Err(e) => {
                        let msg = e.as_bytes();
                        let len = msg.len().min(MAX_TOOL_OUTPUT - 1);
                        out[..len].copy_from_slice(&msg[..len]);
                        ToolOutput {
                            result: ToolResult::Failure,
                            data: out,
                            data_len: len,
                        }
                    }
                }
            }
            "done" | "complete" => {
                match task_id {
                    Some(id) => {
                        match TODO_LIST.mark_done(id) {
                            Ok(()) => {
                                let msg = b"Todo item marked as done\n";
                                let len = msg.len().min(MAX_TOOL_OUTPUT - 1);
                                out[..len].copy_from_slice(&msg[..len]);
                                ToolOutput {
                                    result: ToolResult::Success,
                                    data: out,
                                    data_len: len,
                                }
                            }
                            Err(e) => {
                                let msg = e.as_bytes();
                                let len = msg.len().min(MAX_TOOL_OUTPUT - 1);
                                out[..len].copy_from_slice(&msg[..len]);
                                ToolOutput {
                                    result: ToolResult::Failure,
                                    data: out,
                                    data_len: len,
                                }
                            }
                        }
                    }
                    None => {
                        let msg = b"Error: task_id required for 'done' action\n";
                        let len = msg.len().min(MAX_TOOL_OUTPUT - 1);
                        out[..len].copy_from_slice(&msg[..len]);
                        ToolOutput {
                            result: ToolResult::Failure,
                            data: out,
                            data_len: len,
                        }
                    }
                }
            }
            "delete" | "remove" => {
                match task_id {
                    Some(id) => {
                        match TODO_LIST.delete(id) {
                            Ok(()) => {
                                let msg = b"Todo item deleted\n";
                                let len = msg.len().min(MAX_TOOL_OUTPUT - 1);
                                out[..len].copy_from_slice(&msg[..len]);
                                ToolOutput {
                                    result: ToolResult::Success,
                                    data: out,
                                    data_len: len,
                                }
                            }
                            Err(e) => {
                                let msg = e.as_bytes();
                                let len = msg.len().min(MAX_TOOL_OUTPUT - 1);
                                out[..len].copy_from_slice(&msg[..len]);
                                ToolOutput {
                                    result: ToolResult::Failure,
                                    data: out,
                                    data_len: len,
                                }
                            }
                        }
                    }
                    None => {
                        let msg = b"Error: task_id required for 'delete' action\n";
                        let len = msg.len().min(MAX_TOOL_OUTPUT - 1);
                        out[..len].copy_from_slice(&msg[..len]);
                        ToolOutput {
                            result: ToolResult::Failure,
                            data: out,
                            data_len: len,
                        }
                    }
                }
            }
            "list" | _ => {
                let pos = TODO_LIST.format(&mut out);
                ToolOutput {
                    result: ToolResult::Success,
                    data: out,
                    data_len: pos,
                }
            }
        }
    }
}

// ============================================================
// Helper: extract arg value from key-value pairs
// ============================================================

fn arg_value<'a>(args: &'a [(&str, &str)], key: &str) -> Option<&'a str> {
    for (k, v) in args {
        if *k == key {
            return Some(v);
        }
    }
    None
}

// ============================================================
// Helper: multi_edit key builder (no alloc)
// ============================================================

/// Build a key string like "old_0", "new_1", etc. into a fixed buffer.
fn edit_key<'b>(prefix: &str, index: usize, buf: &'b mut [u8; 16]) -> &'b str {
    let prefix_bytes = prefix.as_bytes();
    let mut pos = 0;
    if pos + prefix_bytes.len() <= 15 {
        buf[pos..pos + prefix_bytes.len()].copy_from_slice(prefix_bytes);
        pos += prefix_bytes.len();
    }
    if pos < 16 {
        let idx_str = u64_to_str(index as u64);
        let idx_bytes = idx_str.as_bytes();
        let copy_len = idx_bytes.len().min(16 - pos);
        if copy_len > 0 {
            buf[pos..pos + copy_len].copy_from_slice(&idx_bytes[..copy_len]);
            pos += copy_len;
        }
    }
    core::str::from_utf8(&buf[..pos]).unwrap_or("")
}

// ============================================================
// execute_tool — enhanced dispatch with metadata
// ============================================================

pub fn execute_tool(name: &str, args: &[(&str, &str)]) -> ToolResultExtended {
    let start_ms = time::get_uptime_ms();

    // Look up metadata — tool_name is always 'static
    let metadata = lookup_metadata(name);
    let tool_name: &'static str = match metadata {
        Some(m) => m.name,
        None => "unknown",
    };

    // Check if tool requires approval
    if let Some(meta) = metadata {
        if meta.requires_approval {
            early_print("[TOOL] Tool requires approval: ");
            early_print(name);
            early_print("\n");
            let elapsed = (time::get_uptime_ms() - start_ms) * 1000;
            ai_approval::create_approval(
                tool_name,
                "execute",
                tool_name,
                meta.description,
                true,
            );
            return ToolResultExtended::needs_approval(
                "Tool requires user approval. Use pending/approve commands.",
                tool_name,
                elapsed,
            );
            return ToolResultExtended::needs_approval(
                "Tool requires user approval. Use pending/approve commands.",
                tool_name,
                elapsed,
            );
        }
    }

    let result = match name {
        TOOL_NAME_READ => {
            let path = arg_value(args, "path").unwrap_or("");
            if path.is_empty() {
                ToolOutput::failure("Usage: read_file path=<path>")
            } else {
                tool_read_file(path)
            }
        }
        TOOL_NAME_WRITE => {
            let path = arg_value(args, "path").unwrap_or("");
            let content = arg_value(args, "content").unwrap_or("");
            if path.is_empty() || content.is_empty() {
                ToolOutput::failure("Usage: write_file path=<path> content=<content>")
            } else {
                tool_write_file(path, content)
            }
        }
        TOOL_NAME_EXEC => {
            let cmd = arg_value(args, "command").or_else(|| arg_value(args, "cmd")).unwrap_or("");
            if cmd.is_empty() {
                ToolOutput::failure("Usage: run_command command=<cmd>")
            } else {
                tool_run_command(cmd)
            }
        }
        TOOL_NAME_LIST => {
            let path = arg_value(args, "path").unwrap_or("/");
            tool_list_directory(path)
        }
        TOOL_NAME_SEARCH => {
            let query = arg_value(args, "query").unwrap_or("");
            let path = arg_value(args, "path").unwrap_or("/");
            if query.is_empty() {
                ToolOutput::failure("Usage: search query=<pattern> [path=<path>]")
            } else {
                tool_search(query, path)
            }
        }
        TOOL_NAME_EDIT => {
            let path = arg_value(args, "path").unwrap_or("");
            let old_str = arg_value(args, "old_str").unwrap_or("");
            let new_str = arg_value(args, "new_str").unwrap_or("");
            if path.is_empty() || old_str.is_empty() {
                ToolOutput::failure("Usage: edit_file path=<path> old_str=<text> new_str=<text>")
            } else {
                tool_edit_file(path, old_str, new_str)
            }
        }
        TOOL_NAME_MULTI_EDIT => {
            let path = arg_value(args, "path").unwrap_or("");
            if path.is_empty() {
                ToolOutput::failure("Usage: multi_edit path=<path> old_0=<text> new_0=<text> ...")
            } else {
                // Collect edit pairs: old_0/new_0, old_1/new_1, etc.
                let mut edit_pairs: [(&str, &str); 16] = [("", ""); 16];
                let mut edit_count: usize = 0;
                for i in 0..16usize {
                    let mut old_buf: [u8; 16] = [0u8; 16];
                    let mut new_buf: [u8; 16] = [0u8; 16];
                    let old_key = edit_key("old_", i, &mut old_buf);
                    let new_key = edit_key("new_", i, &mut new_buf);
                    let old_val = arg_value(args, old_key);
                    let new_val = arg_value(args, new_key);
                    match (old_val, new_val) {
                        (Some(o), Some(n)) => {
                            edit_pairs[edit_count] = (o, n);
                            edit_count += 1;
                        }
                        _ => break,
                    }
                }
                if edit_count == 0 {
                    ToolOutput::failure("No edit pairs found. Use old_0/new_0, old_1/new_1, etc.")
                } else {
                    tool_multi_edit(path, &edit_pairs[..edit_count])
                }
            }
        }
        TOOL_NAME_GLOB => {
            let pattern = arg_value(args, "pattern").unwrap_or("");
            let path = arg_value(args, "path").unwrap_or("/");
            if pattern.is_empty() {
                ToolOutput::failure("Usage: glob pattern=<glob> [path=<path>]")
            } else {
                tool_glob(pattern, path)
            }
        }
        TOOL_NAME_SUBAGENT => {
            let task = arg_value(args, "task").unwrap_or("");
            let agent_type = arg_value(args, "agent_type").unwrap_or("default");
            let instructions = arg_value(args, "instructions").unwrap_or("");
            if task.is_empty() {
                ToolOutput::failure(
                    "Usage: subagent_spawn task=<desc> agent_type=<type> [instructions=<instr>]"
                )
            } else {
                tool_subagent_spawn(task, agent_type, instructions)
            }
        }
        TOOL_NAME_TERMINAL => {
            let command = arg_value(args, "command").unwrap_or("");
            if command.is_empty() {
                ToolOutput::failure("Usage: terminal command=<cmd>")
            } else {
                tool_terminal(command)
            }
        }
        TOOL_NAME_TODO => {
            let action = arg_value(args, "action").unwrap_or("list");
            let desc = arg_value(args, "description").unwrap_or("");
            let task_id_str = arg_value(args, "task_id").unwrap_or("");
            let task_id: Option<u64> = if task_id_str.is_empty() {
                None
            } else {
                let mut id: u64 = 0;
                for b in task_id_str.bytes() {
                    if b >= b'0' && b <= b'9' {
                        id = id.wrapping_mul(10).wrapping_add((b - b'0') as u64);
                    } else {
                        break;
                    }
                }
                Some(id)
            };
            tool_todo(action, task_id, desc)
        }
        _ => {
            let mut buf = [0u8; MAX_TOOL_OUTPUT];
            let msg = b"Unknown tool";
            let len = msg.len();
            buf[..len].copy_from_slice(msg);
            ToolOutput { result: ToolResult::Failure, data: buf, data_len: len }
        }
    };

    let elapsed = (time::get_uptime_ms() - start_ms) * 1000;
    ToolResultExtended {
        success: result.result == ToolResult::Success,
        output: result,
        tool_name,
        execution_time_us: elapsed,
    }
}

// ============================================================
// execute_tool_with_approval — approval-gated tool dispatch
// ============================================================

/// Serialise an argument list into a fixed-size buffer for the
/// ApprovalContext.
fn format_args_to_buf(args: &[(&str, &str)], buf: &mut [u8; 512]) -> usize {
    let mut pos = 0;
    for (i, (k, v)) in args.iter().enumerate() {
        if i > 0 {
            if pos >= 511 {
                break;
            }
            buf[pos] = b' ';
            pos += 1;
        }
        let k_bytes = k.as_bytes();
        if pos + k_bytes.len() >= 511 {
            break;
        }
        buf[pos..pos + k_bytes.len()].copy_from_slice(k_bytes);
        pos += k_bytes.len();
        if pos >= 511 {
            break;
        }
        buf[pos] = b'=';
        pos += 1;
        let v_bytes = v.as_bytes();
        let remaining = 511 - pos;
        let copy_len = v_bytes.len().min(remaining);
        if copy_len > 0 {
            buf[pos..pos + copy_len].copy_from_slice(&v_bytes[..copy_len]);
            pos += copy_len;
        }
    }
    pos
}

/// Execute a tool with human-in-the-loop approval.
///
/// 1. Looks up `ToolMetadata` from the registry.
/// 2. If `requires_approval` is set:
///    a. Builds an `ApprovalContext` with the tool, a human-readable
///       reason, and serialised arguments.
///    b. Calls `ai_approval::request_approval` to enqueue the request.
///    c. Spins (blocking poll) until the request is resolved.
///    d. If approved, forwards to `execute_tool`.
///    e. If denied, returns `ToolResult::Denied`.
/// 3. If approval is not required, directly calls `execute_tool`.
pub fn execute_tool_with_approval(
    name: &str,
    args: &[(&str, &str)],
    agent_id: u64,
) -> ToolResult {
    // Look up metadata
    let metadata = lookup_metadata(name);

    // Check whether the tool requires human approval
    if let Some(meta) = metadata {
        if meta.requires_approval {
            // Determine which dangerous tool variant this is
            let dangerous = ai_approval::DangerousTool::from_name(name)
                .unwrap_or(ai_approval::DangerousTool::Exec);

            // Build a human-readable reason string
            let mut reason_buf = [0u8; 256];
            let tool_bytes = name.as_bytes();
            let mut rpos = 0;
            if rpos + tool_bytes.len() + 2 <= 255 {
                reason_buf[rpos..rpos + tool_bytes.len()].copy_from_slice(tool_bytes);
                rpos += tool_bytes.len();
                reason_buf[rpos] = b':';
                rpos += 1;
                reason_buf[rpos] = b' ';
                rpos += 1;
            }
            let reason_tail = b"requires approval";
            if rpos + reason_tail.len() <= 255 {
                reason_buf[rpos..rpos + reason_tail.len()].copy_from_slice(reason_tail);
                rpos += reason_tail.len();
            }

            // Serialise arguments
            let mut args_buf = [0u8; 512];
            let args_len = format_args_to_buf(args, &mut args_buf);

            let ctx = ai_approval::ApprovalContext {
                tool: dangerous,
                reason: reason_buf,
                reason_len: rpos,
                calling_agent: agent_id,
                tool_args: args_buf,
                tool_args_len: args_len,
            };

            let approval_id = ai_approval::request_approval(ctx);

            // --- blocking poll until resolved ---
            loop {
                if ai_approval::is_approved(approval_id) {
                    break;
                }
                if ai_approval::is_denied(approval_id) {
                    return ToolResult::Denied;
                }
                // Bare-metal spin — no scheduler yield available here;
                // the shell / supervisor will resolve via approve_request
                // or deny_request.
            }

            // Approved — execute the tool now and return
            let ext = execute_tool(name, args);
            return if ext.success {
                ToolResult::Success
            } else {
                ToolResult::Failure
            };
        }
    }

    // No approval required — execute directly
    let ext = execute_tool(name, args);
    if ext.success {
        ToolResult::Success
    } else {
        ToolResult::Failure
    }
}

// ============================================================
// Metadata lookup
// ============================================================

/// Look up tool metadata by name
pub fn lookup_metadata(name: &str) -> Option<&'static ToolMetadata> {
    for meta in TOOL_REGISTRY {
        if meta.name == name {
            return Some(meta);
        }
    }
    None
}

// ============================================================
// list_tools (updated)
// ============================================================

pub fn list_tools() -> &'static str {
    core::str::from_utf8(TOOL_LIST_STR).unwrap_or("AI tools available")
}

/// List tools with full metadata
pub fn list_tools_with_metadata() -> &'static str {
    static mut META_BUF: [u8; MAX_TOOL_OUTPUT] = [0u8; MAX_TOOL_OUTPUT];
    unsafe {
        let mut pos = 0;
        let header = b"AI Tools (with metadata):\n";
        if pos + header.len() <= MAX_TOOL_OUTPUT - 1 {
            META_BUF[pos..pos + header.len()].copy_from_slice(header);
            pos += header.len();
        }
        for meta in TOOL_REGISTRY {
            let line_start = b"  ";
            let sep = b" - ";
            let newline = b"\n";
            let name_bytes = meta.name.as_bytes();
            let cat_str: &[u8] = match meta.category {
                ToolCategory::Read => &b"Read"[..],
                ToolCategory::Write => &b"Write"[..],
                ToolCategory::Edit => &b"Edit"[..],
                ToolCategory::Search => &b"Search"[..],
                ToolCategory::Shell => &b"Shell"[..],
                ToolCategory::System => &b"System"[..],
                ToolCategory::Fs => &b"Fs"[..],
            };

            let total = line_start.len() + name_bytes.len() + sep.len() + cat_str.len()
                + if meta.requires_approval { b" [requires_approval]".len() } else { 0 }
                + if meta.read_before_write { b" [read_before_write]".len() } else { 0 }
                + newline.len();

            if pos + total > MAX_TOOL_OUTPUT - 1 {
                break;
            }

            META_BUF[pos..pos + line_start.len()].copy_from_slice(line_start);
            pos += line_start.len();
            META_BUF[pos..pos + name_bytes.len()].copy_from_slice(name_bytes);
            pos += name_bytes.len();
            META_BUF[pos..pos + sep.len()].copy_from_slice(sep);
            pos += sep.len();
            META_BUF[pos..pos + cat_str.len()].copy_from_slice(cat_str);
            pos += cat_str.len();

            if meta.requires_approval {
                let apro = b" [requires_approval]";
                META_BUF[pos..pos + apro.len()].copy_from_slice(apro);
                pos += apro.len();
            }
            if meta.read_before_write {
                let rbw = b" [read_before_write]";
                META_BUF[pos..pos + rbw.len()].copy_from_slice(rbw);
                pos += rbw.len();
            }

            META_BUF[pos..pos + newline.len()].copy_from_slice(newline);
            pos += newline.len();
        }
        core::str::from_utf8(&META_BUF[..pos]).unwrap_or("AI tools available")
    }
}

// ============================================================
// approve / deny (unchanged)
// ============================================================

pub fn approve_pending_tool(approval_id: u64) -> ToolOutput {
    if ai_approval::approve_action(approval_id) {
        early_print("[TOOL] Approval ");
        print_u64(approval_id);
        early_print(" granted\n");
        ToolOutput::success("Approval granted")
    } else {
        ToolOutput::failure("Approval not found or already processed")
    }
}

pub fn deny_pending_tool(approval_id: u64) -> ToolOutput {
    if ai_approval::deny_action(approval_id) {
        early_print("[TOOL] Approval ");
        print_u64(approval_id);
        early_print(" denied\n");
        ToolOutput::success("Approval denied")
    } else {
        ToolOutput::failure("Approval not found or already processed")
    }
}
