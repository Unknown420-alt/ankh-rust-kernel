//! ANKH AI Shell - Interactive AI-native Shell
//!
//! Inspired by TERAX's AI chat interface, ported to bare-metal Rust.

use crate::kernel::io::early_print;
use crate::kernel::ai_approval;
use crate::kernel::ai_chat;
use crate::kernel::ai_tools;

const MAX_INPUT_LEN: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellMode {
    Normal,
    AiChat,
    ToolExec,
}

pub struct AiShell {
    pub mode: ShellMode,
    pub running: bool,
    pub cwd: [u8; 64],
    pub input_buf: [u8; MAX_INPUT_LEN],
    pub input_len: usize,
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

impl AiShell {
    pub const fn new() -> Self {
        let mut cwd = [0u8; 64];
        cwd[0] = b'/';
        AiShell {
            mode: ShellMode::Normal,
            running: true,
            cwd,
            input_buf: [0u8; MAX_INPUT_LEN],
            input_len: 0,
        }
    }

    pub fn init(&mut self) {
        early_print("\r\n==========================================\r\n");
        early_print("  ANKH AI Shell v0.3.0 - TERAX Edition\r\n");
        early_print("  AI-Native Capability-Secure Microkernel\r\n");
        early_print("==========================================\r\n");
        early_print("\n");
    }

    pub fn println(&self, s: &str) {
        early_print(s);
        early_print("\n");
    }

    fn prompt(&self) {
        let mut i = 0;
        while self.cwd[i] != 0 && i < 64 {
            i += 1;
        }
        early_print(core::str::from_utf8(&self.cwd[..i]).unwrap_or("/"));
        match self.mode {
            ShellMode::Normal => early_print(" $ "),
            ShellMode::AiChat => early_print(" [AI] $ "),
            ShellMode::ToolExec => early_print(" [TOOL] $ "),
        }
    }

    fn handle_command(&mut self) {
        if self.input_len == 0 {
            return;
        }

        let mut local_buf = [0u8; 256];
        let trimmed_len = {
            let cmd = core::str::from_utf8(&self.input_buf[..self.input_len]).unwrap_or("");
            let t = cmd.trim();
            if t.is_empty() {
                return;
            }
            let len = t.len().min(255);
            local_buf[..len].copy_from_slice(t.as_bytes());
            len
        };

        let trimmed = core::str::from_utf8(&local_buf[..trimmed_len]).unwrap_or("");
        let first = trimmed.as_bytes()[0];
        if first == b'h' && trimmed.starts_with("help") {
            self.cmd_help();
        } else if first == b'a' && trimmed.starts_with("ai ") {
            let prompt_len = trimmed.len() - 3;
            if prompt_len > 0 {
                let mut prompt_buf = [0u8; 256];
                let src = &trimmed[3..];
                let len = src.len().min(255);
                prompt_buf[..len].copy_from_slice(src.as_bytes());
                let prompt = core::str::from_utf8(&prompt_buf[..len]).unwrap_or("");
                self.cmd_ai(prompt);
            }
        } else if first == b't' && trimmed.starts_with("tools") {
            self.cmd_tools();
        } else if first == b's' && trimmed.starts_with("sessions") {
            self.cmd_sessions();
        } else if first == b'a' && trimmed.starts_with("approve ") {
            self.cmd_approve(trimmed);
        } else if first == b'd' && trimmed.starts_with("deny ") {
            self.cmd_deny(trimmed);
        } else if first == b'p' && trimmed.starts_with("pending") {
            self.cmd_pending();
        } else if first == b'l' && (trimmed == "ls" || trimmed.starts_with("ls ")) {
            self.cmd_ls(trimmed);
        } else if first == b'c' && (trimmed == "cat" || trimmed.starts_with("cat ") || trimmed.starts_with("read ")) {
            self.cmd_cat(trimmed);
        } else if first == b'w' && trimmed.starts_with("write ") {
            self.cmd_write(trimmed);
        } else if first == b'e' && trimmed.starts_with("exec ") {
            self.cmd_exec(trimmed);
        } else if first == b's' && trimmed.starts_with("search ") {
            self.cmd_search(trimmed);
        } else if first == b'e' && (trimmed == "exit" || trimmed == "quit") {
            self.println("Goodbye from ANKH AI Shell!");
            self.running = false;
        } else if first == b'm' && trimmed.starts_with("mode ") {
            self.cmd_mode_str(trimmed);
        } else if first == b's' && trimmed.starts_with("security") {
            self.cmd_security();
        } else {
            self.println("Unknown command. Type 'help' for commands.");
        }
    }

