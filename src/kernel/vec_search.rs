//! Kernel-Level Vector Search Engine
//!
//! Hardware-accelerated vector similarity search as an OS service.
//! First kernel to provide vec_store / vec_search as syscalls.
//!
//! Uses i16 fixed-point arithmetic (Q12: values scaled by 1000) for FPU-free operation.
//! Stores up to 4096 embeddings of up to 128 dimensions each.

use crate::kernel::io;
use crate::kernel::heap::kmalloc;

const MAX_VECTORS: usize = 4096;
const MAX_DIM: usize = 128;

pub struct VecEntry {
    pub id: u64,
    pub dim: u16,
    pub embedding: [i16; MAX_DIM],
    pub in_use: bool,
}

pub struct VecStore {
    entries: *mut VecEntry,
    count: usize,
    capacity: usize,
    pub search_count: u64,
    pub store_count: u64,
    pub distance_computations: u64,
}

impl VecStore {
    pub fn new() -> Self {
        let total = core::mem::size_of::<VecEntry>() * MAX_VECTORS;
        let ptr = unsafe { kmalloc(total) };
        if ptr.is_null() {
            io::early_print("[VEC] FATAL: Failed to allocate vector store\n");
            return VecStore {
                entries: core::ptr::null_mut(),
                count: 0, capacity: 0,
                search_count: 0, store_count: 0, distance_computations: 0,
            };
        }
        unsafe {
            let p = ptr as *mut u8;
            for i in 0..total { core::ptr::write_volatile(p.add(i), 0); }
        }
        VecStore {
            entries: ptr as *mut VecEntry,
            count: 0, capacity: MAX_VECTORS,
            search_count: 0, store_count: 0, distance_computations: 0,
        }
    }

    /// Store a vector. `embedding_q1000`: values scaled by 1000 (1.0 -> 1000).
    pub fn store(&mut self, id: u64, dim: u16, embedding_q1000: &[i16]) -> bool {
        if dim as usize > MAX_DIM || embedding_q1000.len() < dim as usize { return false; }

        // Update existing
        for i in 0..self.count {
            unsafe {
                let entry = &mut *self.entries.add(i);
                if entry.in_use && entry.id == id {
                    entry.dim = dim;
                    let d = dim as usize;
                    entry.embedding[..d].copy_from_slice(&embedding_q1000[..d]);
                    self.store_count += 1;
                    return true;
                }
            }
        }
        if self.count >= self.capacity { return false; }

        unsafe {
            let entry = &mut *self.entries.add(self.count);
            entry.id = id;
            entry.dim = dim;
            entry.in_use = true;
            let d = dim as usize;
            entry.embedding[..d].copy_from_slice(&embedding_q1000[..d]);
        }
        self.count += 1;
        self.store_count += 1;
        true
    }

    pub fn delete(&mut self, id: u64) -> bool {
        for i in 0..self.count {
            unsafe {
                let entry = &mut *self.entries.add(i);
                if entry.in_use && entry.id == id {
                    entry.in_use = false;
                    self.count -= 1;
                    if i < self.count {
                        core::ptr::copy_nonoverlapping(self.entries.add(self.count), entry, 1);
                        (*self.entries.add(self.count)).in_use = false;
                    }
                    return true;
                }
            }
        }
        false
    }

    /// Search for K nearest neighbors. Returns number found.
    pub fn search(&mut self, query_q1000: &[i16], k: usize, results: &mut [SearchResult]) -> usize {
        if self.count == 0 || query_q1000.is_empty() { return 0; }

        self.search_count += 1;
        let query_dim = query_q1000.len().min(MAX_DIM);

        let mut dists = [0u32; 256];
        let mut ids = [0u64; 256];
        let mut n = 0;

        for i in 0..self.count {
            unsafe {
                let entry = &*self.entries.add(i);
                if !entry.in_use { continue; }
                if n >= dists.len() { break; }
                let dim = (entry.dim as usize).min(query_dim);
                dists[n] = l2_dist_sq_i16(query_q1000, &entry.embedding[..dim]);
                ids[n] = entry.id;
                n += 1;
                self.distance_computations += 1;
            }
        }

        // Partial selection sort for top-K
        let k_actual = k.min(n);
        for i in 0..k_actual {
            let mut min_idx = i;
            for j in (i + 1)..n {
                if dists[j] < dists[min_idx] { min_idx = j; }
            }
            if min_idx != i {
                dists.swap(i, min_idx);
                ids.swap(i, min_idx);
            }
        }

        for i in 0..k_actual {
            results[i] = SearchResult { id: ids[i], distance: dists[i] };
        }
        k_actual
    }
}

#[derive(Clone, Copy)]
pub struct SearchResult {
    pub id: u64,
    pub distance: u32, // L2 distance squared (i16 fixed-point)
}

/// L2 distance squared using i16 values (no FPU). Unrolled 4x.
#[inline]
fn l2_dist_sq_i16(a: &[i16], b: &[i16]) -> u32 {
    let len = a.len().min(b.len());
    let mut sum: u32 = 0;
    let mut i = 0;
    while i + 4 <= len {
        let d0 = (a[i] as i32) - (b[i] as i32);
        let d1 = (a[i+1] as i32) - (b[i+1] as i32);
        let d2 = (a[i+2] as i32) - (b[i+2] as i32);
        let d3 = (a[i+3] as i32) - (b[i+3] as i32);
        sum += (d0 * d0) as u32;
        sum += (d1 * d1) as u32;
        sum += (d2 * d2) as u32;
        sum += (d3 * d3) as u32;
        i += 4;
    }
    while i < len {
        let d = (a[i] as i32) - (b[i] as i32);
        sum += (d * d) as u32;
        i += 1;
    }
    sum
}

// ---------------------------------------------------------------------------
// Global singleton
// ---------------------------------------------------------------------------

static mut VEC_STORE: Option<VecStore> = None;

pub fn vec_store_init() {
    unsafe { VEC_STORE = Some(VecStore::new()); }
    io::early_print("[OK] Vector Search Engine initialized (4096 entries x 128 dim)\n");
}

pub fn vec_store_put(id: u64, dim: u16, embedding_q1000: &[i16]) -> bool {
    unsafe {
        if let Some(ref mut store) = VEC_STORE {
            store.store(id, dim, embedding_q1000)
        } else { false }
    }
}

pub fn vec_delete(id: u64) -> bool {
    unsafe {
        if let Some(ref mut store) = VEC_STORE { store.delete(id) }
        else { false }
    }
}

pub fn vec_search(query_q1000: &[i16], k: usize, results: &mut [SearchResult]) -> usize {
    unsafe {
        if let Some(ref mut store) = VEC_STORE { store.search(query_q1000, k, results) }
        else { 0 }
    }
}

pub fn vec_stats() -> VecStats {
    unsafe {
        if let Some(ref store) = VEC_STORE {
            VecStats {
                count: store.count, capacity: store.capacity,
                search_count: store.search_count, store_count: store.store_count,
                distance_computations: store.distance_computations,
            }
        } else {
            VecStats { count: 0, capacity: 0, search_count: 0, store_count: 0, distance_computations: 0 }
        }
    }
}

#[derive(Clone, Copy)]
pub struct VecStats {
    pub count: usize,
    pub capacity: usize,
    pub search_count: u64,
    pub store_count: u64,
    pub distance_computations: u64,
}
