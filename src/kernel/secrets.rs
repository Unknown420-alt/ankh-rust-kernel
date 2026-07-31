//! Secrets Management for ANKH Kernel
//!
//! Secure key-value storage for API keys, tokens, and sensitive data.
//! Uses capability-based access control - each secret has an owner (cap_namespace_id)
//! and can be granted access to other namespaces via delegated capabilities.
//!
//! Interface: Keys and values are null-terminated C strings (like do_open in syscall.rs).
//! The `cap_id` parameter is a capability ID from the kernel capability table (0 = no capability, access denied).

use crate::kernel::capability::{CAP_READ, CAP_WRITE, CAP_DELETE, CAP_CREATE};

// ── Constants ─────────────────────────────────────────────────────────────────

pub const MAX_SECRETS: usize = 64;
pub const MAX_KEY_LEN: usize = 64;
pub const MAX_VALUE_LEN: usize = 512;
pub const MAX_GRANTS: usize = 8;

// ── Return Codes ──────────────────────────────────────────────────────────────

pub const SECRETS_OK: isize = 0;
pub const SECRETS_ERR_NOT_FOUND: isize = -2;    // ENOENT
pub const SECRETS_ERR_PERM: isize = -13;        // EACCES
pub const SECRETS_ERR_EXISTS: isize = -17;      // EEXIST
pub const SECRETS_ERR_NOMEM: isize = -12;       // ENOMEM
pub const SECRETS_ERR_INVAL: isize = -22;       // EINVAL
pub const SECRETS_ERR_NAMETOOLONG: isize = -36;  // ENAMETOOLONG
pub const SECRETS_ERR_FULL: isize = -28;        // ENOSPC

// ── Keyring Error Codes ───────────────────────────────────────────────────────

pub const KEYRING_ERR_FULL: isize = -28;        // ENOSPC
pub const KEYRING_ERR_NOT_FOUND: isize = -2;    // ENOENT
pub const KEYRING_ERR_EXISTS: isize = -17;      // EEXIST
pub const KEYRING_ERR_INVAL: isize = -22;       // EINVAL

// ── Data Structures ───────────────────────────────────────────────────────────

/// A grant entry allowing a specific capability to access a secret
#[derive(Debug, Clone, Copy)]
pub struct SecretGrant {
    pub cap_id: u64,
    pub rights: u8,
}

/// A single secret entry in the store
#[derive(Debug, Clone, Copy)]
pub struct SecretEntry {
    pub key: [u8; MAX_KEY_LEN],
    pub key_len: usize,
    pub value: [u8; MAX_VALUE_LEN],
    pub value_len: usize,
    pub owner_ns_id: u32,
    pub in_use: bool,
    pub grants: [Option<SecretGrant>; MAX_GRANTS],
}

impl SecretEntry {
    pub const fn new() -> Self {
        SecretEntry {
            key: [0u8; MAX_KEY_LEN],
            key_len: 0,
            value: [0u8; MAX_VALUE_LEN],
            value_len: 0,
            owner_ns_id: 0,
            in_use: false,
            grants: [None; MAX_GRANTS],
        }
    }
}

// ── LLM Provider Key Types ────────────────────────────────────────────────────

/// Supported LLM API providers
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LlmProvider {
    OpenAI,
    Anthropic,
    Ollama,
    LlamaCPP,
    Groq,
    OpenRouter,
    Custom,
}

impl LlmProvider {
    /// Convert a string to an LlmProvider
    pub fn from_str(s: &str) -> Option<LlmProvider> {
        match s {
            "openai" => Some(LlmProvider::OpenAI),
            "anthropic" => Some(LlmProvider::Anthropic),
            "ollama" => Some(LlmProvider::Ollama),
            "llamacpp" | "llama.cpp" => Some(LlmProvider::LlamaCPP),
            "groq" => Some(LlmProvider::Groq),
            "openrouter" => Some(LlmProvider::OpenRouter),
            "custom" => Some(LlmProvider::Custom),
            _ => None,
        }
    }