    fn cmd_help(&self) {
        self.println("ANKH AI Shell Commands:");
        self.println("  help              - Show this help");
        self.println("  ai <prompt>       - Run AI agent with prompt");
        self.println("  tools             - List available AI tools");
        self.println("  sessions          - List chat sessions");
        self.println("  pending           - Show pending approvals");
        self.println("  approve <id>      - Approve pending action");
        self.println("  deny <id>         - Deny pending action");
        self.println("  ls [path]         - List directory");
        self.println("  cat <file>        - Read file");
        self.println("  write <file> <content> - Write file");
        self.println("  exec <cmd>        - Execute command");
        self.println("  search <query> [path] - Search");
        self.println("  mode [normal|ai|tool] - Change shell mode");
        self.println("  security          - Show security status");
        self.println("  exit              - Exit shell");
    }

    fn cmd_ai(&mut self, prompt: &str) {
        if prompt.len() < 1 {
            self.println("Usage: ai <prompt>");
            return;
        }

        self.println("[AI] Processing prompt...");

        let session_id = ai_chat::create_session();
        match session_id {
            Some(id) => {
                early_print("[AI] Session created: ");
                print_u64(id);
                early_print("\n");
                ai_chat::set_active_session(Some(id));
                ai_chat::add_message(id, ai_chat::MessageRole::User, prompt);

                self.println("[AI] Simulated response: I'm an AI agent in the ANKH kernel.");
                self.println("[AI] I can help you with:");
                self.println("  - Reading and writing files");
                self.println("  - Executing commands");
                self.println("  - Searching for content");
                self.println("[AI] Note: Full AI inference requires external model connection.");

                ai_chat::add_message(id, ai_chat::MessageRole::Assistant, "AI capabilities placeholder.");

                self.cmd_pending();
            }
            None => {
                self.println("[AI] Failed to create session");
            }
        }
    }

    fn cmd_tools(&self) {
        early_print(ai_tools::list_tools());
    }

    fn cmd_sessions(&self) {
        let count = ai_chat::session_count();
        early_print("Active sessions: ");
        print_u64(count as u64);
        early_print("\n");

        let sessions = ai_chat::list_all_sessions();
        for i in 0..sessions.len() {
            if sessions[i].0 != 0 {
                early_print("  Session ");
                print_u64(sessions[i].0);
                early_print(" (created: ");
                print_u64(sessions[i].1);
                early_print(")\n");
            }
        }

        if let Some(active) = ai_chat::active_session() {
            early_print("Current: session ");
            print_u64(active);
            early_print("\n");
        }
    }

    fn cmd_approve(&self, input: &str) {
        if input.len() < 9 {
            self.println("Usage: approve <id>");
            return;
        }
        let id_str = &input[8..];
        if let Ok(id) = id_str.parse::<u64>() {
            let result = ai_tools::approve_pending_tool(id);
            self.println(result.as_str());
        } else {
            self.println("Invalid ID");
        }
    }

    fn cmd_deny(&self, input: &str) {
        if input.len() < 5 {
            self.println("Usage: deny <id>");
            return;
        }
        let id_str = &input[5..];
        if let Ok(id) = id_str.parse::<u64>() {
            let result = ai_tools::deny_pending_tool(id);
            self.println(result.as_str());
        } else {
            self.println("Invalid ID");
        }
    }

    fn cmd_pending(&self) {
        let pending = ai_approval::pending_count();
        early_print("Pending approvals: ");
        print_u64(pending as u64);
        early_print("\n");
        if pending == 0 {
            self.println("  (none)");
        }
    }

