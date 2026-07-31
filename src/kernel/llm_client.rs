//! LLM Client — HTTP client for OpenAI-compatible LLM APIs
//!
//! Connects to local LLM servers (Ollama, llama.cpp, vLLM) or remote APIs.
//! Supports streaming responses via chunked transfer encoding.

use crate::kernel::io::early_print;
use crate::kernel::http::{HttpClient, HttpRequest, HttpResponse, HttpMethod};
use crate::kernel::ai_chat::{self, ChatManager, ChatSession, MessageRole};

// ── Constants ────────────────────────────────────────────────

const MAX_API_URL: usize = 128;
const MAX_MODEL_NAME: usize = 64;
const MAX_PROMPT: usize = 4096;
const MAX_RESPONSE: usize = 16384;

// ── LLM Provider ─────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LlmProvider {
    Ollama,      // localhost:11434
    LlamaCpp,    // localhost:8080
    Vllm,        // localhost:8000
    OpenAI,      // api.openai.com (requires TLS - simulated)
    Custom,      // user-specified
}

impl LlmProvider {
    pub fn default_host(&self) -> &'static str {
        match self {
            LlmProvider::Ollama => "127.0.0.1",
            LlmProvider::LlamaCpp => "127.0.0.1",
            LlmProvider::Vllm => "127.0.0.1",
            LlmProvider::OpenAI => "104.18.2.15",
            LlmProvider::Custom => "127.0.0.1",
        }
    }

    pub fn default_port(&self) -> u16 {
        match self {
            LlmProvider::Ollama => 11434,
            LlmProvider::LlamaCpp => 8080,
            LlmProvider::Vllm => 8000,
            LlmProvider::OpenAI => 443,
            LlmProvider::Custom => 8080,
        }
    }

    pub fn default_model(&self) -> &'static str {
        match self {
            LlmProvider::Ollama => "llama3.2",
            LlmProvider::LlamaCpp => "model",
            LlmProvider::Vllm => "facebook/opt-125m",
            LlmProvider::OpenAI => "gpt-3.5-turbo",
            LlmProvider::Custom => "model",
        }
    }
}

// ── LLM Configuration ────────────────────────────────────────

pub struct LlmConfig {
    pub provider: LlmProvider,
    pub host: [u8; MAX_API_URL],
    pub host_len: usize,
    pub port: u16,
    pub model: [u8; MAX_MODEL_NAME],
    pub model_len: usize,
    pub api_key: [u8; 128],
    pub api_key_len: usize,
    pub temperature: f32,
    pub max_tokens: u32,
    pub stream: bool,
}

impl LlmConfig {
    pub fn new(provider: LlmProvider) -> Self {
        let host = provider.default_host().as_bytes();
        let model = provider.default_model().as_bytes();
        let mut hbuf = [0u8; MAX_API_URL];
        let hlen = host.len().min(MAX_API_URL - 1);
        let mut i = 0;
        while i < hlen { hbuf[i] = host[i]; i += 1; }
        let mut mbuf = [0u8; MAX_MODEL_NAME];
        let mlen = model.len().min(MAX_MODEL_NAME - 1);
        i = 0;
        while i < mlen { mbuf[i] = model[i]; i += 1; }

        LlmConfig {
            provider,
            host: hbuf,
            host_len: hlen,
            port: provider.default_port(),
            model: mbuf,
            model_len: mlen,
            api_key: [0u8; 128],
            api_key_len: 0,
            temperature: 0.7,
            max_tokens: 2048,
            stream: true,
        }
    }

    pub fn host_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.host[..self.host_len]) }
    }

    pub fn model_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.model[..self.model_len]) }
    }

    pub fn set_host(&mut self, host: &str) {
        let bytes = host.as_bytes();
        let len = bytes.len().min(MAX_API_URL - 1);
        self.host[..len].copy_from_slice(&bytes[..len]);
        self.host_len = len;
    }

    pub fn set_model(&mut self, model: &str) {
        let bytes = model.as_bytes();
        let len = bytes.len().min(MAX_MODEL_NAME - 1);
        self.model[..len].copy_from_slice(&bytes[..len]);
        self.model_len = len;
    }
}

// ── LLM Request ──────────────────────────────────────────────

pub struct LlmRequest {
    pub messages: [(MessageRole, [u8; MAX_PROMPT]); 32],
    pub message_count: usize,
    pub stream: bool,
    pub temperature: f32,
    pub max_tokens: u32,
}

impl LlmRequest {
    pub fn new() -> Self {
        let mut msgs = [(MessageRole::User, [0u8; MAX_PROMPT]); 32];
        // Zero-init all message buffers
        for i in 0..32 {
            msgs[i].1 = [0u8; MAX_PROMPT];
        }
        LlmRequest {
            messages: msgs,
            message_count: 0,
            stream: true,
            temperature: 0.7,
            max_tokens: 2048,
        }
    }

