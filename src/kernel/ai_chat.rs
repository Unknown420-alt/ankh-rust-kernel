//! AI Chat Session Management
//!
//! Inspired by TERAX's chat sessions with message history.

use crate::kernel::io::early_print;

pub const MAX_SESSIONS: usize = 16;
pub const MAX_MESSAGES: usize = 128;
pub const MAX_MESSAGE_LEN: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageRole {
    System,
    User,
    Assistant,
    Tool,
}

impl MessageRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            MessageRole::System => "system",
            MessageRole::User => "user",
            MessageRole::Assistant => "assistant",
            MessageRole::Tool => "tool",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: MessageRole,
    pub content: [u8; MAX_MESSAGE_LEN],
    pub content_len: usize,
    pub timestamp: u64,
}

impl ChatMessage {
    pub fn new(role: MessageRole, content: &str, timestamp: u64) -> Self {
        let mut buf = [0u8; MAX_MESSAGE_LEN];
        let len = content.len().min(MAX_MESSAGE_LEN - 1);
        buf[..len].copy_from_slice(content.as_bytes());

        ChatMessage {
            role,
            content: buf,
            content_len: len,
            timestamp,
        }
    }

    pub fn content_str(&self) -> &str {
        core::str::from_utf8(&self.content[..self.content_len]).unwrap_or("")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Idle,
    Active,
    WaitingApproval,
    Error,
}

pub struct ChatSession {
    pub id: u64,
    pub title: [u8; 64],
    pub title_len: usize,
    pub state: SessionState,
    pub messages: [Option<ChatMessage>; MAX_MESSAGES],
    pub message_count: usize,
    pub created_at: u64,
    pub last_active: u64,
}

impl ChatSession {
    pub fn new(id: u64, timestamp: u64) -> Self {
        ChatSession {
            id,
            title: [0u8; 64],
            title_len: 0,
            state: SessionState::Idle,
            messages: [const { None }; MAX_MESSAGES],
            message_count: 0,
            created_at: timestamp,
            last_active: timestamp,
        }
    }

    pub fn set_title(&mut self, title: &str) {
        let len = title.len().min(63);
        self.title[..len].copy_from_slice(title.as_bytes());
        self.title_len = len;
        self.title[len] = 0;
    }

    pub fn add_message(&mut self, msg: ChatMessage) -> bool {
        if self.message_count >= MAX_MESSAGES {
            return false;
        }

        for i in 0..MAX_MESSAGES {
            if self.messages[i].is_none() {
                self.messages[i] = Some(msg);
                self.message_count += 1;
                return true;
            }
        }
        false
    }

    pub fn title_str(&self) -> &str {
        core::str::from_utf8(&self.title[..self.title_len]).unwrap_or("")
    }
}

pub struct ChatManager {
    sessions: [Option<ChatSession>; MAX_SESSIONS],
    active_session_id: Option<u64>,
    next_session_id: u64,
}

impl ChatManager {
    pub const fn new() -> Self {
        ChatManager {
            sessions: [const { None }; MAX_SESSIONS],
            active_session_id: None,
            next_session_id: 1,
        }
    }

    pub fn create_session(&mut self, timestamp: u64) -> Option<u64> {
        for i in 0..MAX_SESSIONS {
            if self.sessions[i].is_none() {
                let id = self.next_session_id;
                self.next_session_id += 1;
                self.sessions[i] = Some(ChatSession::new(id, timestamp));
                return Some(id);
            }
        }
        None
    }

    pub fn delete_session(&mut self, id: u64) -> bool {
        for i in 0..MAX_SESSIONS {
            if let Some(ref session) = self.sessions[i] {
                if session.id == id {
                    self.sessions[i] = None;
                    if self.active_session_id == Some(id) {
                        self.active_session_id = None;
                    }
                    return true;
                }
            }
        }
        false
    }

    pub fn get_session(&self, id: u64) -> Option<usize> {
        for i in 0..MAX_SESSIONS {
            if let Some(ref session) = self.sessions[i] {
                if session.id == id {
                    return Some(i);
                }
            }
        }
        None
    }

    pub fn set_active(&mut self, id: Option<u64>) {
        self.active_session_id = id;
    }

    pub fn active_session(&self) -> Option<u64> {
        self.active_session_id
    }

    pub fn session_count(&self) -> usize {
        let mut count = 0;
        for i in 0..MAX_SESSIONS {
            if self.sessions[i].is_some() {
                count += 1;
            }
        }
        count
    }