    /// Return the string representation
    pub fn as_str(&self) -> &'static str {
        match self {
            LlmProvider::OpenAI => "openai",
            LlmProvider::Anthropic => "anthropic",
            LlmProvider::Ollama => "ollama",
            LlmProvider::LlamaCPP => "llamacpp",
            LlmProvider::Groq => "groq",
            LlmProvider::OpenRouter => "openrouter",
            LlmProvider::Custom => "custom",
        }
    }
}

/// API key entry for a single LLM provider
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct ApiKeyEntry {
    pub provider: LlmProvider,
    pub api_key: [u8; 256],
    pub endpoint: [u8; 256],
    pub model: [u8; 64],
    pub is_active: bool,
    pub last_used: u64,
    pub use_count: u32,
}

impl ApiKeyEntry {
    pub const fn new() -> Self {
        ApiKeyEntry {
            provider: LlmProvider::OpenAI,
            api_key: [0u8; 256],
            endpoint: [0u8; 256],
            model: [0u8; 64],
            is_active: false,
            last_used: 0,
            use_count: 0,
        }
    }
}

/// Errors for keyring operations
#[derive(Debug, Clone, Copy)]
pub enum KeyringError {
    Full,
    NotFound,
    ProviderExists,
    InvalidInput,
}

/// Manages API key entries for LLM providers
pub struct ApiKeyStoreManager {
    pub entries: [Option<ApiKeyEntry>; 8],
    pub active_provider: LlmProvider,
    pub count: u8,
}

impl ApiKeyStoreManager {
    pub const fn new() -> Self {
        ApiKeyStoreManager {
            entries: [None; 8],
            active_provider: LlmProvider::OpenAI,
            count: 0,
        }
    }
}

// ── Global Secrets Store ──────────────────────────────────────────────────────

/// Global secrets storage array (fixed capacity, like OPEN_FILES pattern)
pub static mut SECRETS: [Option<SecretEntry>; MAX_SECRETS] = [None; MAX_SECRETS];

/// Global API key store for LLM provider credentials (up to 8 providers)
pub static mut API_KEY_STORE: ApiKeyStoreManager = ApiKeyStoreManager::new();

// ── Internal Helpers ──────────────────────────────────────────────────────────

/// Helper to copy a null-terminated string from user space. Returns the string bytes.
/// Max length is `max_len` (capped to buffer size). Returns None if string is too long or null pointer.
fn copy_cstring_from_user(ptr: *const u8, max_len: usize) -> Option<([u8; MAX_KEY_LEN], usize)> {
    if ptr.is_null() {
        return None;
    }
    let mut buf = [0u8; MAX_KEY_LEN];
    let limit = max_len.min(MAX_KEY_LEN - 1); // Leave room for safety
    unsafe {
        let mut len = 0usize;
        while len < limit {
            let byte = core::ptr::read_volatile(ptr.add(len));
            if byte == 0 {
                break;
            }
            buf[len] = byte;
            len += 1;
        }
        if len >= limit {
            return None; // No null terminator found within limit
        }
        Some((buf, len))
    }
}

/// Find a secret by key string (exact match)
fn find_secret(key: &[u8]) -> Option<usize> {
    unsafe {
        for i in 0..MAX_SECRETS {
            if let Some(ref entry) = SECRETS[i] {
                if entry.in_use && entry.key_len == key.len() {
                    let k = &entry.key[..entry.key_len];
                    if k == key {
                        return Some(i);
                    }
                }
            }
        }
    }
    None
}

/// Allocate a free slot for a new secret
fn alloc_secret() -> Option<usize> {
    unsafe {
        for i in 0..MAX_SECRETS {
            if SECRETS[i].is_none() || !SECRETS[i].unwrap().in_use {
                return Some(i);
            }
        }
    }
    None
}