    pub fn add_message(&mut self, role: MessageRole, content: &str) {
        if self.message_count >= 32 { return; }
        let bytes = content.as_bytes();
        let len = bytes.len().min(MAX_PROMPT - 1);
        let mut buf = [0u8; MAX_PROMPT];
        let mut i = 0;
        while i < len { buf[i] = bytes[i]; i += 1; }
        self.messages[self.message_count] = (role, buf);
        self.message_count += 1;
    }

    /// Serialize to JSON for OpenAI-compatible API.
    pub fn to_json(&self, buf: &mut [u8]) -> usize {
        let mut pos = 0;

        // Opening
        let start = b"{\"model\":\"";
        for &b in start { if pos < buf.len() { buf[pos] = b; pos += 1; } }

        // Model name will be inserted by caller - placeholder
        let placeholder = b"MODEL";
        for &b in placeholder { if pos < buf.len() { buf[pos] = b; pos += 1; } }

        let mid = b"\",\"messages\":[";
        for &b in mid { if pos < buf.len() { buf[pos] = b; pos += 1; } }

        // Messages
        for i in 0..self.message_count {
            if i > 0 {
                if pos < buf.len() { buf[pos] = b','; pos += 1; }
            }
            let (role, ref content) = self.messages[i];
            let role_str: &[u8] = match role {
                MessageRole::System => b"system",
                MessageRole::User => b"user",
                MessageRole::Assistant => b"assistant",
                MessageRole::Tool => b"tool",
            };

            let role_prefix = b"{\"role\":\"";
            for &b in role_prefix { if pos < buf.len() { buf[pos] = b; pos += 1; } }
            for &b in role_str { if pos < buf.len() { buf[pos] = b; pos += 1; } }
            let content_mid = b"\",\"content\":\"";
            for &b in content_mid { if pos < buf.len() { buf[pos] = b; pos += 1; } }

            // Content (escape special chars)
            let mut ci = 0;
            while ci < MAX_PROMPT && content[ci] != 0 {
                let ch = content[ci];
                match ch {
                    b'\"' => { if pos + 1 < buf.len() { buf[pos] = b'\\'; buf[pos + 1] = b'"'; pos += 2; } }
                    b'\\' => { if pos + 1 < buf.len() { buf[pos] = b'\\'; buf[pos + 1] = b'\\'; pos += 2; } }
                    b'\n' => { if pos + 1 < buf.len() { buf[pos] = b'\\'; buf[pos + 1] = b'n'; pos += 2; } }
                    b'\r' => { if pos + 1 < buf.len() { buf[pos] = b'\\'; buf[pos + 1] = b'r'; pos += 2; } }
                    b'\t' => { if pos + 1 < buf.len() { buf[pos] = b'\\'; buf[pos + 1] = b't'; pos += 2; } }
                    _ => { if pos < buf.len() { buf[pos] = ch; pos += 1; } }
                }
                ci += 1;
            }

            let close = b"\"}";
            for &b in close { if pos < buf.len() { buf[pos] = b; pos += 1; } }
        }

        let stream_part: &[u8] = if self.stream { b"],\"stream\":true" } else { b"],\"stream\":false" };
        for &b in stream_part { if pos < buf.len() { buf[pos] = b; pos += 1; } }

        let temp_part = b",\"temperature\":";
        for &b in temp_part { if pos < buf.len() { buf[pos] = b; pos += 1; } }

        // Temperature (simplified: 0.7)
        let temp_str = b"0.7";
        for &b in temp_str { if pos < buf.len() { buf[pos] = b; pos += 1; } }

        let max_part = b",\"max_tokens\":";
        for &b in max_part { if pos < buf.len() { buf[pos] = b; pos += 1; } }

        // Max tokens (simplified: 2048)
        let max_str = b"2048";
        for &b in max_str { if pos < buf.len() { buf[pos] = b; pos += 1; } }

        let end = b"}}";
        for &b in end { if pos < buf.len() { buf[pos] = b; pos += 1; } }

        pos
    }
}

// ── LLM Response ─────────────────────────────────────────────

pub struct LlmResponse {
    pub content: [u8; MAX_RESPONSE],
    pub content_len: usize,
    pub finish_reason: [u8; 32],
    pub finish_reason_len: usize,
    pub tokens_used: u32,
    pub success: bool,
    pub error_msg: [u8; 256],
    pub error_len: usize,
}

impl LlmResponse {
    pub fn new() -> Self {
        LlmResponse {
            content: [0u8; MAX_RESPONSE],
            content_len: 0,
            finish_reason: [0u8; 32],
            finish_reason_len: 0,
            tokens_used: 0,
            success: false,
            error_msg: [0u8; 256],
            error_len: 0,
        }
    }

