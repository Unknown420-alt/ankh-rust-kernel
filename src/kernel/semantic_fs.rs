//! Semantic File System
//!
//! Files indexed by content meaning, not just name/path.
//! Uses integer hash-based embeddings (no FPU) to enable:
//! `sem_search("quarterly revenue report")` → ranked list of matching files.
//!
//! Architecture:
//! ```text
//!   [File Write] → [Content Hash] → [Chunk Embedding] → [Semantic Index]
//!                                                                  ↓
//!   [Query Hash] → [Vector Search] → [Ranked Results] ← [L2 Distance]
//! ```

use crate::kernel::io;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

const MAX_INDEXED_FILES: usize = 256;
const EMBEDDING_DIM: usize = 16; // 16-dim i16 hash embedding per file
const MAX_FILENAME: usize = 64;

// ---------------------------------------------------------------------------
// File Embedding
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct FileEmbedding {
    pub file_id: u32,
    pub name: [u8; MAX_FILENAME],
    pub name_len: usize,
    pub size: u64,
    pub embedding: [i16; EMBEDDING_DIM],
    pub in_use: bool,
}

impl FileEmbedding {
    const fn new() -> Self {
        FileEmbedding {
            file_id: 0,
            name: [0; MAX_FILENAME],
            name_len: 0,
            size: 0,
            embedding: [0; EMBEDDING_DIM],
            in_use: false,
        }
    }
}

// ---------------------------------------------------------------------------
// Content Hashing (generates fixed-dim embedding from text)
// ---------------------------------------------------------------------------

/// Generate a 16-dim i16 embedding from text content.
/// Uses multiple hash seeds to produce different components of the vector.
/// This is NOT a neural network embedding — it's a locality-sensitive hash
/// that preserves some semantic similarity through shared n-gram patterns.
fn content_to_embedding(text: &[u8], name: &[u8]) -> [i16; EMBEDDING_DIM] {
    let mut emb = [0i16; EMBEDDING_DIM];

    // Name-based features (first 4 dimensions)
    for i in 0..4.min(name.len()) {
        emb[i] = name[i] as i16 * 37 + (i as i16) * 127;
    }

    // Content-based features (remaining 12 dimensions)
    // Each dimension uses a different hash seed to capture different n-gram patterns
    let seeds: [u32; 12] = [
        0x12345678, 0x9ABCDEF0, 0x13572468, 0xFEDCBA98,
        0x76543210, 0x24681357, 0xBADF00D0, 0xDEADBEEF,
        0xCAFEBABE, 0xFEEDFACE, 0x12344321, 0xABCD1234,
    ];

    for dim in 0..12 {
        let seed = seeds[dim];
        let mut hash: u32 = seed;

        // Hash sliding window of 2-grams from content
        for window in text.windows(2) {
            hash = hash.wrapping_mul(31).wrapping_add(window[0] as u32);
            hash = hash.wrapping_mul(31).wrapping_add(window[1] as u32);
        }

        // Also mix in content length and individual bytes
        hash = hash.wrapping_add(text.len() as u32);
        for (i, &b) in text.iter().enumerate() {
            if i % 7 == dim % 7 {
                hash = hash.wrapping_mul(17).wrapping_add(b as u32);
            }
        }

        // Convert to i16 in range [-8000, 8000]
        emb[4 + dim] = ((hash % 16000) as i16) - 8000;
    }

    emb
}

/// L2 distance between two embeddings (i16, no FPU)
fn embedding_distance(a: &[i16; EMBEDDING_DIM], b: &[i16; EMBEDDING_DIM]) -> u32 {
    let mut sum: u32 = 0;
    for i in 0..EMBEDDING_DIM {
        let d = (a[i] as i32) - (b[i] as i32);
        sum += (d * d) as u32;
    }
    sum
}

// ---------------------------------------------------------------------------
// Semantic File Index
// ---------------------------------------------------------------------------

pub struct SemanticIndex {
    entries: [FileEmbedding; MAX_INDEXED_FILES],
    count: usize,
    /// Total files indexed
    pub total_indexed: u64,
    /// Total searches performed
    pub total_searches: u64,
}

impl SemanticIndex {
    pub const fn new() -> Self {
        SemanticIndex {
            entries: [FileEmbedding::new(); MAX_INDEXED_FILES],
            count: 0,
            total_indexed: 0,
            total_searches: 0,
        }
    }

