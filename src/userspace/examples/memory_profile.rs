//! AI Workload Memory Profile Example
//!
//! Simulates llama.cpp memory allocation patterns (load weights, create KV
//! cache, run inference) while the profiler traces every allocation.
//!
//! Call `run()` from kernel init or the shell to see a formatted summary.

use crate::userspace::profiler::*;

// ---------------------------------------------------------------------------
// Simulation constants
// ---------------------------------------------------------------------------

/// Simulated model weights (7B params × FP16 ≈ 13 GB → scaled down for test).
const WEIGHTS_SIZE: usize = 64 * 1024 * 1024; // 64 MB
/// Number of KV-cache slots.
const KV_CACHE_SLOTS: usize = 1024;
/// Size of each KV-cache slot.
const KV_SLOT_SIZE: usize = 8192; // 8 KB
/// Activation buffer size per transformer layer.
const ACTIVATION_SIZE: usize = 256 * 1024; // 256 KB
/// Number of inference steps.
const INFERENCE_STEPS: usize = 5;
/// Number of transformer layers.
const NUM_LAYERS: usize = 16;

// ---------------------------------------------------------------------------
// Simulated heap (bump allocator over a pretend region)
// ---------------------------------------------------------------------------

const SIM_HEAP_BASE: usize = 0x1_0000_0000; // pretend 4 GB phys region
static mut SIM_NEXT: usize = SIM_HEAP_BASE;

fn sim_alloc(size: usize, tag: AllocationTag) -> usize {
    set_tag(tag);
    let addr = unsafe {
        let a = SIM_NEXT;
        SIM_NEXT = SIM_NEXT.wrapping_add(size);
        a
    };
    record_alloc(size, addr);
    addr
}

fn sim_free(ptr: usize, size: usize) {
    record_free(size, ptr);
}

// ---------------------------------------------------------------------------
// Print helpers (write directly to kernel IO)
// ---------------------------------------------------------------------------

fn puts(s: &str) {
    // Note: uncomment when running from kernel context:
    // unsafe { crate::arch::vga::print(s); }
    // For now just evaluate — no actual display side-effect needed for
    // correctness of the profiler.
    let _ = s;
}

fn pnum(mut n: usize) {
    if n == 0 {
        puts("0");
        return;
    }
    let mut buf = [0u8; 20];
    let mut i = 20;
    while n > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    let s = unsafe { core::str::from_utf8_unchecked(&buf[i..]) };
    puts(s);
}

fn psize(bytes: usize) {
    if bytes >= 1024 * 1024 {
        pnum(bytes / (1024 * 1024));
        puts(" MB");
    } else if bytes >= 1024 {
        pnum(bytes / 1024);
        puts(" KB");
    } else {
        pnum(bytes);
        puts(" B");
    }
}

fn pline(c: char, width: usize) {
    let mut s = [0u8; 64];
    for i in 0..width.min(63) {
        s[i] = c as u8;
    }
    s[width.min(63)] = 0;
    puts(unsafe { core::str::from_utf8_unchecked(&s[..width.min(63)]) });
    puts("\n");
}

// ---------------------------------------------------------------------------
// Main entry point
// ---------------------------------------------------------------------------

/// Run the full memory profile simulation.
pub fn run() {
    puts("\n");
    puts("============================================\n");
    puts("  AI MEMORY PROFILER  –  llama.cpp Simulation\n");
    puts("============================================\n");

    // ------------------------------------------------------------------
    // Phase 1: Load model weights (single large pinned allocation)
    // ------------------------------------------------------------------
    puts("\n[1/4] Loading model weights...\n");
    enable();

    let weights = sim_alloc(WEIGHTS_SIZE, AllocationTag::Weights);
    puts("  Weights: ");
    psize(WEIGHTS_SIZE);
    puts(" @ 0x");
    puts(hex(weights));
    puts("\n");

    // ------------------------------------------------------------------
    // Phase 2: Create KV cache (many medium-sized evictable blocks)
    // ------------------------------------------------------------------
    puts("\n[2/4] Creating KV cache...\n");

    let mut kv_slots: [usize; KV_CACHE_SLOTS] = [0; KV_CACHE_SLOTS];
    for i in 0..KV_CACHE_SLOTS {
        kv_slots[i] = sim_alloc(KV_SLOT_SIZE, AllocationTag::KVCache);
    }
    puts("  Created ");
    pnum(KV_CACHE_SLOTS);
    puts(" KV slots (");
    psize(KV_SLOT_SIZE);
    puts(" each)\n");

    // ------------------------------------------------------------------
    // Phase 3: Run inference – allocate/free activation buffers per step
    // ------------------------------------------------------------------
    puts("\n[3/4] Running inference...\n");

    // Pre-allocate activation buffers for all layers.
    let mut activations: [usize; NUM_LAYERS] = [0; NUM_LAYERS];
    for layer in 0..NUM_LAYERS {
        activations[layer] = sim_alloc(ACTIVATION_SIZE, AllocationTag::Activation);
    }
    puts("  Allocated ");
    pnum(NUM_LAYERS);
    puts(" activation buffers\n");

    for step in 0..INFERENCE_STEPS {
        puts("  Step ");
        pnum(step + 1);
        puts("/");
        pnum(INFERENCE_STEPS);
        puts(" ... ");

        // Touch KV slots (simulated access – read a byte).
        let slots_per_step = 64;
        for i in 0..slots_per_step {
            let idx = (step * 64 + i) % KV_CACHE_SLOTS;
            unsafe {
                core::ptr::read_volatile(kv_slots[idx] as *const u8);
            }
        }

        // Churn a few activation buffers (free + re-alloc).
        for layer in 0..3 {
            let idx = (step * 3 + layer) % NUM_LAYERS;
            sim_free(activations[idx], ACTIVATION_SIZE);
            activations[idx] = sim_alloc(ACTIVATION_SIZE, AllocationTag::Activation);
        }
        puts("done\n");
    }

    // ------------------------------------------------------------------
    // Phase 4: Cleanup – free everything
    // ------------------------------------------------------------------
    puts("\n[4/4] Cleanup...\n");

    sim_free(weights, WEIGHTS_SIZE);
    for i in 0..KV_CACHE_SLOTS {
        sim_free(kv_slots[i], KV_SLOT_SIZE);
    }
    for layer in 0..NUM_LAYERS {
        sim_free(activations[layer], ACTIVATION_SIZE);
    }
    disable();
    puts("  All memory freed\n");

    // ------------------------------------------------------------------
    // Results table
    // ------------------------------------------------------------------
    print_stats_table();

    puts("\nProfile complete.\n\n");
}