    pub fn content_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.content[..self.content_len]) }
    }

    pub fn error_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.error_msg[..self.error_len]) }
    }
}

// ── LLM Client ───────────────────────────────────────────────

pub struct LlmClient {
    pub config: LlmConfig,
    pub http: HttpClient,
    pub connected: bool,
    pub busy: bool,
}

impl LlmClient {
    pub fn new(provider: LlmProvider) -> Self {
        LlmClient {
            config: LlmConfig::new(provider),
            http: HttpClient::new(),
            connected: false,
            busy: false,
        }
    }

    /// Connect to the LLM server.
    pub fn connect(&mut self) -> bool {
        if self.connected { return true; }

        early_print("[LLM] Connecting to ");
        early_print(self.config.host_str());
        early_print(":");
        let mut port_buf = [0u8; 5];
        let mut v = self.config.port;
        let mut pos = 5;
        while v > 0 { pos -= 1; port_buf[pos] = b'0' + (v % 10) as u8; v /= 10; }
        early_print(unsafe { core::str::from_utf8_unchecked(&port_buf[pos..]) });
        early_print("\n");

        if self.http.connect(self.config.host_str(), self.config.port) {
            self.connected = true;
            early_print("[LLM] Connected\n");
            true
        } else {
            early_print("[LLM] Connection failed\n");
            false
        }
    }

    /// Send a completion request and get the full response.
    pub fn complete(&mut self, request: &LlmRequest) -> LlmResponse {
        let mut response = LlmResponse::new();

        if !self.connected {
            if !self.connect() {
                let err = b"Connection failed";
                response.error_msg[..err.len()].copy_from_slice(err);
                response.error_len = err.len();
                return response;
            }
        }

        self.busy = true;

        // Build request body
        let mut body_buf = [0u8; 8192];
        let body_len = request.to_json(&mut body_buf);

        // Replace MODEL placeholder with actual model name
        let mut final_body = [0u8; 8192];
        let mut fi = 0;
        let mut bi = 0;
        while bi < body_len {
            if fi + 10 < body_len
                && final_body[fi] == b'M'
                && final_body[fi + 1] == b'O'
                && final_body[fi + 2] == b'D'
                && final_body[fi + 3] == b'E'
                && final_body[fi + 4] == b'L'
            {
                // Replace MODEL with actual model name
                let model = self.config.model_str().as_bytes();
                for &b in model {
                    if fi < 8191 { final_body[fi] = b; fi += 1; }
                }
                bi += 5; // skip "MODEL" in source
            } else {
                final_body[fi] = body_buf[bi];
                fi += 1;
                bi += 1;
            }
        }

        let body_str = unsafe { core::str::from_utf8_unchecked(&final_body[..fi]) };

        // Build HTTP request
        let path = match self.config.provider {
            LlmProvider::Ollama => "/api/chat",
            LlmProvider::LlamaCpp => "/v1/chat/completions",
            LlmProvider::Vllm => "/v1/chat/completions",
            LlmProvider::OpenAI => "/v1/chat/completions",
            LlmProvider::Custom => "/v1/chat/completions",
        };

        let mut http_req = HttpRequest::new(HttpMethod::Post, path);
        http_req.add_header("Content-Type", "application/json");
        http_req.add_header("Accept", "application/json");

        if self.config.api_key_len > 0 {
            let key = unsafe { core::str::from_utf8_unchecked(&self.config.api_key[..self.config.api_key_len]) };
            // Build Authorization header: "Bearer <key>"
            let mut auth_buf = [0u8; 192];
            let mut ai = 0;
            let prefix = b"Bearer ";
            for &b in prefix { if ai < 191 { auth_buf[ai] = b; ai += 1; } }
            for &b in key.as_bytes() { if ai < 191 { auth_buf[ai] = b; ai += 1; } }
            let auth_str = unsafe { core::str::from_utf8_unchecked(&auth_buf[..ai]) };
            http_req.add_header("Authorization", auth_str);
        }

        http_req.set_body(body_str);

        // Send request
        early_print("[LLM] Sending completion request (");
        let mut len_buf = [0u8; 8];
        let mut v = fi as u32;
        let mut lpos = 8;
        while v > 0 { lpos -= 1; len_buf[lpos] = b'0' + (v % 10) as u8; v /= 10; }
        early_print(unsafe { core::str::from_utf8_unchecked(&len_buf[lpos..]) });
        early_print(" bytes)\n");

        match self.http.send_request(&http_req) {
            Some(http_resp) => {
                early_print("[LLM] Response: ");
                let mut code_buf = [0u8; 3];
                let code = http_resp.status_code;
                code_buf[0] = b'0' + (code / 100) as u8;
                code_buf[1] = b'0' + ((code / 10) % 10) as u8;
                code_buf[2] = b'0' + (code % 10) as u8;
                early_print(unsafe { core::str::from_utf8_unchecked(&code_buf) });
                early_print("\n");

                if http_resp.status_code == 200 {
                    // Parse response
                    parse_llm_response(&http_resp, &mut response);
                    response.success = true;
                } else {
                    let err = b"HTTP error";
                    response.error_msg[..err.len()].copy_from_slice(err);
                    response.error_len = err.len();
                }
            }
            None => {
                let err = b"Request failed";
                response.error_msg[..err.len()].copy_from_slice(err);
                response.error_len = err.len();
            }
        }

        self.busy = false;
        response
    }