    fn cmd_ls(&self, input: &str) {
        let path = if input.len() > 3 { &input[3..] } else { "/" };
        let result = ai_tools::tool_list_directory(path);
        self.println(result.as_str());
    }

    fn cmd_cat(&self, input: &str) {
        let file = if input.starts_with("cat ") {
            &input[4..]
        } else if input.starts_with("read ") {
            &input[5..]
        } else {
            ""
        };
        if file.is_empty() {
            self.println("Usage: cat <file>");
            return;
        }
        let result = ai_tools::tool_read_file(file);
        self.println(result.as_str());
    }

    fn cmd_write(&self, input: &str) {
        if input.len() < 7 {
            self.println("Usage: write <file> <content>");
            return;
        }
        let rest = &input[6..];
        let space_idx = rest.find(' ').unwrap_or(0);
        if space_idx == 0 {
            self.println("Usage: write <file> <content>");
            return;
        }
        let (file, content) = rest.split_at(space_idx);
        let content = if content.len() > 0 { &content[1..] } else { "" };
        let result = ai_tools::tool_write_file(file, content);
        self.println(result.as_str());
    }

    fn cmd_exec(&self, input: &str) {
        if input.len() < 5 {
            self.println("Usage: exec <command>");
            return;
        }
        let cmd = &input[5..];
        let result = ai_tools::tool_run_command(cmd);
        self.println(result.as_str());
    }

    fn cmd_search(&self, input: &str) {
        if input.len() < 8 {
            self.println("Usage: search <query> [path]");
            return;
        }
        let rest = &input[7..];
        let space_idx = rest.find(' ').unwrap_or(rest.len());
        let (query, path) = rest.split_at(space_idx);
        let path = if path.len() > 0 { &path[1..] } else { "/" };
        let result = ai_tools::tool_search(query, path);
        self.println(result.as_str());
    }

    fn cmd_mode(&mut self, mode_arg: &str) {
        self.cmd_mode_str(mode_arg);
    }

    fn cmd_mode_str(&mut self, mode_arg: &str) {
        if mode_arg.is_empty() {
            match self.mode {
                ShellMode::Normal => self.println("Current mode: normal"),
                ShellMode::AiChat => self.println("Current mode: ai-chat"),
                ShellMode::ToolExec => self.println("Current mode: tool-exec"),
            }
            return;
        }

        match mode_arg {
            "normal" => {
                self.mode = ShellMode::Normal;
                self.println("Mode changed to: normal");
            }
            "ai" => {
                self.mode = ShellMode::AiChat;
                self.println("Mode changed to: ai-chat");
            }
            "tool" => {
                self.mode = ShellMode::ToolExec;
                self.println("Mode changed to: tool-exec");
            }
            _ => self.println("Usage: mode [normal|ai|tool]"),
        }
    }

    fn cmd_security(&self) {
        self.println("Security Status:");
        self.println("  Deny-list patterns: 16");
        self.println("  Secure paths: .env, .ssh, credentials, secrets");
        self.println("  Path traversal protection: active");
        self.println("  Approval queue: enabled");
    }

    pub fn run(&mut self) {
        self.init();
        self.println("Type 'help' for commands, 'ai <prompt>' to start AI session\n");

        while self.running {
            self.prompt();
            self.handle_command();
            self.clear_input();
        }
    }

    pub fn clear_input(&mut self) {
        self.input_len = 0;
        for i in 0..MAX_INPUT_LEN {
            self.input_buf[i] = 0;
        }
    }

    pub fn push_char(&mut self, c: u8) {
        if self.input_len < MAX_INPUT_LEN - 1 {
            self.input_buf[self.input_len] = c;
            self.input_len += 1;
        }
    }

    pub fn backspace(&mut self) {
        if self.input_len > 0 {
            self.input_len -= 1;
            self.input_buf[self.input_len] = 0;
        }
    }
}

pub static mut AI_SHELL: AiShell = AiShell::new();

pub fn init() {
    early_print("[AI_SHELL] AI Shell initialized\n");
}

pub fn run_shell() {
    unsafe {
        AI_SHELL.run();
    }
}