//! Address Space Layout Randomization
//! Randomizes base addresses for user processes

use core::sync::atomic::{AtomicU64, Ordering};

static ASLR_SEED: AtomicU64 = AtomicU64::new(0);

/// Initialize ASLR seed from TSC
pub fn init() {
    let tsc: u64;
    unsafe {
        let lo: u32;
        let hi: u32;
        core::arch::asm!("rdtsc", out("eax") lo, out("edx") hi);
        tsc = (hi as u64) << 32 | lo as u64;
    }
    ASLR_SEED.store(tsc, Ordering::Relaxed);
}

/// Get a randomized offset for user address space
pub fn randomize_offset() -> u64 {
    let seed = ASLR_SEED.load(Ordering::Relaxed);
    // Simple LCG: (seed * 6364136223846793005 + 1) mod 2^64
    let new_seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
    ASLR_SEED.store(new_seed, Ordering::Relaxed);
    // Return offset in range 0x1000000..0x10000000 (16MB-256MB)
    (new_seed % 0x0F000000).wrapping_add(0x01000000)
}

/// Get randomized user stack base
pub fn randomize_stack_base() -> usize {
    randomize_offset() as usize
}

/// Advance the LCG and return the next pseudo-random value
fn next_random() -> u64 {
    let seed = ASLR_SEED.load(Ordering::Relaxed);
    let new_seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
    ASLR_SEED.store(new_seed, Ordering::Relaxed);
    new_seed
}

/// Randomize the binary load base: 0–2 MB offset in page-size (4 KiB) steps
pub fn randomize_binary_base() -> usize {
    (next_random() as usize % 0x200000) & !0xFFF
}

/// Randomize the heap base: 0–64 MB offset in page-size (4 KiB) steps
pub fn randomize_heap_base() -> usize {
    (next_random() as usize % 0x400_0000) & !0xFFF
}
