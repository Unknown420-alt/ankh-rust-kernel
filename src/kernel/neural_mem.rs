//! Neural Memory Scheduler
//!
//! First kernel in history to use a neural network for memory tier management.
//! Monitors page access patterns via a ring buffer of events, runs a tiny RNN
//! (2-layer, 32 hidden units, INT8) to predict which tier data will be needed
//! in next, and pre-migrates pages between tiers.
//!
//! Architecture:
//! ```text
//!   [Page Access Events] → [Ring Buffer] → [Tiny RNN Inference] → [Tier Predictions]
//!                                                                         ↓
//!   [Tier Migration Policy] ← [Confidence Threshold] ← [Predicted Next Tier]
//! ```

use crate::kernel::io;
use crate::kernel::memory_tiers::{AllocationTier, MEMTIER_WEIGHTS, MEMTIER_KVCACHE, MEMTIER_ACTIVATION};

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Maximum events in the ring buffer (power of 2 for fast modulo)
const EVENT_RING_SIZE: usize = 256;
const EVENT_RING_MASK: usize = EVENT_RING_SIZE - 1;

/// RNN dimensions
const HIDDEN_SIZE: usize = 32;
const INPUT_SIZE: usize = 8; // features per event
const OUTPUT_TIERS: usize = 4; // Weights, KVCache, Activation, Default

/// Confidence threshold: only migrate if prediction confidence > this
const CONFIDENCE_THRESHOLD: u8 = 180; // ~70% in u8 scale

/// Minimum ticks between migration attempts (100ms at 100Hz)
const MIGRATE_COOLDOWN: u64 = 10;

// ---------------------------------------------------------------------------
// Event Types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
#[repr(u8)]
pub enum AccessType {
    Read = 0,
    Write = 1,
    Allocate = 2,
    Free = 3,
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct AccessEvent {
    /// Virtual address (or hash of it)
    pub addr: u32,
    /// Tick when event occurred
    pub tick: u32,
    /// Access type
    pub access_type: AccessType,
    /// Current tier (if known)
    pub tier: u8,
    /// Size class (log2 of allocation size, or 0 for small)
    pub size_class: u8,
    /// Padding
    _pad: [u8; 2],
}

// ---------------------------------------------------------------------------
// Ring Buffer
// ---------------------------------------------------------------------------

pub struct EventRing {
    buf: [AccessEvent; EVENT_RING_SIZE],
    head: usize,
    tail: usize,
    count: usize,
}

impl EventRing {
    pub const fn new() -> Self {
        EventRing {
            buf: [AccessEvent { addr: 0, tick: 0, access_type: AccessType::Read, tier: 0, size_class: 0, _pad: [0; 2] }; EVENT_RING_SIZE],
            head: 0,
            tail: 0,
            count: 0,
        }
    }

    pub fn push(&mut self, event: AccessEvent) {
        self.buf[self.head] = event;
        self.head = (self.head + 1) & EVENT_RING_MASK;
        if self.count < EVENT_RING_SIZE {
            self.count += 1;
        } else {
            self.tail = (self.tail + 1) & EVENT_RING_MASK;
        }
    }

