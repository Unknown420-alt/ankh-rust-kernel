//! Performance counters for the ANKH kernel.
//!
//! Exposes a single global `PERF` static with atomic counters
//! for key kernel events (syscalls, context switches, page faults,
//! IRQs, page allocations, heap allocations).
//!
//! All counters use `Ordering::Relaxed` — metrics counters have no
//! ordering requirements relative to other memory operations.

use core::sync::atomic::{AtomicU64, Ordering};

/// PerfCounters — atomic performance counters for kernel metrics.
pub struct PerfCounters {
    /// Total number of syscalls processed.
    pub syscalls: AtomicU64,
    /// Context switch count (voluntary + involuntary).
    pub ctx_switches: AtomicU64,
    /// Total page faults (kernel + user, handled + unhandled).
    pub page_faults: AtomicU64,
    /// IRQ counts per ISA vector (0..16).
    pub irqs: [AtomicU64; 16],
    /// Physical page claims (allocations via `alloc_phys_page`).
    pub pclaims: AtomicU64,
    /// Kernel heap allocations (calls to `kmalloc`).
    pub kalloc_count: AtomicU64,
}

impl PerfCounters {
    /// Create a new `PerfCounters` with all counters zeroed.
    #[inline]
    pub const fn new() -> Self {
        PerfCounters {
            syscalls: AtomicU64::new(0),
            ctx_switches: AtomicU64::new(0),
            page_faults: AtomicU64::new(0),
            irqs: [
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
                AtomicU64::new(0),
            ],
            pclaims: AtomicU64::new(0),
            kalloc_count: AtomicU64::new(0),
        }
    }

    /// Increment the syscall counter.
    #[inline]
    pub fn inc_syscalls(&self) {
        self.syscalls.fetch_add(1, Ordering::Relaxed);
    }

    /// Increment the context switch counter.
    #[inline]
    pub fn inc_ctx_switch(&self) {
        self.ctx_switches.fetch_add(1, Ordering::Relaxed);
    }

    /// Increment the page fault counter.
    #[inline]
    pub fn inc_page_fault(&self) {
        self.page_faults.fetch_add(1, Ordering::Relaxed);
    }

    /// Increment the IRQ counter for the given vector (0..16).
    /// Vectors outside 0..16 are silently ignored.
    #[inline]
    pub fn inc_irq(&self, vector: u32) {
        if (vector as usize) < 16 {
            self.irqs[vector as usize].fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Increment the page claim counter.
    #[inline]
    pub fn inc_pclaim(&self) {
        self.pclaims.fetch_add(1, Ordering::Relaxed);
    }

    /// Increment the kernel heap allocation counter.
    #[inline]
    pub fn inc_kalloc(&self) {
        self.kalloc_count.fetch_add(1, Ordering::Relaxed);
    }

    /// Snapshot key counters into a flat array for syscall return.
    ///
    /// Returns `(version, [syscalls, ctx_switches, page_faults,
    ///                  irqs_total, pclaims, kalloc_count, 0, 0])`.
    ///
    /// The first element is a format version tag (currently 0).
    /// The array layout is stable for a given version.
    pub fn dump(&self) -> (u64, [u64; 8]) {
        let irqs_total = self
            .irqs
            .iter()
            .fold(0u64, |acc, irq| acc + irq.load(Ordering::Relaxed));
        (
            0, // format version
            [
                self.syscalls.load(Ordering::Relaxed),
                self.ctx_switches.load(Ordering::Relaxed),
                self.page_faults.load(Ordering::Relaxed),
                irqs_total,
                self.pclaims.load(Ordering::Relaxed),
                self.kalloc_count.load(Ordering::Relaxed),
                0, // reserved
                0, // reserved
            ],
        )
    }
}

/// Global performance counters instance.
pub static PERF: PerfCounters = PerfCounters::new();