/// Check if a capability (by id) has the required rights on a secret slot.
/// Owner namespace always has full access.
fn check_access(slot: usize, cap_id: u64, required_rights: u8) -> bool {
    unsafe {
        let entry = match SECRETS[slot] {
            Some(ref e) => e,
            None => return false,
        };

        // cap_id == 0 means no capability - deny access
        if cap_id == 0 {
            return false;
        }

        // Try to look up the capability in the kernel cap table
        let cap = crate::kernel::capability::KERNEL_CAP_TABLE.lookup(cap_id);
        if let Some(c) = cap {
            // Owner namespace check - owner has full access
            if c.namespace == entry.owner_ns_id {
                return c.has_right(required_rights);
            }

            // Check grants
            for i in 0..MAX_GRANTS {
                if let Some(ref grant) = entry.grants[i] {
                    if grant.cap_id == cap_id && (grant.rights & required_rights) == required_rights {
                        // Verify the capability hasn't been revoked
                        let grant_cap = crate::kernel::capability::KERNEL_CAP_TABLE.lookup(cap_id);
                        if grant_cap.is_some() {
                            return true;
                        }
                    }
                }
            }
        }

        false
    }
}

/// Add a grant entry to a secret's grant list
fn add_grant(slot: usize, grant: SecretGrant) -> bool {
    unsafe {
        let entry = match SECRETS[slot] {
            Some(ref mut e) => e,
            None => return false,
        };

        for i in 0..MAX_GRANTS {
            if entry.grants[i].is_none() {
                entry.grants[i] = Some(grant);
                return true;
            }
        }
    }
    false
}

/// Remove a grant entry from a secret's grant list
fn remove_grant(slot: usize, cap_id: u64) -> bool {
    unsafe {
        let entry = match SECRETS[slot] {
            Some(ref mut e) => e,
            None => return false,
        };

        for i in 0..MAX_GRANTS {
            if let Some(ref grant) = entry.grants[i] {
                if grant.cap_id == cap_id {
                    entry.grants[i] = None;
                    return true;
                }
            }
        }
    }
    false
}

/// Convert usize to string for printing (local helper)
fn usize_to_str(val: usize) -> &'static str {
    static mut BUF: [u8; 24] = [0u8; 24];
    unsafe {
        if val == 0 {
            return "0";
        }
        let mut len = 0;
        let mut v = val;
        while v > 0 {
            BUF[len] = b'0' + (v % 10) as u8;
            len += 1;
            v /= 10;
        }
        for i in 0..len / 2 {
            let tmp = BUF[i];
            BUF[i] = BUF[len - 1 - i];
            BUF[len - 1 - i] = tmp;
        }
        BUF[len] = 0;
        core::str::from_utf8_unchecked(&BUF[..len])
    }
}

/// Print the number of initialized secrets and basic stats
fn print_stats() {
    unsafe {
        let mut count = 0usize;
        for i in 0..MAX_SECRETS {
            if let Some(ref entry) = SECRETS[i] {
                if entry.in_use {
                    count += 1;
                }
            }
        }
        crate::kernel::io::early_print("[SECRETS] ");
        crate::kernel::io::early_print(usize_to_str(count));
        crate::kernel::io::early_print("/");
        crate::kernel::io::early_print(usize_to_str(MAX_SECRETS));
        crate::kernel::io::early_print(" slots used\n");
    }
}

// ── Public API (Syscall Interface) ────────────────────────────────────────────

/// Initialize the secrets manager
pub fn init() {
    unsafe {
        for i in 0..MAX_SECRETS {
            SECRETS[i] = None;
        }
    }
    print_stats();
}