    pub fn list_sessions(&self) -> [(u64, u64); MAX_SESSIONS] {
        let mut result = [(0u64, 0u64); MAX_SESSIONS];
        let mut idx = 0;

        for i in 0..MAX_SESSIONS {
            if let Some(ref session) = self.sessions[i] {
                result[idx] = (session.id, session.created_at);
                idx += 1;
            }
        }

        result
    }
}

pub static mut CHAT_MANAGER: ChatManager = ChatManager::new();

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

pub fn init() {
    early_print("[AI_CHAT] Session manager initialized (max ");
    print_usize(MAX_SESSIONS);
    early_print(" sessions, ");
    print_usize(MAX_MESSAGES);
    early_print(" messages per session)\n");
}

pub fn create_session() -> Option<u64> {
    unsafe {
        let tick = crate::kernel::time::get_ticks();
        CHAT_MANAGER.create_session(tick)
    }
}

pub fn delete_session(id: u64) -> bool {
    unsafe { CHAT_MANAGER.delete_session(id) }
}

pub fn add_message(session_id: u64, role: MessageRole, content: &str) -> bool {
    unsafe {
        if let Some(idx) = CHAT_MANAGER.get_session(session_id) {
            let tick = crate::kernel::time::get_ticks();
            if let Some(ref mut session) = CHAT_MANAGER.sessions[idx] {
                let msg = ChatMessage::new(role, content, tick);
                session.last_active = tick;
                return session.add_message(msg);
            }
        }
        false
    }
}

pub fn get_messages(session_id: u64) -> Option<&'static [Option<ChatMessage>; MAX_MESSAGES]> {
    unsafe {
        if let Some(idx) = CHAT_MANAGER.get_session(session_id) {
            if let Some(ref session) = CHAT_MANAGER.sessions[idx] {
                return Some(&session.messages);
            }
        }
        None
    }
}

pub fn set_active_session(id: Option<u64>) {
    unsafe { CHAT_MANAGER.set_active(id) }
}

pub fn active_session() -> Option<u64> {
    unsafe { CHAT_MANAGER.active_session() }
}

pub fn list_all_sessions() -> [(u64, u64); MAX_SESSIONS] {
    unsafe { CHAT_MANAGER.list_sessions() }
}

pub fn session_count() -> usize {
    unsafe { CHAT_MANAGER.session_count() }
}

pub fn derive_title(session_id: u64, first_user_message: &str) -> bool {
    let title = if first_user_message.len() > 40 {
        &first_user_message[..40]
    } else {
        first_user_message
    };

    unsafe {
        if let Some(idx) = CHAT_MANAGER.get_session(session_id) {
            if let Some(ref mut session) = CHAT_MANAGER.sessions[idx] {
                session.set_title(title);
                return true;
            }
        }
        false
    }
}

// ---------------------------------------------------------------------------
// Session Export / Import
// ---------------------------------------------------------------------------

/// Error type for session export/import operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatError {
    /// Byte slice is too small for a valid SessionExport.
    InvalidData,
    /// Session data is structurally invalid.
    InvalidSession,
    /// A message in the export data is invalid.
    InvalidMessage,
    /// Buffer too small for the operation.
    BufferTooSmall,
    /// Session has more than 32 messages (export limit).
    ExportFull,
}

/// Maximum messages in a single export.
pub const EXPORT_MAX_MESSAGES: usize = 32;

/// Maximum title length in export (bytes).
pub const EXPORT_TITLE_LEN: usize = 128;

/// Maximum content buffer in export (bytes).
pub const EXPORT_CONTENT_LEN: usize = 512;

/// Maximum content characters actually written to export.
pub const EXPORT_CONTENT_MAX_CHARS: usize = 500;

/// Binary-exportable message (repr(C) for portable byte-level serialization).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct MessageExport {
    /// Message role: 0=user, 1=assistant, 2=system, 3=tool.
    pub role: u8,
    /// Padding to align `timestamp` to 8 bytes.
    _pad0: [u8; 7],
    /// Message timestamp (ticks).
    pub timestamp: u64,
    /// Length of message content in bytes (<= EXPORT_CONTENT_MAX_CHARS).
    pub content_len: u32,
    /// Message content bytes (null-termination not required).
    pub content: [u8; EXPORT_CONTENT_LEN],
}

/// Binary-exportable session (repr(C) — no serde, no JSON, no allocation).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct SessionExport {
    /// Session unique identifier.
    pub session_id: u64,
    /// Null-terminated title string (UTF-8, up to 127 chars + NUL).
    pub title: [u8; EXPORT_TITLE_LEN],
    /// Session creation timestamp.
    pub created_at: u64,
    /// Model identifier (0 = unknown / not tracked).
    pub model_id: u64,
    /// Number of messages in this export (max EXPORT_MAX_MESSAGES).
    pub message_count: u32,
    /// Padding to align `messages` to 8 bytes.
    _pad1: [u8; 4],
    /// Exported messages.
    pub messages: [MessageExport; EXPORT_MAX_MESSAGES],
}

