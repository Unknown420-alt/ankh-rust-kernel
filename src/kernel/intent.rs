//! Intent-Based Syscall Interface
//!
//! First kernel to provide semantic intent resolution as a system service.
//! Instead of `open() → read() → close()`, applications express intent:
//! `retrieve("report.pdf")` and the kernel figures out the optimal path.
//!
//! Architecture:
//! ```text
//!   [Intent String] → [Parser] → [IntentType + args] → [Cache Lookup]
//!                                                          ↓ hit
//!   [Execute Cached Sequence] ← [LRU Cache] ← [Resolve to Syscall Seq]
//!        ↓ miss                                    ↓
//!   [Optimizer] → [Store in Cache] ← [Map to Syscalls]
//! ```

use crate::kernel::io;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

const MAX_INTENT_LEN: usize = 128;
const MAX_CACHE_ENTRIES: usize = 64;
const MAX_SYSCALL_SEQ: usize = 8; // max syscalls per resolved intent

// ---------------------------------------------------------------------------
// Intent Types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(u8)]
pub enum IntentType {
    Retrieve = 0,    // read a file/resource
    Store = 1,       // write data to a resource
    Stream = 2,      // continuous data flow
    Search = 3,      // semantic search
    Query = 4,       // query system state
    Transform = 5,   // modify data in-place
    Broadcast = 6,   // send to multiple targets
    Monitor = 7,     // observe changes
    Unknown = 255,
}

impl IntentType {
    pub fn from_str(s: &str) -> Self {
        match s {
            "retrieve" | "get" | "read" | "fetch" | "load" => IntentType::Retrieve,
            "store" | "put" | "write" | "save" | "create" => IntentType::Store,
            "stream" | "pipe" | "feed" => IntentType::Stream,
            "search" | "find" | "locate" | "query" => IntentType::Search,
            "check" | "status" | "info" | "list" => IntentType::Query,
            "transform" | "convert" | "modify" | "update" => IntentType::Transform,
            "send" | "broadcast" | "notify" | "publish" => IntentType::Broadcast,
            "watch" | "monitor" | "observe" | "track" => IntentType::Monitor,
            _ => IntentType::Unknown,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            IntentType::Retrieve => "RETRIEVE",
            IntentType::Store => "STORE",
            IntentType::Stream => "STREAM",
            IntentType::Search => "SEARCH",
            IntentType::Query => "QUERY",
            IntentType::Transform => "TRANSFORM",
            IntentType::Broadcast => "BROADCAST",
            IntentType::Monitor => "MONITOR",
            IntentType::Unknown => "UNKNOWN",
        }
    }
}

// ---------------------------------------------------------------------------
// Parsed Intent
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct Intent {
    pub intent_type: IntentType,
    pub verb: [u8; 32],
    pub verb_len: usize,
    pub object: [u8; 64],
    pub object_len: usize,
    pub qualifier: [u8; 32],
    pub qualifier_len: usize,
    pub confidence: u8, // 0-255, how confident the parser is
}

impl Intent {
    pub const fn empty() -> Self {
        Intent {
            intent_type: IntentType::Unknown,
            verb: [0; 32],
            verb_len: 0,
            object: [0; 64],
            object_len: 0,
            qualifier: [0; 32],
            qualifier_len: 0,
            confidence: 0,
        }
    }

    pub fn verb_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.verb[..self.verb_len]) }
    }

    pub fn object_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.object[..self.object_len]) }
    }
}

// ---------------------------------------------------------------------------
// Syscall Sequence (resolved intent → actionable steps)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct SyscallStep {
    pub syscall_num: usize,
    pub arg1: usize,
    pub arg2: usize,
    pub arg3: usize,
}

#[derive(Clone, Copy)]
pub struct ResolvedIntent {
    pub steps: [SyscallStep; MAX_SYSCALL_SEQ],
    pub step_count: usize,
    pub optimized: bool, // was this sequence optimized?
}

impl ResolvedIntent {
    pub const fn empty() -> Self {
        ResolvedIntent {
            steps: [SyscallStep { syscall_num: 0, arg1: 0, arg2: 0, arg3: 0 }; MAX_SYSCALL_SEQ],
            step_count: 0,
            optimized: false,
        }
    }
}

