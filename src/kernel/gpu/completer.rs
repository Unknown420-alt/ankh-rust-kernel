//! Tab Completion Engine — commands, files, paths
//!
//! Provides context-aware completion for:
//! - Built-in commands (first word)
//! - File paths (words starting with `/`, `.`, or `~`)
//! - Argument completion for known commands

// Known command list for autocomplete
const COMMANDS: &[&str] = &[
    "help", "cd", "pwd", "ls", "cat", "touch", "mkdir", "rm",
    "echo", "clear", "version", "uname", "uptime", "hostname",
    "whoami", "cpu", "mem", "df", "ps", "color", "neural", "edit",
];

/// A single completion result.
#[derive(Clone, Copy)]
pub struct Completion {
    pub text: [u8; 64],
    pub len: usize,
    /// 0 = file, 1 = command, 2 = directory
    pub kind: u8,
}

/// Context-aware tab completer.
pub struct Completer {
    /// Maximum completions to return.
    max_results: usize,
}

impl Completer {
    pub const fn new() -> Self {
        Completer { max_results: 32 }
    }

    /// Find the start of the word at `cursor` in `line`.
    pub fn word_start(&self, line: &[u8], cursor: usize) -> usize {
        if cursor == 0 { return 0; }
        let mut start = cursor;
        // Walk backward skipping non-space characters
        while start > 0 && line[start - 1] != b' ' {
            start -= 1;
        }
        start
    }

    /// Get the word at `cursor` in `line`.
    fn word_at<'a>(&self, line: &'a [u8], cursor: usize) -> &'a [u8] {
        let start = self.word_start(line, cursor);
        let end = cursor;
        &line[start..end]
    }

    /// Generate completions for the word at cursor.
    /// Returns the number of completions written.
    pub fn complete(&self, line: &[u8], cursor: usize, results: &mut [Completion]) -> usize {
        let word = self.word_at(line, cursor);
        let mut count = 0;

        if word.is_empty() {
            // Empty word — complete with all commands
            for cmd in COMMANDS {
                if count >= self.max_results { break; }
                results[count] = self.make_completion(cmd.as_bytes(), 1); // 1 = command
                count += 1;
            }
            return count;
        }

        // Check if this looks like a path (starts with / or .)
        let is_path = word[0] == b'/' || word[0] == b'.';

        if is_path {
            // Path completion
            count = self.complete_path(word, results);
            if count > 0 { return count; }
        }

        // Check if this is the first word (command completion)
        let is_first = {
            let mut found = true;
            for &b in line[..self.word_start(line, cursor)].iter() {
                if b != b' ' { found = false; break; }
            }
            found
        };

        if is_first || !is_path {
            // Command completion (prefix match)
            for cmd in COMMANDS {
                if count >= self.max_results { break; }
                let cmd_bytes = cmd.as_bytes();
                if cmd_bytes.len() >= word.len() {
                    let mut matches = true;
                    for i in 0..word.len() {
                        let wc = word[i].to_ascii_lowercase();
                        let cc = cmd_bytes[i].to_ascii_lowercase();
                        if wc != cc { matches = false; break; }
                    }
                    if matches {
                        results[count] = self.make_completion(cmd_bytes, 1); // 1 = command
                        count += 1;
                    }
                }
            }
        }

        // If we have command completions, return them even if path didn't match
        count
    }

    /// Complete file/directory paths using ramfs.
    /// `word` can be a relative or absolute path prefix.
    fn complete_path(&self, word: &[u8], results: &mut [Completion]) -> usize {
        // Extract directory part and file prefix
        let mut last_slash = 0usize;
        for i in (0..word.len()).rev() {
            if word[i] == b'/' {
                last_slash = i;
                break;
            }
        }

        let dir = &word[..=last_slash]; // includes the /
        let prefix = &word[last_slash + 1..];

        let mut count = 0;

        // Use ramfs to list directory entries
        let dir_str = core::str::from_utf8(if dir.is_empty() { b"/" } else { dir }).unwrap_or("/");
        crate::kernel::ramfs::for_each_file_in_dir(dir_str, |name, is_dir| {
            if count >= self.max_results { return; }
            let name_bytes = name.as_bytes();
            // Check prefix match
            if name_bytes.len() >= prefix.len() {
                let mut matches = true;
                for i in 0..prefix.len() {
                    if prefix[i] != name_bytes[i] {
                        // Case-insensitive fallback
                        if prefix[i].to_ascii_lowercase() != name_bytes[i].to_ascii_lowercase() {
                            matches = false;
                            break;
                        }
                    }
                }
                if matches {
                    let kind = if is_dir { 2u8 } else { 0u8 }; // 2 = directory, 0 = file
                    results[count] = self.make_completion(name_bytes, kind);
                    count += 1;
                }
            }
        });

        count
    }

    fn make_completion(&self, text: &[u8], kind: u8) -> Completion {
        let mut c = Completion {
            text: [0; 64],
            len: 0,
            kind,
        };
        let n = text.len().min(63);
        c.text[..n].copy_from_slice(&text[..n]);
        c.len = n;
        c
    }

    /// AI-powered completion: sends context to LLM and parses suggestions.
    /// Returns completions from AI response, or empty if LLM unavailable.
    pub fn complete_ai(&self, line: &[u8], cursor: usize, results: &mut [Completion]) -> usize {
        let word = self.word_at(line, cursor);
        if word.is_empty() { return 0; }

        // Build a prompt for the AI
        let line_str = unsafe { core::str::from_utf8_unchecked(line) };
        let prompt_start = if cursor < line.len() { cursor } else { line.len() };
        let context = unsafe { core::str::from_utf8_unchecked(&line[..prompt_start]) };

        let mut prompt_buf = [0u8; 512];
        let mut pos = 0;
        let prefix = b"Complete this shell command. Return ONLY the completion text, nothing else. Command so far: \"";
        for &b in prefix { if pos < 511 { prompt_buf[pos] = b; pos += 1; } }
        for &b in context.as_bytes() { if pos < 511 { prompt_buf[pos] = b; pos += 1; } }
        let suffix = b"\"";
        for &b in suffix { if pos < 511 { prompt_buf[pos] = b; pos += 1; } }
        prompt_buf[pos] = 0;

        let prompt = unsafe { core::str::from_utf8_unchecked(&prompt_buf[..pos]) };

        // Send to LLM
        let mut request = crate::kernel::llm_client::LlmRequest::new();
        request.add_message(crate::kernel::ai_chat::MessageRole::System,
            "You are a shell autocomplete engine. Return ONLY the completion text, no explanation.");
        request.add_message(crate::kernel::ai_chat::MessageRole::User, prompt);
        request.stream = false;

        let response = crate::kernel::llm_client::complete(&request);

        if response.success && response.content_len > 0 {
            let ai_text = response.content_str().trim();
            if !ai_text.is_empty() && ai_text.len() < 63 {
                let mut count = 0;
                results[count] = self.make_completion(ai_text.as_bytes(), 3); // 3 = AI suggestion
                count += 1;
                return count;
            }
        }

        0
    }
}
