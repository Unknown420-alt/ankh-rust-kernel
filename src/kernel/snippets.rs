//! Snippets Library for ANKH Kernel
//!
//! Reusable code/text templates stored for quick insertion.
//! All storage is static — no heap allocation, no dynamic dispatch.
//!
//! Layout: Active snippets are always packed at indices `0..count` in the
//! static array so that `snippet_list_all()` can return a clean contiguous
//! `&[Snippet]`.  Deleting a snippet shifts later entries left by one.
//! Because the kernel runs single-threaded, the `&'static` references
//! returned by `snippet_get()` are valid until the next mutation.

use crate::kernel::time;

// ── Constants ─────────────────────────────────────────────────────────────────

pub const MAX_SNIPPETS: usize = 64;
pub const MAX_NAME_LEN: usize = 64;
pub const MAX_CONTENT_LEN: usize = 512;
pub const MAX_TAG_LEN: usize = 32;
pub const MAX_TAGS: usize = 4;
pub const MAX_LANGUAGE_LEN: usize = 32;

// ── Error Type ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnippetError {
    /// All 64 slots are occupied.
    Full,
    /// No snippet with the given ID exists.
    NotFound,
    /// Name or content is empty or exceeds the fixed-size buffer.
    InvalidInput,
}

// ── Snippet Struct ────────────────────────────────────────────────────────────

/// A single code / text snippet.
///
/// Fields are null-terminated byte arrays (C-string convention).
/// `id == 0` marks an empty slot (sentinel value; valid IDs start at 1).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Snippet {
    pub id: u64,
    pub name: [u8; MAX_NAME_LEN],
    pub content: [u8; MAX_CONTENT_LEN],
    pub tags: [[u8; MAX_TAG_LEN]; MAX_TAGS],
    pub tag_count: u8,
    pub language: [u8; MAX_LANGUAGE_LEN],
    pub created_at: u64,
    pub use_count: u32,
    pub is_favorite: bool,
}

impl Snippet {
    /// Returns a zeroed-out snippet (id = 0, all arrays filled with 0).
    #[inline]
    pub const fn new() -> Self {
        Snippet {
            id: 0,
            name: [0u8; MAX_NAME_LEN],
            content: [0u8; MAX_CONTENT_LEN],
            tags: [[0u8; MAX_TAG_LEN]; MAX_TAGS],
            tag_count: 0,
            language: [0u8; MAX_LANGUAGE_LEN],
            created_at: 0,
            use_count: 0,
            is_favorite: false,
        }
    }
}

// ── SnippetStore ──────────────────────────────────────────────────────────────

/// Global snippet store.
///
/// Active snippets are compacted at indices `0..count` so that
/// [`snippet_list_all`] can return a contiguous slice without allocation.
pub struct SnippetStore {
    /// Snippet storage.  `id == 0` means the slot is empty.
    pub snippets: [Snippet; MAX_SNIPPETS],
    /// Monotonically increasing ID counter (next ID to assign).
    pub next_id: u64,
    /// Number of active (non-deleted) snippets.
    pub count: u32,
}

// ── Statistics ────────────────────────────────────────────────────────────────

/// Aggregate statistics over all snippets.
#[derive(Debug, Clone, Copy)]
pub struct SnippetStats {
    /// Total number of active snippets.
    pub total: u32,
    /// Number of distinct languages found among active snippets.
    pub by_language_count: u32,
    /// ID of the most frequently used snippet (0 if store is empty).
    pub most_used_id: u64,
    /// Use count of the most frequently used snippet.
    pub most_used_count: u32,
}

// ── Global Store Instance ─────────────────────────────────────────────────────

pub static mut SNIPPET_STORE: SnippetStore = SnippetStore {
    snippets: [Snippet::new(); MAX_SNIPPETS],
    next_id: 1,
    count: 0,
};

// ── Internal Helpers ──────────────────────────────────────────────────────────

/// Copy a `&str` into a fixed-size byte buffer as a **null-terminated** string.
///
/// Returns `Err(InvalidInput)` if the string (including the null terminator)
/// does not fit.
fn str_into_fixed(src: &str, dest: &mut [u8]) -> Result<(), SnippetError> {
    let bytes = src.as_bytes();
    if bytes.len() >= dest.len() {
        return Err(SnippetError::InvalidInput);
    }
    dest[..bytes.len()].copy_from_slice(bytes);
    dest[bytes.len()] = 0; // null terminator
    Ok(())
}