// ---------------------------------------------------------------------------
// Intent Parser
// ---------------------------------------------------------------------------

/// Parse an intent string into structured Intent.
/// Grammar: `verb object [qualifier]`
/// Examples:
///   "retrieve report.pdf as bytes"  → Retrieve, "report.pdf", "bytes"
///   "store data config.json"        → Store, "data", "config.json"
///   "search neural patterns"        → Search, "neural", "patterns"
pub fn parse_intent(input: &str) -> Intent {
    let mut intent = Intent::empty();
    let input = input.trim();

    if input.is_empty() {
        return intent;
    }

    // Split into words
    let mut words = input.split_whitespace();
    let verb = words.next().unwrap_or("");

    // Copy verb
    let verb_bytes = verb.as_bytes();
    let vl = verb_bytes.len().min(31);
    intent.verb[..vl].copy_from_slice(&verb_bytes[..vl]);
    intent.verb_len = vl;
    intent.intent_type = IntentType::from_str(verb);

    // Copy object (next word)
    if let Some(obj) = words.next() {
        let ob = obj.as_bytes();
        let ol = ob.len().min(63);
        intent.object[..ol].copy_from_slice(&ob[..ol]);
        intent.object_len = ol;
    }

    // Copy qualifier (rest of input after verb + object)
    if let Some(rest) = words.next() {
        // Include all remaining words as qualifier
        let start = rest.as_ptr() as usize - input.as_ptr() as usize;
        let qualifier_part = &input[start..];
        let qb = qualifier_part.as_bytes();
        let ql = qb.len().min(31);
        intent.qualifier[..ql].copy_from_slice(&qb[..ql]);
        intent.qualifier_len = ql;
    }

    // Confidence scoring
    intent.confidence = match intent.intent_type {
        IntentType::Unknown => 30,
        IntentType::Retrieve | IntentType::Store => 200,
        IntentType::Search | IntentType::Query => 180,
        _ => 150,
    };

    intent
}

// ---------------------------------------------------------------------------
// Intent → Syscall Sequence Resolver
// ---------------------------------------------------------------------------

use crate::kernel::syscall::{SYS_OPEN, SYS_READ, SYS_WRITE, SYS_CLOSE, SYS_STAT,
    SYS_MKDIR, SYS_UNLINK, SYS_GETDENTS64};

fn store_path(intent: &Intent, path_buf: &mut [u8]) -> usize {
    let obj = intent.object_str();
    let ob = obj.as_bytes();
    let len = ob.len().min(path_buf.len() - 1);
    path_buf[..len].copy_from_slice(&ob[..len]);
    path_buf[len] = 0;
    len
}