/// Set a secret value (create or update).
///
/// Syscall convention: `sys_secrets_set(cap_id, key_ptr, value_ptr)`
/// - `cap_id`: capability ID for authorization (0 = kernel access)
/// - `key_ptr`: pointer to null-terminated key string (C string)
/// - `value_ptr`: pointer to null-terminated value string (C string)
///
/// Returns: `SECRETS_OK` or negative error code
pub fn do_secrets_set(
    cap_id: u64,
    key_ptr: *const u8,
    value_ptr: *const u8,
) -> isize {
    // Read null-terminated key from user space
    let (key_buf, key_len) = match copy_cstring_from_user(key_ptr, MAX_KEY_LEN) {
        Some(pair) => pair,
        None => return SECRETS_ERR_INVAL,
    };

    if key_len == 0 {
        return SECRETS_ERR_INVAL;
    }

    // Read null-terminated value from user space
    let (value_buf, value_len) = match copy_cstring_from_user(value_ptr, MAX_VALUE_LEN) {
        Some(pair) => pair,
        None => return SECRETS_ERR_NAMETOOLONG,
    };

    // Check if secret already exists
    if let Some(slot) = find_secret(&key_buf[..key_len]) {
        // Existing secret - need write permission
        if !check_access(slot, cap_id, CAP_WRITE) {
            return SECRETS_ERR_PERM;
        }

        // Update value in place
        unsafe {
            let entry = SECRETS[slot].as_mut().unwrap();
            entry.value_len = value_len;
            if value_len > 0 {
                core::ptr::copy_nonoverlapping(value_buf.as_ptr(), entry.value.as_mut_ptr(), value_len);
            }
        }
        SECRETS_OK
    } else {
        // New secret - allocate new slot
        let slot = match alloc_secret() {
            Some(s) => s,
            None => return SECRETS_ERR_FULL,
        };

        unsafe {
            let mut entry = SecretEntry::new();
            // Copy key
            entry.key[..key_len].copy_from_slice(&key_buf[..key_len]);
            entry.key_len = key_len;
            // Copy value
            entry.value_len = value_len;
            if value_len > 0 {
                core::ptr::copy_nonoverlapping(value_buf.as_ptr(), entry.value.as_mut_ptr(), value_len);
            }
            // Set owner namespace: if cap_id is valid, use its namespace; else use 1 (kernel)
            entry.owner_ns_id = {
                let cap = crate::kernel::capability::KERNEL_CAP_TABLE.lookup(cap_id);
                cap.map_or(1, |c| c.namespace)
            };
            entry.in_use = true;
            SECRETS[slot] = Some(entry);
        }
        SECRETS_OK
    }
}

/// Get a secret value.
///
/// Syscall convention: `sys_secrets_get(cap_id, key_ptr, buf_ptr, buf_size)`
/// - `cap_id`: capability ID for authorization
/// - `key_ptr`: pointer to null-terminated key string
/// - `buf_ptr`: pointer to output buffer for null-terminated value string
/// - `buf_size`: size of the output buffer in bytes
///
/// Returns: number of bytes written (including null terminator), or negative error
pub fn do_secrets_get(
    cap_id: u64,
    key_ptr: *const u8,
    buf_ptr: *mut u8,
    buf_size: usize,
) -> isize {
    // Validate parameters
    if buf_ptr.is_null() {
        return SECRETS_ERR_INVAL;
    }

    // Read null-terminated key
    let (key_buf, key_len) = match copy_cstring_from_user(key_ptr, MAX_KEY_LEN) {
        Some(pair) => pair,
        None => return SECRETS_ERR_INVAL,
    };

    if key_len == 0 {
        return SECRETS_ERR_INVAL;
    }

    // Find the secret
    let slot = match find_secret(&key_buf[..key_len]) {
        Some(s) => s,
        None => return SECRETS_ERR_NOT_FOUND,
    };

    // Check access
    if !check_access(slot, cap_id, CAP_READ) {
        return SECRETS_ERR_PERM;
    }

    // Write value as null-terminated string to output buffer
    unsafe {
        let entry = SECRETS[slot].as_ref().unwrap();
        // Validate buffer has enough space for value + null terminator
        if buf_size < entry.value_len + 1 {
            return SECRETS_ERR_INVAL;
        }
        // Write value bytes (without null in the value buffer) followed by null terminator
        core::ptr::copy_nonoverlapping(entry.value.as_ptr(), buf_ptr, entry.value_len);
        // Add null terminator
        core::ptr::write(buf_ptr.add(entry.value_len), 0u8);
        (entry.value_len + 1) as isize
    }
}