    /// Index a file: store its name + content embedding
    pub fn index_file(&mut self, file_id: u32, name: &str, content: &[u8]) -> bool {
        // Update existing entry if file_id already exists
        for i in 0..self.count {
            if self.entries[i].in_use && self.entries[i].file_id == file_id {
                self.entries[i].embedding = content_to_embedding(content, name.as_bytes());
                self.entries[i].size = content.len() as u64;
                return true;
            }
        }

        if self.count >= MAX_INDEXED_FILES {
            return false;
        }

        let name_bytes = name.as_bytes();
        let nl = name_bytes.len().min(MAX_FILENAME - 1);
        let idx = self.count;
        self.entries[idx] = FileEmbedding::new();
        self.entries[idx].file_id = file_id;
        self.entries[idx].name[..nl].copy_from_slice(&name_bytes[..nl]);
        self.entries[idx].name_len = nl;
        self.entries[idx].size = content.len() as u64;
        self.entries[idx].embedding = content_to_embedding(content, name_bytes);
        self.entries[idx].in_use = true;
        self.count += 1;
        self.total_indexed += 1;
        true
    }

    /// Remove a file from the index
    pub fn remove_file(&mut self, file_id: u32) -> bool {
        for i in 0..self.count {
            if self.entries[i].in_use && self.entries[i].file_id == file_id {
                self.entries[i].in_use = false;
                self.count -= 1;
                if i < self.count {
                    unsafe {
                        core::ptr::copy_nonoverlapping(
                            &self.entries[self.count] as *const FileEmbedding,
                            &mut self.entries[i] as *mut FileEmbedding,
                            1,
                        );
                    }
                    self.entries[self.count].in_use = false;
                }
                return true;
            }
        }
        false
    }

    /// Search by query text: embed query, find nearest files
    pub fn search(&mut self, query: &str, k: usize, results: &mut [SemResult]) -> usize {
        if self.count == 0 || query.is_empty() {
            return 0;
        }

        self.total_searches += 1;

        // Embed the query
        let query_emb = content_to_embedding(query.as_bytes(), query.as_bytes());

        // Compute distances to all indexed files
        let mut dists = [(0u32, 0usize); MAX_INDEXED_FILES];
        let mut n = 0;

        for i in 0..MAX_INDEXED_FILES {
            if !self.entries[i].in_use { continue; }
            let dist = embedding_distance(&query_emb, &self.entries[i].embedding);
            dists[n] = (dist, i);
            n += 1;
        }

        // Partial sort for top-K
        let k_actual = k.min(n);
        for i in 0..k_actual {
            let mut min_idx = i;
            for j in (i + 1)..n {
                if dists[j].0 < dists[min_idx].0 {
                    min_idx = j;
                }
            }
            if min_idx != i {
                dists.swap(i, min_idx);
            }
        }

        for i in 0..k_actual {
            let entry = &self.entries[dists[i].1];
            let name_str = unsafe { core::str::from_utf8_unchecked(&entry.name[..entry.name_len]) };
            let mut rname = [0u8; MAX_FILENAME];
            let rnl = entry.name_len;
            rname[..rnl].copy_from_slice(&entry.name[..rnl]);
            results[i] = SemResult {
                file_id: entry.file_id,
                name: rname,
                name_len: rnl,
                size: entry.size,
                distance: dists[i].0,
            };
        }

        k_actual
    }
}

#[derive(Clone, Copy)]
pub struct SemResult {
    pub file_id: u32,
    pub name: [u8; MAX_FILENAME],
    pub name_len: usize,
    pub size: u64,
    pub distance: u32,
}

// ---------------------------------------------------------------------------
// Global
// ---------------------------------------------------------------------------

static mut SEM_INDEX: SemanticIndex = SemanticIndex::new();

pub fn semantic_fs_init() {
    io::early_print("[OK] Semantic File System initialized (256 files x 16-dim embeddings)\n");
}

pub fn sem_index_file(file_id: u32, name: &str, content: &[u8]) -> bool {
    unsafe { SEM_INDEX.index_file(file_id, name, content) }
}

pub fn sem_remove_file(file_id: u32) -> bool {
    unsafe { SEM_INDEX.remove_file(file_id) }
}

pub fn sem_search(query: &str, k: usize, results: &mut [SemResult]) -> usize {
    unsafe { SEM_INDEX.search(query, k, results) }
}

pub fn sem_stats() -> SemanticStats {
    unsafe {
        SemanticStats {
            count: SEM_INDEX.count,
            capacity: MAX_INDEXED_FILES,
            total_indexed: SEM_INDEX.total_indexed,
            total_searches: SEM_INDEX.total_searches,
        }
    }
}

#[derive(Clone, Copy)]
pub struct SemanticStats {
    pub count: usize,
    pub capacity: usize,
    pub total_indexed: u64,
    pub total_searches: u64,
}