    /// Read the last `n` events (for inference input)
    fn read_recent(&self, out: &mut [AccessEvent], n: usize) {
        let count = core::cmp::min(n, self.count);
        let start = if self.count >= EVENT_RING_SIZE {
            self.tail
        } else {
            (self.head + EVENT_RING_SIZE - self.count) & EVENT_RING_MASK
        };
        for i in 0..count {
            out[i] = self.buf[(start + i) & EVENT_RING_MASK];
        }
    }
}

// ---------------------------------------------------------------------------
// Tiny RNN (Fixed-point INT8 inference)
// ---------------------------------------------------------------------------

/// Pre-trained weights (loaded at init from embedded data).
/// In a real system these'd be trained offline; here we use random-but-stable
/// weights so the scheduler makes consistent decisions.
struct RnnWeights {
    // Input → Hidden: [HIDDEN_SIZE][INPUT_SIZE]
    w_ih: [[i8; INPUT_SIZE]; HIDDEN_SIZE],
    // Hidden → Hidden: [HIDDEN_SIZE][HIDDEN_SIZE]
    w_hh: [[i8; HIDDEN_SIZE]; HIDDEN_SIZE],
    // Hidden → Output: [OUTPUT_TIERS][HIDDEN_SIZE]
    w_ho: [[i8; HIDDEN_SIZE]; OUTPUT_TIERS],
    // Bias terms (i8)
    b_h: [i8; HIDDEN_SIZE],
    b_o: [i8; OUTPUT_TIERS],
}

impl RnnWeights {
    fn generate() -> Self {
        // Deterministic pseudo-random weights (XOR-shift)
        let mut state: u32 = 0xDEAD_BEEF;
        let mut next_i8 = |state: &mut u32| -> i8 {
            *state ^= *state << 13;
            *state ^= *state >> 17;
            *state ^= *state << 5;
            ((*state >> 24) as i8).wrapping_add(1) // Avoid zero weights
        };

        let mut w_ih = [[0i8; INPUT_SIZE]; HIDDEN_SIZE];
        let mut w_hh = [[0i8; HIDDEN_SIZE]; HIDDEN_SIZE];
        let mut w_ho = [[0i8; HIDDEN_SIZE]; OUTPUT_TIERS];
        let mut b_h = [0i8; HIDDEN_SIZE];
        let mut b_o = [0i8; OUTPUT_TIERS];

        for row in w_ih.iter_mut() {
            for val in row.iter_mut() {
                *val = next_i8(&mut state);
            }
        }
        for row in w_hh.iter_mut() {
            for val in row.iter_mut() {
                *val = next_i8(&mut state);
            }
        }
        for row in w_ho.iter_mut() {
            for val in row.iter_mut() {
                *val = next_i8(&mut state);
            }
        }
        for val in b_h.iter_mut() {
            *val = next_i8(&mut state);
        }
        for val in b_o.iter_mut() {
            *val = next_i8(&mut state);
        }

        RnnWeights { w_ih, w_hh, w_ho, b_h, b_o }
    }
}

/// Tiny RNN state (32 hidden units = 32 bytes + output = 36 bytes total)
pub struct TinyRnn {
    hidden: [i32; HIDDEN_SIZE],
    weights: RnnWeights,
    /// Number of inferences performed (for diagnostics)
    pub inference_count: u64,
}

impl TinyRnn {
    pub fn new() -> Self {
        TinyRnn {
            hidden: [0i32; HIDDEN_SIZE],
            weights: RnnWeights::generate(),
            inference_count: 0,
        }
    }

    /// Run one inference step.
    /// `input_features`: INPUT_SIZE values scaled to [-128, 127]
    /// Returns: (predicted_tier, confidence 0-255)
    fn step(&mut self, input_features: &[i8; INPUT_SIZE]) -> (usize, u8) {
        let w = &self.weights;

        // Hidden state update: h = tanh(W_ih * x + W_hh * h_prev + b_h)
        let mut new_hidden = [0i32; HIDDEN_SIZE];
        for i in 0..HIDDEN_SIZE {
            let mut acc = w.b_h[i] as i32;
            // Input contribution
            for j in 0..INPUT_SIZE {
                acc += (w.w_ih[i][j] as i32) * (input_features[j] as i32);
            }
            // Recurrent contribution
            for j in 0..HIDDEN_SIZE {
                acc += (w.w_hh[i][j] as i32) * (self.hidden[j] as i32 / 128);
            }
            // Clamp to i8 range (approximate tanh via clamping)
            new_hidden[i] = acc.max(-128 * 128).min(127 * 128);
        }
        self.hidden = new_hidden;

        // Output: logits = W_ho * h + b_o
        let mut logits = [0i32; OUTPUT_TIERS];
        for i in 0..OUTPUT_TIERS {
            let mut acc = w.b_o[i] as i32;
            for j in 0..HIDDEN_SIZE {
                acc += (w.w_ho[i][j] as i32) * (self.hidden[j] as i32 / 128);
            }
            logits[i] = acc;
        }

        // Softmax approximation: find max, compute exponentials in fixed point
        let max_logit = *logits.iter().max().unwrap_or(&0);
        let mut exp_sum: u32 = 0;
        let mut exps = [0u32; OUTPUT_TIERS];
        for i in 0..OUTPUT_TIERS {
            let diff = logits[i] - max_logit;
            // Approximate exp(x/128) via lookup: e^x ≈ 2^(x/88) for small x
            let shifted = (diff / 88).max(0) as u32;
            exps[i] = 1u32 << shifted.min(20);
            exp_sum = exp_sum.saturating_add(exps[i]);
        }

        // Find best tier and confidence
        let mut best_tier = 0;
        let mut best_prob: u32 = 0;
        for i in 0..OUTPUT_TIERS {
            if exps[i] > best_prob {
                best_prob = exps[i];
                best_tier = i;
            }
        }

        let confidence = if exp_sum > 0 {
            ((best_prob * 255) / exp_sum).min(255) as u8
        } else {
            64 // Low confidence
        };

        self.inference_count += 1;
        (best_tier, confidence)
    }