/// Serialize a `ChatSession` into the portable binary `SessionExport` struct.
///
/// Messages beyond [`EXPORT_MAX_MESSAGES`] (32) are silently dropped.
/// Titles are truncated to [`EXPORT_TITLE_LEN`] - 1 chars + NUL terminator.
/// Message content is truncated to [`EXPORT_CONTENT_MAX_CHARS`] (500) bytes.
pub fn export_session(session: &ChatSession) -> SessionExport {
    let count = session.message_count.min(EXPORT_MAX_MESSAGES);

    let mut export = SessionExport {
        session_id: session.id,
        title: [0u8; EXPORT_TITLE_LEN],
        created_at: session.created_at,
        model_id: 0,
        message_count: count as u32,
        _pad1: [0u8; 4],
        messages: [MessageExport {
            role: 0,
            _pad0: [0u8; 7],
            timestamp: 0,
            content_len: 0,
            content: [0u8; EXPORT_CONTENT_LEN],
        }; EXPORT_MAX_MESSAGES],
    };

    // --- copy title (null-terminated) ---
    let src_len = session.title_len.min(EXPORT_TITLE_LEN - 1);
    export.title[..src_len].copy_from_slice(&session.title[..src_len]);
    export.title[src_len] = 0;

    // --- copy messages ---
    for i in 0..count {
        if let Some(ref msg) = session.messages[i] {
            let role_byte = match msg.role {
                MessageRole::User => 0u8,
                MessageRole::Assistant => 1u8,
                MessageRole::System => 2u8,
                MessageRole::Tool => 3u8,
            };

            let clen = msg.content_len.min(EXPORT_CONTENT_MAX_CHARS);
            let mut buf = [0u8; EXPORT_CONTENT_LEN];
            buf[..clen].copy_from_slice(&msg.content[..clen]);

            export.messages[i] = MessageExport {
                role: role_byte,
                _pad0: [0u8; 7],
                timestamp: msg.timestamp,
                content_len: clen as u32,
                content: buf,
            };
        }
    }

    export
}

/// Deserialize a `ChatSession` from raw binary bytes.
///
/// Expects `data` to be at least [`core::mem::size_of::<SessionExport>()`] bytes
/// long.  Reconstructs the session history via the existing `add_message()` path
/// so that all internal book-keeping is consistent.
///
/// # Errors
///
/// Returns [`ChatError::InvalidData`] if `data` is too small,
/// [`ChatError::InvalidSession`] if the count is out of range,
/// [`ChatError::InvalidMessage`] if a message role byte or content is invalid,
/// or [`ChatError::ExportFull`] if the session cannot accept all messages.
pub fn import_session(data: &[u8]) -> Result<ChatSession, ChatError> {
    if data.len() < core::mem::size_of::<SessionExport>() {
        return Err(ChatError::InvalidData);
    }

    // SAFETY: The pointer is derived from a valid byte slice whose length we
    // have verified.  repr(C) guarantees the struct layout is the same as
    // the in-memory byte representation.
    let export: &SessionExport = unsafe { &*(data.as_ptr() as *const SessionExport) };

    let count = export.message_count as usize;
    if count > EXPORT_MAX_MESSAGES {
        return Err(ChatError::InvalidSession);
    }

    let now = crate::kernel::time::get_ticks();
    let mut session = ChatSession::new(export.session_id, now);

    // --- restore title ---
    let title_end = export
        .title
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(EXPORT_TITLE_LEN);
    if title_end > 0 {
        if let Ok(s) = core::str::from_utf8(&export.title[..title_end]) {
            session.set_title(s);
        }
    }

    // --- restore messages ---
    for i in 0..count {
        let mex = &export.messages[i];
        let role = match mex.role {
            0 => MessageRole::User,
            1 => MessageRole::Assistant,
            2 => MessageRole::System,
            3 => MessageRole::Tool,
            _ => return Err(ChatError::InvalidMessage),
        };

        let clen = mex.content_len as usize;
        if clen > EXPORT_CONTENT_LEN {
            return Err(ChatError::InvalidMessage);
        }

        let text = core::str::from_utf8(&mex.content[..clen])
            .map_err(|_| ChatError::InvalidMessage)?;

        let mut msg = ChatMessage::new(role, text, mex.timestamp);
        // Preserve the original timestamp (ChatMessage::new overwrites it)
        msg.timestamp = mex.timestamp;

        if !session.add_message(msg) {
            return Err(ChatError::ExportFull);
        }
    }

    Ok(session)
}

/// Derive a session title from the first user (or system) message in a session.
///
/// Returns a null-terminated `[u8; 128]` with content truncated to 120 chars.
/// Returns an all-zero array when the session has no user or system messages.
pub fn derive_session_title(session: &ChatSession) -> [u8; 128] {
    let mut title = [0u8; EXPORT_TITLE_LEN];

    for i in 0..session.message_count {
        if let Some(ref msg) = session.messages[i] {
            if msg.role == MessageRole::User || msg.role == MessageRole::System {
                let len = msg.content_len.min(EXPORT_TITLE_LEN - 8); // 120
                title[..len].copy_from_slice(&msg.content[..len]);
                title[len] = 0; // null-terminate
                break;
            }
        }
    }

    title
}

/// Return the byte size of a fully serialized [`SessionExport`].
///
/// Useful for pre-allocating a userspace buffer before calling the export
/// syscall so the caller knows exactly how many bytes to expect.
pub const fn session_size_estimate() -> usize {
    core::mem::size_of::<SessionExport>()
}