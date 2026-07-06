# ANKH-TERAX Integration Plan

## Overview

Merge TERAX's AI-native terminal concepts into ANKH's bare-metal kernel to create an **AI-native microkernel OS**.

---

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                    ANKH KERNEL (Rust)                       │
├─────────────────────────────────────────────────────────────┤
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────────┐  │
│  │ Agent System │  │ AI Shell     │  │ Tool Executor    │  │
│  │ (existing)   │  │ (NEW)        │  │ (NEW)            │  │
│  └──────────────┘  └──────────────┘  └──────────────────┘  │
│                                                             │
│  ┌──────────────────────────────────────────────────────┐  │
│  │              EXISTING KERNEL                          │  │
│  │  VFS · RAMFS · ELF · Scheduler · Syscalls · IPC     │  │
│  └──────────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────────┘
```

---

## Porting Guide: TERAX → ANKH

### Port from TERAX to ANKH

| TERAX Component | ANKH Target | Status |
|-----------------|-------------|--------|
| AI tools (read/write/exec) | `kernel/ai_tools.rs` | **TODO** |
| Security deny-list | `kernel/security.rs` | **TODO** |
| Chat sessions | `kernel/ai_chat.rs` | **TODO** |
| Approval flow | `kernel/approval.rs` | **TODO** |
| Agent priority/streaming | `kernel/agent.rs` | ✅ Existing |
| File ops | `kernel/vfs.rs` | ✅ Existing |

### NOT Portable (Architectural Mismatch)

| TERAX Component | Reason |
|-----------------|--------|
| React UI (xterm.js, CodeMirror) | No JS engine in bare-metal |
| Tauri IPC | No OS-level IPC |
| portable-pty | No pseudo-terminal support |
| Keyring (OS keychain) | No OS security APIs |
| Zustand stores | No dynamic memory allocator |

---

## Implementation Phases

### Phase 1: AI Shell Module
```
src/kernel/ai_shell.rs (NEW)
├── AI shell command loop
├── Tool registry
├── Chat history buffer
└── Approval state machine
```

### Phase 2: Tool Executor
```
src/kernel/ai_tools.rs (NEW)
├── tool_read_file()      → VFS
├── tool_write_file()     → VFS
├── tool_run_command()    → Syscalls
├── tool_search()         → VFS
├── tool_list_dir()       → VFS
└── approval flow for writes
```

### Phase 3: Security Layer
```
src/kernel/security.rs (NEW)
├── DENY_LIST paths (env, ssh, creds)
├── path validation
└── action approval queue
```

### Phase 4: Chat Sessions
```
src/kernel/ai_chat.rs (NEW)
├── Session struct (messages, state)
├── Session registry (max 16)
├── Message format matching
└── Persist to RAMFS
```

### Phase 5: Boot Integration
```
src/main.rs
├── Replace hlt loop with AI shell
├── Initialize tools & security
└── Welcome banner + AI prompt
```

---

## File Structure (After Merge)

```
src/
├── main.rs                    # Boot into AI shell
├── lib.rs
│
├── arch/                      # (unchanged)
│   ├── gdt.rs, idt.rs, isr.rs, etc.
│
├── kernel/
│   ├── mod.rs
│   ├── agent.rs               # ✅ Existing (523 lines)
│   ├── scheduler.rs           # ✅ Existing
│   ├── vfs.rs                 # ✅ Existing
│   ├── ramfs.rs               # ✅ Existing
│   ├── syscall.rs             # ✅ Existing
│   ├── capability.rs          # ✅ Existing
│   │
│   ├── ai_shell.rs            # ✨ NEW - Main shell
│   ├── ai_tools.rs            # ✨ NEW - Tool definitions
│   ├── ai_chat.rs             # ✨ NEW - Chat sessions
│   ├── ai_approval.rs         # ✨ NEW - Approval queue
│   └── security.rs           # ✨ NEW - Path deny-list
│
└── lib_no_std/               # (unchanged)
```

---

## Key Implementation Details

### 1. AI Shell Loop (ai_shell.rs)
```rust
pub fn run_shell() {
    print("ANKH AI Shell v0.1\n");
    print("Type 'help' for commands, 'ai' for agent\n");
    loop {
        prompt();
        let cmd = read_command();
        match cmd.as_str() {
            "help" => show_help(),
            "ai" => run_ai_mode(),
            "ls" | "cat" | "exec" => execute(cmd),
            _ => print("Unknown command\n"),
        }
    }
}
```

### 2. Tool Executor Pattern (ai_tools.rs)
```rust
pub trait AiTool {
    fn name(&self) -> &str;
    fn execute(&self, args: &[&str]) -> Result<String, ToolError>;
    fn needs_approval(&self) -> bool;
}