    /// Disconnect from the server.
    pub fn disconnect(&mut self) {
        self.http.disconnect();
        self.connected = false;
    }
}

// ── Response Parsing ─────────────────────────────────────────

/// Parse OpenAI-compatible JSON response.
/// Extracts "content" field from choices[0].message.content
fn parse_llm_response(http_resp: &HttpResponse, llm_resp: &mut LlmResponse) {
    let body = http_resp.body_str();

    // Find "content" field in response
    // Simple parser: look for "content":"..." pattern
    let body_bytes = body.as_bytes();
    let mut i = 0;

    while i + 10 < body_bytes.len() {
        // Look for "content":"
        if body_bytes[i] == b'"'
            && body_bytes[i + 1] == b'c'
            && body_bytes[i + 2] == b'o'
            && body_bytes[i + 3] == b'n'
            && body_bytes[i + 4] == b't'
            && body_bytes[i + 5] == b'e'
            && body_bytes[i + 6] == b'n'
            && body_bytes[i + 7] == b't'
            && body_bytes[i + 8] == b'"'
            && body_bytes[i + 9] == b':'
            && body_bytes[i + 10] == b'"'
        {
            // Found content field, extract value
            i += 11; // skip "content":"
            let mut out_pos = 0;
            while i < body_bytes.len() && out_pos < MAX_RESPONSE - 1 {
                let ch = body_bytes[i];
                if ch == b'\"' {
                    break; // End of string
                } else if ch == b'\\' && i + 1 < body_bytes.len() {
                    // Escape sequence
                    i += 1;
                    match body_bytes[i] {
                        b'n' => { llm_resp.content[out_pos] = b'\n'; out_pos += 1; }
                        b'r' => { llm_resp.content[out_pos] = b'\r'; out_pos += 1; }
                        b't' => { llm_resp.content[out_pos] = b'\t'; out_pos += 1; }
                        b'\\' => { llm_resp.content[out_pos] = b'\\'; out_pos += 1; }
                        b'"' => { llm_resp.content[out_pos] = b'"'; out_pos += 1; }
                        _ => { llm_resp.content[out_pos] = body_bytes[i]; out_pos += 1; }
                    }
                } else {
                    llm_resp.content[out_pos] = ch;
                    out_pos += 1;
                }
                i += 1;
            }
            llm_resp.content_len = out_pos;
            return;
        }
        i += 1;
    }

    // If no "content" field found, copy entire body
    let copy_len = body_bytes.len().min(MAX_RESPONSE);
    llm_resp.content_len = copy_len;
    let mut j = 0;
    while j < copy_len {
        llm_resp.content[j] = body_bytes[j];
        j += 1;
    }
}

// ── Global LLM Client ────────────────────────────────────────

static mut LLM_CLIENT: Option<LlmClient> = None;

/// Initialize the LLM client with default provider.
pub fn init_provider(provider: LlmProvider) {
    unsafe {
        LLM_CLIENT = Some(LlmClient::new(provider));
    }
    early_print("[LLM] Client initialized with provider\n");
}

/// Get a mutable reference to the global LLM client.
pub fn client() -> &'static mut LlmClient {
    unsafe {
        match LLM_CLIENT {
            Some(ref mut c) => c,
            None => {
                // Initialize with Ollama as default
                LLM_CLIENT = Some(LlmClient::new(LlmProvider::Ollama));
                LLM_CLIENT.as_mut().unwrap()
            }
        }
    }
}

/// Send a completion request using the global client.
pub fn complete(request: &LlmRequest) -> LlmResponse {
    client().complete(request)
}

/// Connect the global client.
pub fn connect() -> bool {
    client().connect()
}

/// Disconnect the global client.
pub fn disconnect() {
    client().disconnect();
}

pub fn init() {
    early_print("[LLM] Module initialized\n");
    early_print("[LLM] Supported providers: Ollama, llama.cpp, vLLM\n");
    early_print("[LLM] Default: Ollama at 127.0.0.1:11434\n");
}