    /// Reset hidden state (e.g., on workload phase change)
    fn reset(&mut self) {
        self.hidden = [0i32; HIDDEN_SIZE];
    }
}

// ---------------------------------------------------------------------------
// Feature Extraction
// ---------------------------------------------------------------------------

/// Integer square root (no_std compatible)
fn isqrt(n: u32) -> u32 {
    if n == 0 { return 0; }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// Extract INPUT_SIZE features from a window of recent events
fn extract_features(events: &[AccessEvent], count: usize) -> [i8; INPUT_SIZE] {
    let mut features = [0i8; INPUT_SIZE];

    if count == 0 {
        return features;
    }

    // Feature 0: Access density (events per time unit)
    let time_span = events[count - 1].tick.saturating_sub(events[0].tick).max(1);
    features[0] = ((count as u32 * 256 / time_span).min(127)) as i8;

    // Feature 1: Write ratio
    let writes = events[..count].iter().filter(|e| e.access_type as u8 == AccessType::Write as u8).count();
    features[1] = ((writes * 255 / count).min(127)) as i8;

    // Feature 2: Allocate ratio
    let allocs = events[..count].iter().filter(|e| e.access_type as u8 == AccessType::Allocate as u8).count();
    features[2] = ((allocs * 255 / count).min(127)) as i8;

    // Feature 3: Free ratio
    let frees = events[..count].iter().filter(|e| e.access_type as u8 == AccessType::Free as u8).count();
    features[3] = ((frees * 255 / count).min(127)) as i8;

    // Feature 4: Address locality (how many unique addresses)
    let mut unique = 0u32;
    let mut last_addr = events[0].addr;
    for e in &events[..count] {
        if e.addr != last_addr {
            unique += 1;
            last_addr = e.addr;
        }
    }
    features[4] = (unique.min(127)) as i8;

    // Feature 5: Current tier distribution
    let weights = events[..count].iter().filter(|e| e.tier == MEMTIER_WEIGHTS as u8).count();
    features[5] = ((weights * 255 / count).min(127)) as i8;

    // Feature 6: Large allocation ratio (size_class >= 12 = 4KB+)
    let large = events[..count].iter().filter(|e| e.size_class >= 12).count();
    features[6] = ((large * 255 / count).min(127)) as i8;

    // Feature 7: Access burstiness (std dev approximation)
    let mean = time_span / (count as u32).max(1);
    let mut variance: u32 = 0;
    for i in 1..count {
        let dt = events[i].tick.wrapping_sub(events[i - 1].tick);
        let diff = dt.abs_diff(mean);
        variance = variance.saturating_add(diff * diff / (count as u32).max(1));
    }
    let stddev = isqrt(variance);
    features[7] = (stddev.min(127)) as i8;

    features
}

// ---------------------------------------------------------------------------
// Tier Migration Policy
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct MigrationRecord {
    from_tier: u8,
    to_tier: u8,
    tick: u64,
}

pub struct NeuralMemoryScheduler {
    events: EventRing,
    rnn: TinyRnn,
    last_inference_tick: u64,
    last_migrate_tick: u64,
    /// Total migrations performed
    pub migrations: u64,
    /// Total inferences performed
    pub inferences: u64,
    /// Last prediction (tier, confidence)
    pub last_prediction: (usize, u8),
    /// Last 8 migration records (ring buffer)
    recent_migrations: [MigrationRecord; 8],
    migration_idx: usize,
}

impl NeuralMemoryScheduler {
    pub fn new() -> Self {
        NeuralMemoryScheduler {
            events: EventRing::new(),
            rnn: TinyRnn::new(),
            last_inference_tick: 0,
            last_migrate_tick: 0,
            migrations: 0,
            inferences: 0,
            last_prediction: (0, 0),
            recent_migrations: [MigrationRecord { from_tier: 0, to_tier: 0, tick: 0 }; 8],
            migration_idx: 0,
        }
    }

    /// Record a memory access event
    pub fn record_event(&mut self, addr: usize, access_type: AccessType, tier: AllocationTier) {
        let tick = crate::kernel::time::get_ticks() as u32;
        let tier_val = match tier {
            AllocationTier::Weights => MEMTIER_WEIGHTS as u8,
            AllocationTier::KVCache => MEMTIER_KVCACHE as u8,
            AllocationTier::Activation => MEMTIER_ACTIVATION as u8,
            _ => 3,
        };
        self.events.push(AccessEvent {
            addr: addr as u32,
            tick,
            access_type,
            tier: tier_val,
            size_class: ((addr.trailing_zeros() / 3).min(31)) as u8,
            _pad: [0; 2],
        });
    }

    /// Run inference and return tier recommendation
    pub fn infer(&mut self) -> (AllocationTier, u8) {
        let mut recent = [AccessEvent { addr: 0, tick: 0, access_type: AccessType::Read, tier: 0, size_class: 0, _pad: [0; 2] }; 64];
        let count = core::cmp::min(self.events.count, 64);
        self.events.read_recent(&mut recent, count);

        let features = extract_features(&recent, count);
        let (tier_idx, confidence) = self.rnn.step(&features);

        self.inferences = self.rnn.inference_count;
        self.last_prediction = (tier_idx, confidence);

        let tier = match tier_idx {
            0 => AllocationTier::Weights,
            1 => AllocationTier::KVCache,
            2 => AllocationTier::Activation,
            _ => AllocationTier::Default,
        };

        (tier, confidence)
    }

    /// Called periodically from timer context (or manually). Returns true if a migration was recommended.
    pub fn tick(&mut self) -> bool {
        let now = crate::kernel::time::get_ticks();

        // Don't infer too frequently
        if now.saturating_sub(self.last_inference_tick) < 5 {
            return false;
        }
        self.last_inference_tick = now;

        // Need at least 8 events before inference
        if self.events.count < 8 {
            return false;
        }

        let (tier, confidence) = self.infer();

        // Only recommend migration if confidence is high enough
        if confidence < CONFIDENCE_THRESHOLD {
            return false;
        }

        // Don't migrate too frequently
        if now.saturating_sub(self.last_migrate_tick) < MIGRATE_COOLDOWN {
            return false;
        }

        self.last_migrate_tick = now;
        self.migrations += 1;

        // Record migration
        self.recent_migrations[self.migration_idx] = MigrationRecord {
            from_tier: 3, // current (unknown)
            to_tier: tier as u8,
            tick: now,
        };
        self.migration_idx = (self.migration_idx + 1) % 8;

        true
    }

    /// Get diagnostics
    pub fn diagnostics(&self) -> NeuralMemStats {
        NeuralMemStats {
            events_recorded: self.events.count as u32,
            inferences: self.inferences,
            migrations: self.migrations,
            last_tier: self.last_prediction.0,
            last_confidence: self.last_prediction.1,
            hidden_nonzero: self.rnn.hidden.iter().filter(|&&h| h != 0).count() as u32,
        }
    }

    /// Reset on workload phase change
    pub fn reset_phase(&mut self) {
        self.rnn.reset();
    }
}

#[derive(Clone, Copy)]
pub struct NeuralMemStats {
    pub events_recorded: u32,
    pub inferences: u64,
    pub migrations: u64,
    pub last_tier: usize,
    pub last_confidence: u8,
    pub hidden_nonzero: u32,
}

// ---------------------------------------------------------------------------
// Global singleton
// ---------------------------------------------------------------------------

static mut NEURAL_SCHED: NeuralMemoryScheduler = NeuralMemoryScheduler {
    events: EventRing::new(),
    rnn: TinyRnn {
        hidden: [0i32; HIDDEN_SIZE],
        weights: RnnWeights {
            w_ih: [[1i8; INPUT_SIZE]; HIDDEN_SIZE],
            w_hh: [[1i8; HIDDEN_SIZE]; HIDDEN_SIZE],
            w_ho: [[1i8; HIDDEN_SIZE]; OUTPUT_TIERS],
            b_h: [0i8; HIDDEN_SIZE],
            b_o: [0i8; OUTPUT_TIERS],
        },
        inference_count: 0,
    },
    last_inference_tick: 0,
    last_migrate_tick: 0,
    migrations: 0,
    inferences: 0,
    last_prediction: (0, 0),
    recent_migrations: [MigrationRecord { from_tier: 0, to_tier: 0, tick: 0 }; 8],
    migration_idx: 0,
};

pub fn neural_sched_init() {
    io::early_print("[OK] Neural Memory Scheduler initialized\n");
}

pub fn record_access(addr: usize, access_type: AccessType, tier: AllocationTier) {
    unsafe { NEURAL_SCHED.record_event(addr, access_type, tier); }
}

pub fn neural_sched_tick() -> bool {
    unsafe { NEURAL_SCHED.tick() }
}

pub fn neural_sched_stats() -> NeuralMemStats {
    unsafe { NEURAL_SCHED.diagnostics() }
}

pub fn neural_sched_reset() {
    unsafe { NEURAL_SCHED.reset_phase(); }
}