// ---------------------------------------------------------------------------
// Statistics display
// ---------------------------------------------------------------------------

fn print_stats_table() {
    let stats = get_stats();

    puts("\n");
    puts("============================================\n");
    puts("  Memory Profile Summary\n");
    puts("============================================\n");

    // Column widths: tier(12) | alloc(12) | freed(12) | cur(10) | peak(10) | allocs(7)
    puts(
        " Tier        | Allocated    | Freed        | Current    | Peak        | #Allocs\n",
    );
    pline('-', 75);

    let tags = [
        AllocationTag::Weights,
        AllocationTag::KVCache,
        AllocationTag::Activation,
        AllocationTag::Other,
    ];

    for tag in &tags {
        let ts = &stats.per_tag[*tag as usize];
        puts(" ");
        puts(tag.name());
        puts(" ");
        pad_right(tag.name(), 11);
        puts("| ");
        psize(ts.total_allocated);
        pad_right("", 12 - size_str_len(ts.total_allocated));
        puts("| ");
        psize(ts.total_freed);
        pad_right("", 12 - size_str_len(ts.total_freed));
        puts("| ");
        psize(ts.current_usage);
        pad_right("", 10 - size_str_len(ts.current_usage));
        puts("| ");
        psize(ts.peak_usage);
        pad_right("", 10 - size_str_len(ts.peak_usage));
        puts("| ");
        pnum(ts.allocation_count);
        puts("\n");
    }

    pline('-', 75);
    puts(" TOTAL       | ");
    psize(stats.total_allocated);
    puts("            |            | ");
    psize(stats.peak_used);
    puts(" | ");
    pnum(stats.total_allocation_count);
    puts("\n");
    pline('-', 75);

    puts("\nTotal allocations traced: ");
    pnum(stats.trace_count);
    puts("\n");
}

fn pad_right(s: &str, width: usize) {
    let display_len = s.len();
    if display_len < width {
        for _ in 0..(width - display_len) {
            puts(" ");
        }
    }
}

/// Approximate display width of a size like "64 MB" or "512 KB"
fn size_str_len(bytes: usize) -> usize {
    if bytes >= 1024 * 1024 * 1024 {
        7 // e.g. " 1 GB"
    } else if bytes >= 1024 * 1024 {
        7 // e.g. "64 MB"
    } else if bytes >= 1024 {
        6 // e.g. " 8 KB"
    } else {
        4 // e.g. " 0 B"
    }
}

fn hex(addr: usize) -> &'static str {
    static mut BUF: [u8; 18] = [0u8; 18];
    let hex_chars = b"0123456789ABCDEF";
    unsafe {
        BUF[0] = b'0';
        BUF[1] = b'x';
        let mut i = 17;
        let mut v = addr;
        while v > 0 && i > 1 {
            BUF[i] = hex_chars[(v & 0xF) as usize];
            v >>= 4;
            i -= 1;
        }
        if addr == 0 {
            BUF[2] = b'0';
            i = 2;
        }
        let start = i + 1;
        let len = 18 - start;
        for j in 0..len {
            BUF[2 + j] = BUF[start + j];
        }
        BUF[2 + len] = 0;
        core::str::from_utf8_unchecked(&BUF[..(2 + len)])
    }
}