/// Delete a secret.
///
/// Syscall convention: `sys_secrets_delete(cap_id, key_ptr, _unused)`
/// - `cap_id`: capability ID for authorization
/// - `key_ptr`: pointer to null-terminated key string
///
/// Returns: `SECRETS_OK` or negative error code
pub fn do_secrets_delete(
    cap_id: u64,
    key_ptr: *const u8,
    _unused: usize,
) -> isize {
    // Read null-terminated key
    let (key_buf, key_len) = match copy_cstring_from_user(key_ptr, MAX_KEY_LEN) {
        Some(pair) => pair,
        None => return SECRETS_ERR_INVAL,
    };

    if key_len == 0 {
        return SECRETS_ERR_INVAL;
    }

    // Find the secret
    let slot = match find_secret(&key_buf[..key_len]) {
        Some(s) => s,
        None => return SECRETS_ERR_NOT_FOUND,
    };

    // Check access (need CAP_DELETE)
    if !check_access(slot, cap_id, CAP_DELETE) {
        return SECRETS_ERR_PERM;
    }

    // Delete the secret
    unsafe {
        SECRETS[slot] = None;
    }
    SECRETS_OK
}

/// List all secret keys that the caller can access.
///
/// Syscall convention: `sys_secrets_list(cap_id, buf_ptr, buf_len)`
/// - `cap_id`: capability ID for authorization
/// - `buf_ptr`: pointer to output buffer
/// - `buf_len`: length of output buffer
///
/// Returns: number of bytes written (newline-separated keys, null-terminated), or negative error
pub fn do_secrets_list(
    cap_id: u64,
    buf_ptr: *mut u8,
    buf_len: usize,
) -> isize {
    if buf_ptr.is_null() || buf_len == 0 {
        return SECRETS_ERR_INVAL;
    }

    let mut written = 0usize;

    unsafe {
        for i in 0..MAX_SECRETS {
            if let Some(ref entry) = SECRETS[i] {
                if !entry.in_use {
                    continue;
                }

                // Check read access
                if !check_access(i, cap_id, CAP_READ) {
                    continue;
                }

                // Need at least key_len + 1 (newline) bytes remaining
                let needed = entry.key_len + 1;
                if written + needed > buf_len {
                    break;
                }

                core::ptr::copy_nonoverlapping(
                    entry.key.as_ptr(),
                    buf_ptr.add(written),
                    entry.key_len,
                );
                written += entry.key_len;

                // Append newline separator
                core::ptr::write(buf_ptr.add(written), b'\n');
                written += 1;
            }
        }
    }

    written as isize
}

/// Grant access to a secret for a specific capability.
///
/// Args:
/// - `owner_cap_id`: capability ID of the owner
/// - `key_ptr`: pointer to null-terminated key string
/// - `grant_cap_id`: capability ID to grant access to
/// - `rights`: rights to grant (bitmask of CAP_READ, CAP_WRITE, CAP_DELETE)
///
/// Returns: `SECRETS_OK` or negative error code
pub fn do_secrets_grant(
    owner_cap_id: u64,
    key_ptr: *const u8,
    grant_cap_id: u64,
    rights: u8,
) -> isize {
    // Read null-terminated key
    let (key_buf, key_len) = match copy_cstring_from_user(key_ptr, MAX_KEY_LEN) {
        Some(pair) => pair,
        None => return SECRETS_ERR_INVAL,
    };

    if key_len == 0 || rights == 0 {
        return SECRETS_ERR_INVAL;
    }

    // Find the secret
    let slot = match find_secret(&key_buf[..key_len]) {
        Some(s) => s,
        None => return SECRETS_ERR_NOT_FOUND,
    };

    // Only owner can grant access (need CAP_CREATE to delegate)
    if !check_access(slot, owner_cap_id, CAP_CREATE) {
        return SECRETS_ERR_PERM;
    }

    // Add the grant
    let grant = SecretGrant {
        cap_id: grant_cap_id,
        rights,
    };

    if add_grant(slot, grant) {
        SECRETS_OK
    } else {
        SECRETS_ERR_FULL
    }
}