/// Read a null-terminated byte array back into a `&str` slice.
fn cstr_as_str(buf: &[u8]) -> &str {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    core::str::from_utf8(&buf[..end]).unwrap_or("")
}

/// Return the index of the first free slot (which is always `count` in
/// the compacted layout).
fn find_free_slot() -> Option<usize> {
    unsafe {
        let n = SNIPPET_STORE.count as usize;
        if n < MAX_SNIPPETS {
            Some(n)
        } else {
            None
        }
    }
}

/// Linear scan for a snippet by ID.  Only checks indices `0..count`.
fn find_slot_by_id(id: u64) -> Option<usize> {
    unsafe {
        let n = SNIPPET_STORE.count as usize;
        for i in 0..n {
            if SNIPPET_STORE.snippets[i].id == id {
                return Some(i);
            }
        }
    }
    None
}

/// Copy a single tag string into the `index`-th tag slot, trimming to
/// `MAX_TAG_LEN - 1` characters and null-terminating.
fn write_tag(tag: &str, tags: &mut [[u8; MAX_TAG_LEN]; MAX_TAGS], index: usize) {
    if index >= MAX_TAGS {
        return;
    }
    let src = tag.as_bytes();
    let max_body = MAX_TAG_LEN - 1;
    let copy_len = core::cmp::min(src.len(), max_body);
    tags[index][..copy_len].copy_from_slice(&src[..copy_len]);
    tags[index][copy_len] = 0;
    // Zero out the remainder (safety – should already be zero from init)
    if copy_len + 1 < MAX_TAG_LEN {
        for b in &mut tags[index][copy_len + 1..] {
            *b = 0;
        }
    }
}

/// Fill the `tags` array from a `&[&str]` slice.  Any extra slots are
/// zeroed out.  Returns the number of tags actually written.
fn write_tags(tags_src: &[&str], tags_dest: &mut [[u8; MAX_TAG_LEN]; MAX_TAGS]) -> u8 {
    let n = core::cmp::min(tags_src.len(), MAX_TAGS);
    for i in 0..MAX_TAGS {
        if i < n {
            write_tag(tags_src[i], tags_dest, i);
        } else {
            tags_dest[i] = [0u8; MAX_TAG_LEN];
        }
    }
    n as u8
}

/// Case-insensitive ASCII substring search inside a null-terminated
/// byte buffer.
fn content_contains(query: &[u8], content: &[u8]) -> bool {
    let query_len = query.len();
    if query_len == 0 {
        return false;
    }
    // Find the actual string length (up to the first NUL).
    let content_len = content.iter().position(|&b| b == 0).unwrap_or(content.len());
    if content_len < query_len {
        return false;
    }
    let text = &content[..content_len];
    for start in 0..=(content_len - query_len) {
        let mut matched = true;
        for (qi, &qb) in query.iter().enumerate() {
            if text[start + qi].to_ascii_lowercase() != qb.to_ascii_lowercase() {
                matched = false;
                break;
            }
        }
        if matched {
            return true;
        }
    }
    false
}

// ── Public API ────────────────────────────────────────────────────────────────

/// Add a new snippet.
///
/// Returns the assigned numeric ID on success, or a [`SnippetError`] on
/// failure (store full, name/content empty / too long).
pub fn snippet_add(name: &str, content: &str, language: &str, tags: &[&str]) -> Result<u64, SnippetError> {
    if name.is_empty() || content.is_empty() {
        return Err(SnippetError::InvalidInput);
    }

    unsafe {
        let slot = find_free_slot().ok_or(SnippetError::Full)?;
        let id = SNIPPET_STORE.next_id;
        SNIPPET_STORE.next_id = id.wrapping_add(1);

        let snip = &mut SNIPPET_STORE.snippets[slot];

        *snip = Snippet::new();
        snip.id = id;

        str_into_fixed(name, &mut snip.name)?;
        str_into_fixed(content, &mut snip.content)?;
        str_into_fixed(language, &mut snip.language)?;

        snip.tag_count = write_tags(tags, &mut snip.tags);
        snip.created_at = time::get_uptime_ms();

        SNIPPET_STORE.count += 1;

        Ok(id)
    }
}