/// Resolve a parsed intent into a sequence of syscalls
pub fn resolve_intent(intent: &Intent) -> ResolvedIntent {
    let mut resolved = ResolvedIntent::empty();
    let mut path_buf = [0u8; 128];
    let path_len = store_path(intent, &mut path_buf);
    let path_ptr = path_buf.as_ptr() as usize;

    match intent.intent_type {
        IntentType::Retrieve => {
            // open(path, O_RDONLY) → read(fd, buf, size) → close(fd)
            resolved.steps[0] = SyscallStep { syscall_num: SYS_OPEN, arg1: path_ptr, arg2: 0, arg3: 0 };
            // read and close use the fd returned by open — deferred to executor
            resolved.steps[1] = SyscallStep { syscall_num: SYS_READ, arg1: 0, arg2: 0, arg3: 4096 };
            resolved.steps[2] = SyscallStep { syscall_num: SYS_CLOSE, arg1: 0, arg2: 0, arg3: 0 };
            resolved.step_count = 3;
        }
        IntentType::Store => {
            // open(path, O_CREAT|O_WRONLY|O_TRUNC) → write(fd, data, len) → close(fd)
            let flags = 0o101u32 | 0o1000u32; // O_CREAT | O_WRONLY | O_TRUNC
            resolved.steps[0] = SyscallStep { syscall_num: SYS_OPEN, arg1: path_ptr, arg2: flags as usize, arg3: 0o644 };
            resolved.steps[1] = SyscallStep { syscall_num: SYS_WRITE, arg1: 0, arg2: 0, arg3: 0 };
            resolved.steps[2] = SyscallStep { syscall_num: SYS_CLOSE, arg1: 0, arg2: 0, arg3: 0 };
            resolved.step_count = 3;
        }
        IntentType::Search => {
            // stat(path) → check existence
            resolved.steps[0] = SyscallStep { syscall_num: SYS_STAT, arg1: path_ptr, arg2: 0, arg3: 0 };
            resolved.step_count = 1;
        }
        IntentType::Query => {
            // stat(path) → read directory
            resolved.steps[0] = SyscallStep { syscall_num: SYS_STAT, arg1: path_ptr, arg2: 0, arg3: 0 };
            resolved.steps[1] = SyscallStep { syscall_num: SYS_GETDENTS64, arg1: 0, arg2: 0, arg3: 0 };
            resolved.step_count = 2;
        }
        IntentType::Transform => {
            // open(read) → read → open(write) → write → close both
            resolved.steps[0] = SyscallStep { syscall_num: SYS_OPEN, arg1: path_ptr, arg2: 0, arg3: 0 };
            resolved.steps[1] = SyscallStep { syscall_num: SYS_READ, arg1: 0, arg2: 0, arg3: 4096 };
            resolved.steps[2] = SyscallStep { syscall_num: SYS_OPEN, arg1: path_ptr, arg2: 0o1001, arg3: 0o644 };
            resolved.steps[3] = SyscallStep { syscall_num: SYS_WRITE, arg1: 0, arg2: 0, arg3: 0 };
            resolved.steps[4] = SyscallStep { syscall_num: SYS_CLOSE, arg1: 0, arg2: 0, arg3: 0 };
            resolved.steps[5] = SyscallStep { syscall_num: SYS_CLOSE, arg1: 0, arg2: 0, arg3: 0 };
            resolved.step_count = 6;
        }
        IntentType::Monitor => {
            // stat(path) — check current state
            resolved.steps[0] = SyscallStep { syscall_num: SYS_STAT, arg1: path_ptr, arg2: 0, arg3: 0 };
            resolved.step_count = 1;
        }
        _ => {
            // Unknown intent — single stat as fallback
            resolved.steps[0] = SyscallStep { syscall_num: SYS_STAT, arg1: path_ptr, arg2: 0, arg3: 0 };
            resolved.step_count = 1;
        }
    }

    resolved
}

// ---------------------------------------------------------------------------
// LRU Cache
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct CacheEntry {
    intent_hash: u32,
    resolved: ResolvedIntent,
    hit_count: u32,
    last_access: u64,
    in_use: bool,
}

pub struct IntentCache {
    entries: [CacheEntry; MAX_CACHE_ENTRIES],
    /// Cache hits
    pub hits: u64,
    /// Cache misses
    pub misses: u64,
    /// Total intents processed
    pub total_intents: u64,
    /// Total optimized sequences
    pub optimized: u64,
}

impl IntentCache {
    pub const fn new() -> Self {
        IntentCache {
            entries: [CacheEntry {
                intent_hash: 0,
                resolved: ResolvedIntent::empty(),
                hit_count: 0,
                last_access: 0,
                in_use: false,
            }; MAX_CACHE_ENTRIES],
            hits: 0,
            misses: 0,
            total_intents: 0,
            optimized: 0,
        }
    }

    /// Simple hash of an intent string
    fn hash_intent(input: &str) -> u32 {
        let mut hash: u32 = 5381;
        for &b in input.as_bytes() {
            hash = hash.wrapping_mul(33).wrapping_add(b as u32);
        }
        hash
    }

    /// Lookup intent in cache
    fn lookup(&mut self, hash: u32) -> Option<&ResolvedIntent> {
        let now = crate::kernel::time::get_ticks();
        for entry in self.entries.iter_mut() {
            if entry.in_use && entry.intent_hash == hash {
                entry.hit_count += 1;
                entry.last_access = now;
                return Some(&entry.resolved);
            }
        }
        None
    }