/// Revoke a grant from a secret.
///
/// Args:
/// - `owner_cap_id`: capability ID of the owner
/// - `key_ptr`: pointer to null-terminated key string
/// - `grant_cap_id`: capability ID to revoke
///
/// Returns: `SECRETS_OK` or negative error code
pub fn do_secrets_revoke(
    owner_cap_id: u64,
    key_ptr: *const u8,
    grant_cap_id: u64,
) -> isize {
    // Read null-terminated key
    let (key_buf, key_len) = match copy_cstring_from_user(key_ptr, MAX_KEY_LEN) {
        Some(pair) => pair,
        None => return SECRETS_ERR_INVAL,
    };

    if key_len == 0 {
        return SECRETS_ERR_INVAL;
    }

    // Find the secret
    let slot = match find_secret(&key_buf[..key_len]) {
        Some(s) => s,
        None => return SECRETS_ERR_NOT_FOUND,
    };

    // Only owner can revoke access
    if !check_access(slot, owner_cap_id, CAP_CREATE) {
        return SECRETS_ERR_PERM;
    }

    if remove_grant(slot, grant_cap_id) {
        SECRETS_OK
    } else {
        SECRETS_ERR_NOT_FOUND
    }
}

// ── Keyring API (Provider API Key Store) ─────────────────────────────────────
//
// Extends the secrets system with provider-aware API key storage.
// Max 8 provider configurations. Keys stored as-is (no encryption).
// Based on the terax keyring pattern.

/// Internal: copy a &str into a fixed-size array with null termination.
/// Returns false if the string (plus null) doesn't fit.
fn str_into_fixed(src: &str, dst: &mut [u8]) -> bool {
    let bytes = src.as_bytes();
    if bytes.len() >= dst.len() {
        return false;
    }
    dst[..bytes.len()].copy_from_slice(bytes);
    dst[bytes.len()] = 0;
    true
}

/// Internal: read a null-terminated string from a fixed-size array.
fn fixed_to_str(buf: &[u8]) -> Option<&str> {
    let len = buf.iter().position(|&b| b == 0)?;
    if len == 0 {
        return None;
    }
    core::str::from_utf8(&buf[..len]).ok()
}

/// Internal: find a provider entry by LlmProvider value.
fn find_provider(provider: LlmProvider) -> Option<u8> {
    unsafe {
        for i in 0..8 {
            if let Some(ref entry) = API_KEY_STORE.entries[i as usize] {
                if entry.provider == provider && entry.api_key[0] != 0 {
                    return Some(i);
                }
            }
        }
    }
    None
}

/// Internal: find a free slot.
fn alloc_keyring_slot() -> Option<u8> {
    unsafe {
        for i in 0..8 {
            if API_KEY_STORE.entries[i as usize].is_none() {
                return Some(i as u8);
            }
            if let Some(ref entry) = API_KEY_STORE.entries[i as usize] {
                if entry.api_key[0] == 0 {
                    return Some(i as u8);
                }
            }
        }
    }
    None
}