/// Look up a snippet by its numeric ID.
///
/// Returns `None` if the ID does not belong to any active snippet.
///
/// **Note:** The returned `&'static` reference is valid until the next
/// mutation (add / delete) on the store.  Because the kernel is
/// single-threaded this does not cause aliasing issues.
pub fn snippet_get(id: u64) -> Option<&'static Snippet> {
    unsafe {
        let slot = find_slot_by_id(id)?;
        Some(&SNIPPET_STORE.snippets[slot])
    }
}

/// Update all fields of an existing snippet.
///
/// Returns `false` if `id` does not exist or if any of the new values are
/// too long for their fixed-size buffers.
pub fn snippet_update(id: u64, name: &str, content: &str, language: &str, tags: &[&str]) -> bool {
    unsafe {
        let slot = match find_slot_by_id(id) {
            Some(s) => s,
            None => return false,
        };

        let snip = &mut SNIPPET_STORE.snippets[slot];

        if str_into_fixed(name, &mut snip.name).is_err() {
            return false;
        }
        if str_into_fixed(content, &mut snip.content).is_err() {
            return false;
        }
        if str_into_fixed(language, &mut snip.language).is_err() {
            return false;
        }

        snip.tag_count = write_tags(tags, &mut snip.tags);

        true
    }
}

/// Delete a snippet by ID.
///
/// Compacts the store by shifting later entries left so that the
/// `snippet_list_all()` view stays contiguous.
///
/// Returns `false` if the ID does not exist.
pub fn snippet_delete(id: u64) -> bool {
    unsafe {
        let slot = match find_slot_by_id(id) {
            Some(s) => s,
            None => return false,
        };

        let count = SNIPPET_STORE.count as usize;

        // Shift everything after `slot` left by one position.
        for i in slot..(count - 1) {
            SNIPPET_STORE.snippets[i] = SNIPPET_STORE.snippets[i + 1];
        }
        // Clear the now-vacant tail slot.
        SNIPPET_STORE.snippets[count - 1] = Snippet::new();
        SNIPPET_STORE.count -= 1;

        true
    }
}

/// Return a contiguous slice of **all** active snippets.
///
/// This is possible without allocation because the store keeps active
/// snippets compacted at indices `0..count`.
pub fn snippet_list_all() -> &'static [Snippet] {
    unsafe {
        let n = SNIPPET_STORE.count as usize;
        &SNIPPET_STORE.snippets[..n]
    }
}

/// Search snippets by tag (exact, case-sensitive).
///
/// Writes the matching snippet IDs into `dest` and returns the number of
/// matches written.  At most `max` IDs are written.
pub fn snippet_search_by_tag_into(tag: &str, dest: &mut [u64], max: usize) -> u32 {
    let max_out = core::cmp::min(max, dest.len());
    let tag_bytes = tag.as_bytes();
    let mut written = 0u32;

    unsafe {
        let n = SNIPPET_STORE.count as usize;
        for i in 0..n {
            if written as usize >= max_out {
                break;
            }
            let snip = &SNIPPET_STORE.snippets[i];
            let tc = snip.tag_count as usize;
            for t in 0..tc {
                let tag_end = snip.tags[t]
                    .iter()
                    .position(|&b| b == 0)
                    .unwrap_or(MAX_TAG_LEN);
                if tag_end == tag_bytes.len() && &snip.tags[t][..tag_end] == tag_bytes {
                    dest[written as usize] = snip.id;
                    written += 1;
                    break; // avoid duplicate entries for the same snippet
                }
            }
        }
    }

    written
}

/// Search snippets by language (exact, case-sensitive).
///
/// Matching IDs are written into `dest`; returns the count of matches.
pub fn snippet_search_by_language(lang: &str, dest: &mut [u64], max: usize) -> u32 {
    let max_out = core::cmp::min(max, dest.len());
    let lang_bytes = lang.as_bytes();
    let mut written = 0u32;

    unsafe {
        let n = SNIPPET_STORE.count as usize;
        for i in 0..n {
            if written as usize >= max_out {
                break;
            }
            let snip = &SNIPPET_STORE.snippets[i];
            let lang_end = snip
                .language
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(MAX_LANGUAGE_LEN);
            if lang_end == lang_bytes.len() && &snip.language[..lang_end] == lang_bytes {
                dest[written as usize] = snip.id;
                written += 1;
            }
        }
    }

    written
}