pub struct ReadFileTool;
pub struct WriteFileTool { needs_approval: true }
pub struct RunCommandTool { needs_approval: true }
```

### 3. Security Deny-List (security.rs)
```rust
static DENY_PATTERNS: [&str; 8] = [
    ".env", ".ssh/", "credentials",
    "secrets", ".git/config",
    "password", "token", "key",
];

pub fn is_denied(path: &str) -> bool {
    for pattern in DENY_PATTERNS {
        if path.contains(pattern) {
            return true;
        }
    }
    false
}
```

### 4. Approval Flow (ai_approval.rs)
```rust
pub struct ApprovalRequest {
    pub tool: String,
    pub args: Vec<String>,
    pub dangerous: bool,
}

pub struct ApprovalQueue {
    pending: [Option<ApprovalRequest>; 16],
    head: usize,
    tail: usize,
}
```

---

## Size Estimates

| File | Lines | Complexity |
|------|-------|------------|
| ai_shell.rs | ~200 | Medium |
| ai_tools.rs | ~300 | Medium |
| ai_chat.rs | ~250 | Medium |
| security.rs | ~80 | Low |
| ai_approval.rs | ~150 | Medium |

**Total new code: ~980 lines of Rust**

---

## Boot Sequence (After Merge)

```
kernel_main()
├── debug_print("[BOOT] ANKH AI Kernel v0.3.0")
├── agent::init()           # Already exists
├── scheduler::init()
├── vfs::init()
├── ramfs::init()
├── syscall::init()
├── security::init()        # NEW
├── ai_tools::init()        # NEW
├── ai_chat::init()         # NEW
├── ai_shell::run()         # NEW - enters interactive mode
```

---

## Command Line Interface (NEW)

After merge, ANKH will support:

```
ANKH Shell v0.3.0

$ help
Commands:
  ls <path>        List directory
  cat <file>       Read file
  write <file> <text>  Write file (requires approval)
  exec <bin>       Execute ELF binary
  ai <prompt>      Run AI agent with prompt
  ai-tools         List available AI tools
  sessions         List chat sessions
  approve <id>     Approve pending action
  deny <id>        Deny pending action

$ ai help me write a simple hello world program
[AI Agent]
> Thinking...
> I'll create a file for you.
> Action: write_file("hello.rs", "fn main() { println!(\"Hello\"); }")
> Awaiting approval...
>
> (user types 'approve 1')
> Approved. File written.
```

---

## Risks & Limitations

| Risk | Mitigation |
|------|------------|
| No network access | AI prompts must be pre-defined or use local models |
| No dynamic memory | Use fixed-size buffers, no Vec/HashMap |
| No GPU | No ML inference in kernel (use syscall interface) |
| Limited shell | PS/2 keyboard + VGA text only |

---

## Success Criteria

1. ✅ AI shell boots and accepts commands
2. ✅ File tools work (ls, cat, write)
3. ✅ Approval flow blocks dangerous writes
4. ✅ Security deny-list blocks secret paths
5. ✅ Chat sessions persist to RAMFS
6. ✅ Agent system tracks priority/resources

---

## Next Steps

1. Create `src/kernel/ai_shell.rs`
2. Create `src/kernel/ai_tools.rs`
3. Create `src/kernel/security.rs`
4. Create `src/kernel/ai_chat.rs`
5. Create `src/kernel/ai_approval.rs`
6. Update `src/main.rs` to boot into AI shell
7. Test in QEMU