/// Store an API key for a provider.
///
/// # Errors
/// - `KeyringError::InvalidInput` if api_key is empty
/// - `KeyringError::Full` if all 8 slots are used
/// - `KeyringError::ProviderExists` if provider already configured (must delete first)
#[no_mangle]
pub fn keyring_set_provider_key(
    provider: LlmProvider,
    api_key: &str,
    endpoint: &str,
    model: &str,
) -> Result<(), KeyringError> {
    if api_key.is_empty() {
        return Err(KeyringError::InvalidInput);
    }

    // Check if provider already configured
    if find_provider(provider).is_some() {
        return Err(KeyringError::ProviderExists);
    }

    // Allocate slot
    let slot = alloc_keyring_slot().ok_or(KeyringError::Full)?;

    unsafe {
        let mut entry = ApiKeyEntry::new();
        entry.provider = provider;

        if !str_into_fixed(api_key, &mut entry.api_key) {
            return Err(KeyringError::InvalidInput);
        }
        if !str_into_fixed(endpoint, &mut entry.endpoint) {
            return Err(KeyringError::InvalidInput);
        }
        if !str_into_fixed(model, &mut entry.model) {
            return Err(KeyringError::InvalidInput);
        }

        entry.is_active = false;
        API_KEY_STORE.entries[slot as usize] = Some(entry);
        API_KEY_STORE.count += 1;
    }

    Ok(())
}

/// Get the active provider's API key configuration.
#[no_mangle]
pub fn keyring_get_active() -> Option<&'static ApiKeyEntry> {
    unsafe {
        let active = API_KEY_STORE.active_provider;
        let idx = find_provider(active)?;
        API_KEY_STORE.entries[idx as usize].as_ref()
    }
}

/// Get API key configuration for a specific provider.
#[no_mangle]
pub fn keyring_get_provider(provider: LlmProvider) -> Option<&'static ApiKeyEntry> {
    unsafe {
        let idx = find_provider(provider)?;
        API_KEY_STORE.entries[idx as usize].as_ref()
    }
}

/// Set the active provider.
#[no_mangle]
pub fn keyring_set_active(provider: LlmProvider) -> bool {
    unsafe {
        if find_provider(provider).is_some() {
            API_KEY_STORE.active_provider = provider;
            true
        } else {
            false
        }
    }
}

/// Delete a provider's configuration.
#[no_mangle]
pub fn keyring_delete_provider(provider: LlmProvider) -> bool {
    unsafe {
        if let Some(idx) = find_provider(provider) {
            API_KEY_STORE.entries[idx as usize] = None;
            API_KEY_STORE.count = API_KEY_STORE.count.saturating_sub(1);
            true
        } else {
            false
        }
    }
}

/// List all configured providers.
/// Writes provider values to `dest`, returns the count of providers written.
#[no_mangle]
pub fn keyring_list_providers(dest: &mut [LlmProvider; 8]) -> u8 {
    let mut count = 0u8;
    unsafe {
        for i in 0..8usize {
            if let Some(ref entry) = API_KEY_STORE.entries[i] {
                if entry.api_key[0] != 0 {
                    dest[count as usize] = entry.provider;
                    count += 1;
                }
            }
        }
    }
    count
}

/// Check if a provider is configured.
#[no_mangle]
pub fn keyring_has_provider(provider: LlmProvider) -> bool {
    find_provider(provider).is_some()
}

/// Get the model name configured for a provider.
#[no_mangle]
pub fn keyring_get_model(provider: LlmProvider) -> Option<&'static str> {
    unsafe {
        let idx = find_provider(provider)?;
        let entry = API_KEY_STORE.entries[idx as usize].as_ref()?;
        fixed_to_str(&entry.model)
    }
}

/// Get the endpoint URL configured for a provider.
#[no_mangle]
pub fn keyring_get_endpoint(provider: LlmProvider) -> Option<&'static str> {
    unsafe {
        let idx = find_provider(provider)?;
        let entry = API_KEY_STORE.entries[idx as usize].as_ref()?;
        fixed_to_str(&entry.endpoint)
    }
}