/// Search snippets whose content contains `query` (case-insensitive
/// ASCII substring match).
///
/// Matching IDs are written into `dest`; returns the count of matches.
pub fn snippet_search_by_content(query: &str, dest: &mut [u64], max: usize) -> u32 {
    let max_out = core::cmp::min(max, dest.len());
    let query_bytes = query.as_bytes();
    let mut written = 0u32;

    unsafe {
        let n = SNIPPET_STORE.count as usize;
        for i in 0..n {
            if written as usize >= max_out {
                break;
            }
            let snip = &SNIPPET_STORE.snippets[i];
            if content_contains(query_bytes, &snip.content) {
                dest[written as usize] = snip.id;
                written += 1;
            }
        }
    }

    written
}

/// Increment the use count of a snippet.
///
/// Returns `false` if the ID does not exist.
pub fn snippet_increment_use(id: u64) -> bool {
    unsafe {
        let slot = match find_slot_by_id(id) {
            Some(s) => s,
            None => return false,
        };
        let snip = &mut SNIPPET_STORE.snippets[slot];
        snip.use_count = snip.use_count.wrapping_add(1);
        true
    }
}

/// Toggle the `is_favorite` flag of a snippet in-place.
///
/// Returns the **new** favourite state (`true` = favourite now), or
/// `false` if the ID does not exist.
pub fn snippet_toggle_favorite(id: u64) -> bool {
    unsafe {
        let slot = match find_slot_by_id(id) {
            Some(s) => s,
            None => return false,
        };
        let snip = &mut SNIPPET_STORE.snippets[slot];
        snip.is_favorite = !snip.is_favorite;
        snip.is_favorite
    }
}

/// Write the IDs of all favourite snippets into `dest`.
///
/// Returns the number of IDs written.
pub fn snippet_get_favorites_into(dest: &mut [u64], max: usize) -> u32 {
    let max_out = core::cmp::min(max, dest.len());
    let mut written = 0u32;

    unsafe {
        let n = SNIPPET_STORE.count as usize;
        for i in 0..n {
            if written as usize >= max_out {
                break;
            }
            let snip = &SNIPPET_STORE.snippets[i];
            if snip.is_favorite {
                dest[written as usize] = snip.id;
                written += 1;
            }
        }
    }

    written
}

/// Compute aggregate statistics over all active snippets.
pub fn snippet_stats() -> SnippetStats {
    let mut stats = SnippetStats {
        total: 0,
        by_language_count: 0,
        most_used_id: 0,
        most_used_count: 0,
    };

    // ── Collect language set ──────────────────────────────────────────────
    // We do a simple O(n²) uniqueness check — n ≤ 64, so this is negligible.
    let mut lang_set: [u64; MAX_SNIPPETS] = [0; MAX_SNIPPETS];
    let mut lang_count = 0u32;

    unsafe {
        let n = SNIPPET_STORE.count as usize;
        stats.total = SNIPPET_STORE.count;

        for i in 0..n {
            let snip = &SNIPPET_STORE.snippets[i];

            // Update most-used tracking
            if snip.use_count > stats.most_used_count {
                stats.most_used_count = snip.use_count;
                stats.most_used_id = snip.id;
            }

            // Check language uniqueness via a simple hash (FNV-1a-like, on
            // the language bytes).  Collisions are possible but extremely
            // unlikely with 64 entries and 32-byte keys.
            let lang_str = cstr_as_str(&snip.language);
            if !lang_str.is_empty() {
                let mut hash: u64 = 0xcbf29ce484222325; // FNV offset basis
                for &b in lang_str.as_bytes() {
                    hash ^= b as u64;
                    hash = hash.wrapping_mul(0x100000001b3); // FNV prime
                }
                let mut found = false;
                for j in 0..lang_count as usize {
                    if lang_set[j] == hash {
                        found = true;
                        break;
                    }
                }
                if !found {
                    lang_set[lang_count as usize] = hash;
                    lang_count += 1;
                }
            }
        }
    }

    stats.by_language_count = lang_count;
    stats
}