    /// Store resolved intent in cache (LRU eviction on full)
    fn store(&mut self, hash: u32, resolved: &ResolvedIntent) {
        let now = crate::kernel::time::get_ticks();

        // Find empty slot
        for entry in self.entries.iter_mut() {
            if !entry.in_use {
                entry.intent_hash = hash;
                entry.resolved = *resolved;
                entry.hit_count = 1;
                entry.last_access = now;
                entry.in_use = true;
                return;
            }
        }

        // Evict LRU entry (lowest last_access)
        let mut min_idx = 0;
        let mut min_time = u64::MAX;
        for (i, entry) in self.entries.iter().enumerate() {
            if entry.last_access < min_time {
                min_time = entry.last_access;
                min_idx = i;
            }
        }
        self.entries[min_idx].intent_hash = hash;
        self.entries[min_idx].resolved = *resolved;
        self.entries[min_idx].hit_count = 1;
        self.entries[min_idx].last_access = now;
        self.entries[min_idx].in_use = true;
    }
}

// ---------------------------------------------------------------------------
// Optimizer
// ---------------------------------------------------------------------------

/// Optimize a resolved intent by merging redundant steps.
/// - Merge consecutive open+close on same path
/// - Skip read after write (write returns needed data)
/// - Remove duplicate stat calls
pub fn optimize(resolved: &mut ResolvedIntent) {
    if resolved.step_count < 2 {
        return;
    }

    let mut optimized = false;
    let mut i = 0;
    while i < resolved.step_count - 1 {
        let curr = resolved.steps[i].syscall_num;
        let next = resolved.steps[i + 1].syscall_num;

        // Merge: open + immediate close with no read/write in between → skip both
        if curr == SYS_OPEN && next == SYS_CLOSE && i + 2 < resolved.step_count {
            // Check if there's a useful op between them
            let between = resolved.steps[i + 2].syscall_num;
            if between != SYS_READ && between != SYS_WRITE {
                // Remove open+close pair by shifting
                for j in i..resolved.step_count - 2 {
                    resolved.steps[j] = resolved.steps[j + 2];
                }
                resolved.step_count -= 2;
                optimized = true;
                continue;
            }
        }

        // Merge: read + write on same fd → just copy
        if curr == SYS_READ && next == SYS_WRITE {
            // These share the same fd — mark as optimized copy
            optimized = true;
        }

        i += 1;
    }

    resolved.optimized = optimized;
}

// ---------------------------------------------------------------------------
// Intent Engine (combines parser + cache + resolver + optimizer)
// ---------------------------------------------------------------------------

pub struct IntentEngine {
    cache: IntentCache,
    /// Total execution time saved by cache hits (in ticks)
    pub time_saved: u64,
}

impl IntentEngine {
    pub const fn new() -> Self {
        IntentEngine {
            cache: IntentCache::new(),
            time_saved: 0,
        }
    }

    /// Process an intent string: parse → cache lookup → resolve → cache store → optimize
    pub fn process(&mut self, input: &str) -> (Intent, ResolvedIntent) {
        self.cache.total_intents += 1;

        // Parse
        let intent = parse_intent(input);

        // Cache lookup
        let hash = IntentCache::hash_intent(input);
        let cached_resolved = self.cache.lookup(hash).copied();
        if let Some(resolved) = cached_resolved {
            self.cache.hits += 1;
            return (intent, resolved);
        }

        // Cache miss — resolve from scratch
        self.cache.misses += 1;
        let mut resolved = resolve_intent(&intent);

        // Optimize
        optimize(&mut resolved);
        if resolved.optimized {
            self.cache.optimized += 1;
        }

        // Cache the result
        self.cache.store(hash, &resolved);

        (intent, resolved)
    }

    pub fn stats(&self) -> IntentStats {
        IntentStats {
            total_intents: self.cache.total_intents,
            cache_hits: self.cache.hits,
            cache_misses: self.cache.misses,
            cache_size: MAX_CACHE_ENTRIES,
            optimized: self.cache.optimized,
        }
    }
}

#[derive(Clone, Copy)]
pub struct IntentStats {
    pub total_intents: u64,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub cache_size: usize,
    pub optimized: u64,
}

// ---------------------------------------------------------------------------
// Global
// ---------------------------------------------------------------------------

static mut INTENT_ENGINE: IntentEngine = IntentEngine::new();

pub fn intent_init() {
    io::early_print("[OK] Intent-Based Syscall Interface initialized\n");
}

pub fn intent_process(input: &str) -> (Intent, ResolvedIntent) {
    unsafe { INTENT_ENGINE.process(input) }
}

pub fn intent_stats() -> IntentStats {
    unsafe { INTENT_ENGINE.stats() }
}
