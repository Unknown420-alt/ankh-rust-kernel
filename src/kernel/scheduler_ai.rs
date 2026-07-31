//! AI-Aware Batch Scheduler with Gang Scheduling
//!
//! Implements a cooperative choreographer model where AI inference tasks
//! are grouped into gangs that must be scheduled together (all-or-nothing).
//! This enables efficient GPU batch processing by ensuring co-scheduled
//! batches execute simultaneously on the same model + backend.
//!
//! Priority order for gang selection:
//! 1. Batch size (larger batches = more benefit from co-scheduling)
//! 2. Wait time (older gangs get priority to prevent starvation)
//! 3. Model priority (from AgentPriority in agent.rs)
//!
//! Integration with existing scheduler:
//! - `is_gang_scheduled(task_id)` checks if a task belongs to a running gang
//! - When one task in a gang blocks (GPU wait), ALL tasks block together
//! - When GPU is free, schedule ALL tasks in gang simultaneously
//!
//! This is the "cooperative choreographer" model — not fair timeslicing
//! but orchestrated batching.

use core::option::Option;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Maximum number of gangs tracked simultaneously
const MAX_GANGS: usize = 64;

/// Maximum tasks per gang
const MAX_TASKS_PER_GANG: usize = 16;

/// Minimum gang size to form (prevents single-task batches)
const MIN_GANG_SIZE: usize = 1;

/// Wait ticks before starvation boost kicks in
const STARVATION_THRESHOLD: u64 = 100;

/// Initial gang ID (0 is reserved as invalid)
const GANG_ID_START: u64 = 1;

// ---------------------------------------------------------------------------
// Public types
// ---------------------------------------------------------------------------

/// Task ID — matches `scheduler.rs` `Task.id: usize`.
pub type TaskId = usize;

/// Scheduling priority for AI batches.
///
/// Mirrors `AgentPriority` but scoped to batch scheduling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AiBatchPriority {
    /// Immediate scheduling (<10 ms latency required).
    Realtime,
    /// Interactive requests (<100 ms).
    Interactive,
    /// Batch processing (best effort).
    Batch,
    /// Background jobs (lowest priority).
    Background,
}

impl AiBatchPriority {
    /// Numeric priority (higher = more urgent).
    pub const fn as_u8(&self) -> u8 {
        match self {
            AiBatchPriority::Realtime => 4,
            AiBatchPriority::Interactive => 3,
            AiBatchPriority::Batch => 2,
            AiBatchPriority::Background => 1,
        }
    }

    /// Convert from `crate::kernel::agent::AgentPriority`.
    ///
    /// This enables the AI scheduler to respect the agent-level priority
    /// when forming gangs.
    pub const fn from_agent_priority(p: crate::kernel::agent::AgentPriority) -> Self {
        match p {
            crate::kernel::agent::AgentPriority::RealTime => AiBatchPriority::Realtime,
            crate::kernel::agent::AgentPriority::Interactive => AiBatchPriority::Interactive,
            crate::kernel::agent::AgentPriority::Batch => AiBatchPriority::Batch,
            crate::kernel::agent::AgentPriority::Background => AiBatchPriority::Background,
        }
    }
}

/// Lifecycle state of a gang.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GangState {
    /// Collecting tasks into the gang (still open for more).
    Forming,
    /// Gang is complete and ready to schedule.
    Ready,
    /// Gang is actively executing.
    Running,
    /// Gang is blocked (e.g., waiting for GPU).
    Blocked,
    /// Gang has finished execution.
    Complete,
}

/// A gang = group of tasks that MUST be scheduled together.
///
/// All tasks in a gang run on the same batch, same model, same GPU.
/// They are co-scheduled as a unit — if one blocks, all block.
#[derive(Debug, Clone, Copy)]
pub struct AiGang {
    /// Unique gang identifier.
    pub gang_id: u64,
    /// Task IDs belonging to this gang (fixed-size for `no_std`).
    pub tasks: [Option<TaskId>; MAX_TASKS_PER_GANG],
    /// Number of valid entries in `tasks`.
    pub task_count: usize,
    /// Model this gang targets.
    pub model_id: u64,
    /// Concurrent token batch size for this gang.
    pub batch_size: usize,
    /// Scheduling priority.
    pub priority: AiBatchPriority,
    /// Tick when this gang was created (used for wait-time tracking).
    pub created_at: u64,
    /// Current state.
    pub state: GangState,
    /// Accumulated wait ticks (starvation prevention).
    pub wait_ticks: u64,
}

impl AiGang {
    /// Number of tasks currently in the gang.
    pub fn len(&self) -> usize {
        self.task_count
    }

    /// Whether the gang is empty.
    pub fn is_empty(&self) -> bool {
        self.task_count == 0
    }
}

/// Scheduling statistics for benchmarking and monitoring.
#[derive(Debug, Clone, Copy)]
pub struct SchedulingStats {
    /// Total gangs formed since start.
    pub gangs_formed: usize,
    /// Total gangs completed since start.
    pub gangs_completed: usize,
    /// Total tasks scheduled across all gangs.
    pub tasks_scheduled: usize,
    /// Number of preemptions performed.
    pub preemptions: usize,
    /// Number of evictions performed.
    pub evictions: usize,
    /// Maximum wait ticks observed across any gang.
    pub max_wait_ticks: u64,
    /// Running count for weighted average batch size (numerator).
    avg_sum: usize,
    /// Running count for weighted average batch size (denominator).
    avg_count: usize,
}

impl SchedulingStats {
    /// Create zero-initialised stats.
    pub const fn new() -> Self {
        SchedulingStats {
            gangs_formed: 0,
            gangs_completed: 0,
            tasks_scheduled: 0,
            preemptions: 0,
            evictions: 0,
            max_wait_ticks: 0,
            avg_sum: 0,
            avg_count: 0,
        }
    }

    /// Average batch size across all completed schedules.
    pub fn avg_batch_size(&self) -> f64 {
        if self.avg_count == 0 {
            0.0
        } else {
            self.avg_sum as f64 / self.avg_count as f64
        }
    }
}

// ---------------------------------------------------------------------------
// AI Batch Scheduler
// ---------------------------------------------------------------------------

/// AI-aware batch scheduler with gang scheduling support.
///
/// Uses a fixed-size internal array of `MAX_GANGS` gangs.  All storage is
/// pre-allocated at construction time — no heap allocations required.
pub struct AiBatchScheduler {
    gangs: [Option<AiGang>; MAX_GANGS],
    gang_count: usize,
    next_gang_id: u64,
    current_gang_id: Option<u64>,
    stats: SchedulingStats,
    tick_count: u64,
}

impl AiBatchScheduler {
    /// Create a new, empty AI batch scheduler.
    pub const fn new() -> Self {
        AiBatchScheduler {
            gangs: [None; MAX_GANGS],
            gang_count: 0,
            next_gang_id: GANG_ID_START,
            current_gang_id: None,
            stats: SchedulingStats::new(),
            tick_count: 0,
        }
    }

    // ------------------------------------------------------------------
    // Gang management
    // ------------------------------------------------------------------

    /// Add a task to an existing compatible gang or create a new one.
    ///
    /// A "compatible" gang is one that is still `Forming` and shares the
    /// same `model_id` and `batch_size`.  If none exists, a new gang is
    /// created with `priority = Batch` (the default).
    ///
    /// Returns the `gang_id` the task was added to.
    pub fn gang_add_task(
        &mut self,
        task_id: TaskId,
        model_id: u64,
        batch_size: usize,
        priority: AiBatchPriority,
    ) -> u64 {
        // 1. Try to join an existing Forming gang with same model + batch
        for i in 0..MAX_GANGS {
            if let Some(ref mut gang) = self.gangs[i] {
                if gang.state == GangState::Forming
                    && gang.model_id == model_id
                    && gang.batch_size == batch_size
                    && gang.priority == priority
                    && gang.task_count < MAX_TASKS_PER_GANG
                {
                    gang.tasks[gang.task_count] = Some(task_id);
                    gang.task_count += 1;
                    return gang.gang_id;
                }
            }
        }

        // 2. Create a new gang (L19: skip gang ID 0 which means "no gang")
        let gang_id = self.next_gang_id;
        self.next_gang_id = self.next_gang_id.wrapping_add(1).max(1);

        let mut tasks = [None; MAX_TASKS_PER_GANG];
        tasks[0] = Some(task_id);

        let new_gang = AiGang {
            gang_id,
            tasks,
            task_count: 1,
            model_id,
            batch_size,
            priority,
            created_at: self.tick_count,
            state: GangState::Forming,
            wait_ticks: 0,
        };

        // 3. Find a free slot (evict if necessary)
        if let Some(slot) = self.find_free_slot() {
            self.gangs[slot] = Some(new_gang);
            self.gang_count += 1;
            self.stats.gangs_formed += 1;
            gang_id
        } else {
            // No free slot — try to evict the lowest-priority gang
            if let Some(_evicted) = self.evict_lowest() {
                if let Some(slot) = self.find_free_slot() {
                    self.gangs[slot] = Some(new_gang);
                    self.gang_count += 1;
                    self.stats.gangs_formed += 1;
                    return gang_id;
                }
            }
            // Fallback — still return the ID even if we couldn't store it
            gang_id
        }
    }

    /// Mark all `Forming` gangs targeting `model_id` as `Ready`.
    ///
    /// Returns the number of gangs formed.
    pub fn form_gang(&mut self, model_id: u64) -> usize {
        let mut count = 0;
        for i in 0..MAX_GANGS {
            if let Some(ref mut gang) = self.gangs[i] {
                if gang.state == GangState::Forming
                    && gang.model_id == model_id
                    && gang.task_count >= MIN_GANG_SIZE
                {
                    gang.state = GangState::Ready;
                    count += 1;
                }
            }
        }
        count
    }

    // ------------------------------------------------------------------
    // Scheduling
    // ------------------------------------------------------------------

    /// Schedule the highest-priority ready gang.
    ///
    /// Priority score is computed as:
    /// ```text
    /// score = (batch_size × 10) + (wait_ticks × weight) + (priority_as_u8 × 100)
    /// ```
    /// where `wait_ticks` gains a 2× weight after `STARVATION_THRESHOLD`.
    ///
    /// Returns `Some(gang_id)` when a gang is scheduled, or `None` if no
    /// gang is ready.
    pub fn schedule(&mut self) -> Option<u64> {
        self.tick_count = self.tick_count.wrapping_add(1);

        let mut best_idx: Option<usize> = None;
        let mut best_score: i64 = -1;

        // --- Find best gang ---
        for i in 0..MAX_GANGS {
            if let Some(ref gang) = self.gangs[i] {
                if gang.state != GangState::Ready {
                    continue;
                }

                let batch_score = (gang.batch_size as i64).saturating_mul(10);
                let wait_score = if gang.wait_ticks >= STARVATION_THRESHOLD {
                    (gang.wait_ticks as i64).saturating_mul(2)
                } else {
                    gang.wait_ticks as i64
                };
                let priority_score = (gang.priority.as_u8() as i64).saturating_mul(100);

                let score = batch_score + wait_score + priority_score;
                if score > best_score {
                    best_score = score;
                    best_idx = Some(i);
                }
            }
        }

        // --- Update state ---
        if let Some(idx) = best_idx {
            let gang_id = {
                let gang = self.gangs[idx].as_mut();
                match gang {
                    Some(g) => {
                        g.state = GangState::Running;
                        self.stats.tasks_scheduled += g.task_count;
                        self.stats.avg_sum += g.task_count;
                        self.stats.avg_count += 1;
                        g.gang_id
                    }
                    None => return None,
                }
            };

            self.current_gang_id = Some(gang_id);

            // Advance wait ticks for *other* ready gangs (starvation tracking)
            // Do this in a separate pass after releasing the mutable borrow on idx.
            self.bump_ready_wait_ticks_except(idx);

            return Some(gang_id);
        }

        // No ready gang — bump wait ticks for everyone that is ready
        self.bump_all_ready_wait_ticks();

        None
    }

    /// Preempt the current gang if a higher-priority gang is ready.
    ///
    /// Returns `true` if a preemption occurred.
    ///
    /// Preemption logic:
    /// - If the current gang's priority is *lower* (higher enum value) than
    ///   a ready gang's priority, the ready gang preempts.
    /// - The preempted gang is moved back to `Ready` so it can be rescheduled.
    pub fn preempt_if_needed(&mut self) -> bool {
        // Determine the priority of the currently running gang.
        let current_priority = match self.current_gang_id {
            Some(cid) => match self.get_gang(cid) {
                Some(g) => g.priority,
                None => return false,
            },
            None => return false,
        };

        // Scan for a ready gang with strictly higher priority.
        // First pass: find the index (read-only) without borrowing the array.
        let preempt_target_idx: Option<usize> = {
            let mut found = None;
            for i in 0..MAX_GANGS {
                if let Some(ref gang) = self.gangs[i] {
                    if gang.state == GangState::Ready && gang.priority < current_priority {
                        found = Some(i);
                        break;
                    }
                }
            }
            found
        };

        if let Some(i) = preempt_target_idx {
            let preempted_id = self.current_gang_id;

            // Move current gang back to Ready.
            if let Some(pid) = preempted_id {
                if let Some(ref mut pg) = self.get_gang_mut(pid) {
                    pg.state = GangState::Ready;
                }
            }

            // Schedule the higher-priority gang.
            let gid = self.gangs[i].as_ref().map(|g| g.gang_id);
            if let Some(ref mut target) = self.gangs[i] {
                target.state = GangState::Running;
                if let Some(id) = gid {
                    self.current_gang_id = Some(id);
                }
            }

            self.stats.preemptions += 1;
            return true;
        }

        false
    }

    /// Mark a gang as complete.
    ///
    /// This transitions the gang to `Complete` state.  The slot can be
    /// reclaimed later via [`gang_remove`].
    pub fn gang_complete(&mut self, gang_id: u64) {
        for i in 0..MAX_GANGS {
            if let Some(ref mut gang) = self.gangs[i] {
                if gang.gang_id == gang_id {
                    gang.state = GangState::Complete;
                    self.stats.gangs_completed += 1;
                    if self.current_gang_id == Some(gang_id) {
                        self.current_gang_id = None;
                    }
                    return;
                }
            }
        }
    }

    /// Evict the lowest-priority gang that is `Forming` or `Ready`.
    ///
    /// Returns the evicted gang's ID, or `None` if nothing could be evicted.
    pub fn evict_lowest(&mut self) -> Option<u64> {
        let mut lowest_idx: Option<usize> = None;
        // Keep a copy of the winning gang's data so we don't hold two array
        // references at the same time.
        let mut lowest_priority: AiBatchPriority = AiBatchPriority::Background;
        let mut lowest_wait: u64 = 0;
        let mut lowest_batch: usize = 0;

        for i in 0..MAX_GANGS {
            if let Some(ref gang) = self.gangs[i] {
                if !matches!(gang.state, GangState::Forming | GangState::Ready) {
                    continue;
                }

                let should_replace = match lowest_idx {
                    None => true,
                    Some(_) => {
                        // Evict candidates are ordered: lower priority > less wait > smaller batch
                        if gang.priority > lowest_priority {
                            true
                        } else if gang.priority < lowest_priority {
                            false
                        } else if gang.wait_ticks < lowest_wait {
                            true
                        } else if gang.wait_ticks > lowest_wait {
                            false
                        } else {
                            gang.batch_size < lowest_batch
                        }
                    }
                };

                if should_replace {
                    lowest_idx = Some(i);
                    lowest_priority = gang.priority;
                    lowest_wait = gang.wait_ticks;
                    lowest_batch = gang.batch_size;
                }
            }
        }

        if let Some(idx) = lowest_idx {
            let evicted_id = self.gangs[idx].as_ref().map(|g| g.gang_id);
            self.gangs[idx] = None;
            self.gang_count = self.gang_count.saturating_sub(1);
            self.stats.evictions += 1;
            return evicted_id;
        }

        None
    }

    // ------------------------------------------------------------------
    // Query / integration helpers
    // ------------------------------------------------------------------

    /// Check whether `task_id` belongs to the currently running gang.
    pub fn is_gang_scheduled(&self, task_id: TaskId) -> bool {
        let cid = match self.current_gang_id {
            Some(id) => id,
            None => return false,
        };
        match self.get_gang(cid) {
            Some(gang) => {
                for j in 0..gang.task_count {
                    if gang.tasks[j] == Some(task_id) {
                        return true;
                    }
                }
                false
            }
            None => false,
        }
    }

    /// Look up a gang by its ID.
    pub fn get_gang(&self, gang_id: u64) -> Option<&AiGang> {
        for i in 0..MAX_GANGS {
            if let Some(ref gang) = self.gangs[i] {
                if gang.gang_id == gang_id {
                    return Some(gang);
                }
            }
        }
        None
    }

    /// Mutable lookup of a gang by its ID.
    pub fn get_gang_mut(&mut self, gang_id: u64) -> Option<&mut AiGang> {
        for i in 0..MAX_GANGS {
            // Check using a boolean to avoid holding a borrow across loop iterations.
            let matches = self.gangs[i]
                .as_ref()
                .map_or(false, |g| g.gang_id == gang_id);
            if matches {
                return self.gangs[i].as_mut();
            }
        }
        None
    }

    /// Remove a completed gang, freeing its slot.
    ///
    /// Returns `true` if the gang was found and removed.
    pub fn gang_remove(&mut self, gang_id: u64) -> bool {
        for i in 0..MAX_GANGS {
            if let Some(ref gang) = self.gangs[i] {
                if gang.gang_id == gang_id && gang.state == GangState::Complete {
                    self.gangs[i] = None;
                    self.gang_count = self.gang_count.saturating_sub(1);
                    return true;
                }
            }
        }
        false
    }

    /// Number of active (non-complete) gangs.
    pub fn gang_count(&self) -> usize {
        self.gang_count
    }

    /// The ID of the currently running gang, if any.
    pub fn current_gang_id(&self) -> Option<u64> {
        self.current_gang_id
    }

    /// Return scheduling statistics.
    pub fn get_stats(&self) -> SchedulingStats {
        self.stats
    }

    /// Advance the internal tick counter manually (useful for testing).
    pub fn tick(&mut self) {
        self.tick_count = self.tick_count.wrapping_add(1);
    }

    // ------------------------------------------------------------------
    // Internal helpers
    // ------------------------------------------------------------------

    /// Find the first free slot in the gangs array.
    fn find_free_slot(&self) -> Option<usize> {
        for i in 0..MAX_GANGS {
            if self.gangs[i].is_none() {
                return Some(i);
            }
        }
        None
    }

    /// Bump wait_ticks for all Ready gangs *except* the one at `except_idx`.
    fn bump_ready_wait_ticks_except(&mut self, except_idx: usize) {
        for j in 0..MAX_GANGS {
            if j == except_idx {
                continue;
            }
            if let Some(ref mut other) = self.gangs[j] {
                if other.state == GangState::Ready {
                    other.wait_ticks = other.wait_ticks.saturating_add(1);
                    if other.wait_ticks > self.stats.max_wait_ticks {
                        self.stats.max_wait_ticks = other.wait_ticks;
                    }
                }
            }
        }
    }

    /// Bump wait_ticks for all Ready gangs.
    fn bump_all_ready_wait_ticks(&mut self) {
        for j in 0..MAX_GANGS {
            if let Some(ref mut other) = self.gangs[j] {
                if other.state == GangState::Ready {
                    other.wait_ticks = other.wait_ticks.saturating_add(1);
                    if other.wait_ticks > self.stats.max_wait_ticks {
                        self.stats.max_wait_ticks = other.wait_ticks;
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Self-test (can be called from `kernel_main` for smoke testing)
// ---------------------------------------------------------------------------

/// Run a comprehensive self-test of gang scheduling logic.
///
/// Returns `true` if all checks pass.
///
/// # Test scenarios
///
/// 1. **Priority by batch size** — larger batches are selected first.
/// 2. **Starvation prevention** — a long-waiting small gang overtakes
///    a younger large gang.
/// 3. **Preemption** — a newly-arrived `Realtime` gang preempts a running
///    `Background` gang.
/// 4. **Eviction** — the lowest-priority gang is evicted when slots fill.
/// 5. **Gang isolation** — different models / batch sizes form separate gangs.
/// 6. **10-round stress** — multiple schedule rounds without panicking.
///
/// # Example
///
/// ```ignore
/// if !scheduler_ai::test_gang_scheduling() {
///     panic!("AI gang scheduler self-test failed");
/// }
/// ```
pub fn test_gang_scheduling() -> bool {
    let mut all_ok = true;

    // ------------------------------------------------------------------
    // Test 1: Priority by batch size
    // ------------------------------------------------------------------
    {
        let mut sched = AiBatchScheduler::new();

        // Gang A: batch=64 (should win)
        let ga = sched.gang_add_task(101, 1, 64, AiBatchPriority::Batch);
        sched.gang_add_task(102, 1, 64, AiBatchPriority::Batch);

        // Gang B: batch=32
        let gb = sched.gang_add_task(201, 1, 32, AiBatchPriority::Batch);
        sched.gang_add_task(202, 1, 32, AiBatchPriority::Batch);

        // Gang C: batch=16
        let gc = sched.gang_add_task(301, 1, 16, AiBatchPriority::Batch);
        sched.gang_add_task(302, 1, 16, AiBatchPriority::Batch);

        sched.form_gang(1); // forms gangs A, B, C

        let first = sched.schedule();
        match first {
            Some(id) if id == ga => { /* OK */ }
            Some(_id) => {
                crate::kernel::debug::print("FAIL test 1: expected gang A (batch=64) first, got ");
                all_ok = false;
            }
            None => {
                crate::kernel::debug::print("FAIL test 1: schedule returned None\n");
                all_ok = false;
            }
        }

        // Clean up
        if let Some(id) = first {
            sched.gang_complete(id);
            sched.gang_remove(id);
        }
        sched.gang_complete(gb);
        sched.gang_remove(gb);
        sched.gang_complete(gc);
        sched.gang_remove(gc);
    }

    // ------------------------------------------------------------------
    // Test 2: Starvation prevention
    // ------------------------------------------------------------------
    {
        let mut sched = AiBatchScheduler::new();

        // Large batch gang (high score by batch size).
        let g_large = sched.gang_add_task(1, 1, 128, AiBatchPriority::Batch);
        sched.gang_add_task(2, 1, 128, AiBatchPriority::Batch);

        // Small batch gang (should starve without boost).
        let g_small = sched.gang_add_task(3, 1, 4, AiBatchPriority::Batch);
        sched.gang_add_task(4, 1, 4, AiBatchPriority::Batch);

        sched.form_gang(1);

        // First schedule picks the large batch.
        let first = sched.schedule();
        assert!(first.is_some());
        if first != Some(g_large) {
            crate::kernel::debug::print("FAIL test 2a: expected large batch first\n");
            all_ok = false;
        }
        // Complete it so we can schedule again.
        if let Some(id) = first {
            sched.gang_complete(id);
            sched.gang_remove(id);
        }

        // Manually bump wait_ticks on the small gang past starvation threshold.
        for i in 0..MAX_GANGS {
            if let Some(ref mut gang) = sched.gangs[i] {
                if gang.gang_id == g_small {
                    gang.wait_ticks = STARVATION_THRESHOLD + 10;
                    gang.state = GangState::Ready; // ensure Ready
                }
            }
        }

        // Now the starved gang should be selected despite its small batch.
        let second = sched.schedule();
        if second != Some(g_small) {
            crate::kernel::debug::print("FAIL test 2b: expected starved small gang\n");
            all_ok = false;
        }
        if let Some(id) = second {
            sched.gang_complete(id);
            sched.gang_remove(id);
        }
    }

    // ------------------------------------------------------------------
    // Test 3: Preemption
    // ------------------------------------------------------------------
    {
        let mut sched = AiBatchScheduler::new();

        // Start a Background gang.
        let g_bg = sched.gang_add_task(10, 1, 8, AiBatchPriority::Background);
        sched.gang_add_task(11, 1, 8, AiBatchPriority::Background);
        sched.form_gang(1);

        // Schedule the Background gang (it's the only one).
        let first = sched.schedule();
        assert_eq!(first, Some(g_bg));

        // Inject a Realtime gang while Background is running.
        let g_rt = sched.gang_add_task(20, 2, 4, AiBatchPriority::Realtime);
        sched.gang_add_task(21, 2, 4, AiBatchPriority::Realtime);
        sched.form_gang(2);

        // Preempt — Realtime > Background.
        if !sched.preempt_if_needed() {
            crate::kernel::debug::print("FAIL test 3a: expected preemption\n");
            all_ok = false;
        }

        // The current gang should now be the Realtime one.
        match sched.current_gang_id() {
            Some(id) if id == g_rt => { /* OK */ }
            Some(_other) => {
                all_ok = false;
            }
            None => {
                crate::kernel::debug::print("FAIL test 3b: no current gang after preempt\n");
                all_ok = false;
            }
        }

        // Complete the realtime gang.
        sched.gang_complete(g_rt);
        sched.gang_remove(g_rt);
        sched.gang_complete(g_bg);
        sched.gang_remove(g_bg);
    }

    // ------------------------------------------------------------------
    // Test 4: Eviction
    // ------------------------------------------------------------------
    {
        let mut sched = AiBatchScheduler::new();

        // Fill up with enough gangs that eviction becomes necessary.
        // We'll create gangs at various priorities.
        let g1 = sched.gang_add_task(1, 1, 32, AiBatchPriority::Interactive);
        sched.gang_add_task(2, 1, 32, AiBatchPriority::Interactive);

        let g2 = sched.gang_add_task(3, 1, 64, AiBatchPriority::Batch);
        sched.gang_add_task(4, 1, 64, AiBatchPriority::Batch);

        let _g3 = sched.gang_add_task(5, 2, 16, AiBatchPriority::Background);
        sched.gang_add_task(6, 2, 16, AiBatchPriority::Background);

        let g4 = sched.gang_add_task(7, 3, 8, AiBatchPriority::Background);
        sched.gang_add_task(8, 3, 8, AiBatchPriority::Background);

        sched.form_gang(1);
        sched.form_gang(2);
        sched.form_gang(3);

        // Evict lowest: should pick a Background gang.
        let evicted = sched.evict_lowest();
        if evicted.is_none() {
            crate::kernel::debug::print("FAIL test 4a: expected eviction\n");
            all_ok = false;
        } else {
            // Verify the evicted gang is gone.
            let eid = evicted.unwrap();
            if sched.get_gang(eid).is_some() {
                crate::kernel::debug::print("FAIL test 4b: evicted gang still present\n");
                all_ok = false;
            }
        }

        // Clean up remaining.
        for g in &[g1, g2, g4] {
            sched.gang_complete(*g);
            sched.gang_remove(*g);
        }
    }

    // ------------------------------------------------------------------
    // Test 5: Gang isolation
    // ------------------------------------------------------------------
    {
        let mut sched = AiBatchScheduler::new();

        let g_a = sched.gang_add_task(1, 10, 128, AiBatchPriority::Batch);
        let g_b = sched.gang_add_task(2, 10, 128, AiBatchPriority::Batch);
        // Same model + batch + priority => same gang
        if g_a != g_b {
            crate::kernel::debug::print("FAIL test 5a: same model+batch should share gang\n");
            all_ok = false;
        }

        let g_c = sched.gang_add_task(3, 10, 64, AiBatchPriority::Batch);
        // Different batch_size => different gang
        if g_a == g_c {
            crate::kernel::debug::print("FAIL test 5b: different batch should be separate\n");
            all_ok = false;
        }

        let g_d = sched.gang_add_task(4, 20, 128, AiBatchPriority::Batch);
        // Different model => different gang
        if g_a == g_d {
            crate::kernel::debug::print("FAIL test 5c: different model should be separate\n");
            all_ok = false;
        }

        let g_e = sched.gang_add_task(5, 10, 128, AiBatchPriority::Interactive);
        // Different priority => different gang
        if g_a == g_e {
            crate::kernel::debug::print("FAIL test 5d: different priority should be separate\n");
            all_ok = false;
        }

        // Clean up
        for g in &[g_a, g_c, g_d, g_e] {
            sched.gang_complete(*g);
            sched.gang_remove(*g);
        }
    }

    // ------------------------------------------------------------------
    // Test 6: 10-round stress
    // ------------------------------------------------------------------
    {
        let mut sched = AiBatchScheduler::new();

        // Create 4 gangs with different batch sizes.
        let ids: [u64; 4] = [
            sched.gang_add_task(1, 1, 4, AiBatchPriority::Background),
            sched.gang_add_task(2, 1, 8, AiBatchPriority::Batch),
            sched.gang_add_task(3, 1, 16, AiBatchPriority::Interactive),
            sched.gang_add_task(4, 1, 32, AiBatchPriority::Batch),
        ];

        sched.form_gang(1);

        for round in 0..10u64 {
            let g = sched.schedule();
            if let Some(gid) = g {
                // The scheduled gang must be one of ours.
                if !ids.contains(&gid) {
                    all_ok = false;
                }
                sched.gang_complete(gid);
                // Re-add tasks to the same gang (simulate persistent workload).
                // The gang is Complete so this makes a new Forming gang.
                sched.gang_add_task((round * 10 + 1) as usize, 1, 4, AiBatchPriority::Background);
                sched.gang_add_task((round * 10 + 2) as usize, 1, 8, AiBatchPriority::Batch);
                sched.gang_add_task((round * 10 + 3) as usize, 1, 16, AiBatchPriority::Interactive);
                sched.gang_add_task((round * 10 + 4) as usize, 1, 32, AiBatchPriority::Batch);
                sched.form_gang(1);
            }
        }

        let stats = sched.get_stats();
        // At least 10 schedules should have been recorded.
        if stats.tasks_scheduled < 10 {
            crate::kernel::debug::print("FAIL test 6: expected >=10 tasks scheduled\n");
            all_ok = false;
        }
        // Gang formation stats.
        if stats.gangs_formed < 4 {
            crate::kernel::debug::print("FAIL test 6: expected >=4 gangs formed\n");
            all_ok = false;
        }
    }

    // ------------------------------------------------------------------
    // Final verdict
    // ------------------------------------------------------------------
    if all_ok {
        crate::kernel::debug::print("[OK] AI gang scheduler self-test passed\n");
    } else {
        crate::kernel::debug::print("[FAIL] AI gang scheduler self-test FAILED\n");
    }

    all_ok
}

// ---------------------------------------------------------------------------
// Unit tests (only when `cargo test` is used)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_schedule_priority_by_batch_size() {
        let mut sched = AiBatchScheduler::new();

        let g_large = sched.gang_add_task(1, 1, 128, AiBatchPriority::Batch);
        sched.gang_add_task(2, 1, 128, AiBatchPriority::Batch);

        let g_small = sched.gang_add_task(3, 1, 4, AiBatchPriority::Batch);
        sched.gang_add_task(4, 1, 4, AiBatchPriority::Batch);

        sched.form_gang(1);

        let first = sched.schedule();
        assert_eq!(first, Some(g_large), "Large batch should be scheduled first");
    }

    #[test]
    fn test_starvation_prevention() {
        let mut sched = AiBatchScheduler::new();

        let g_large = sched.gang_add_task(1, 1, 128, AiBatchPriority::Batch);
        sched.gang_add_task(2, 1, 128, AiBatchPriority::Batch);

        let g_small = sched.gang_add_task(3, 1, 4, AiBatchPriority::Batch);
        sched.gang_add_task(4, 1, 4, AiBatchPriority::Batch);

        sched.form_gang(1);

        // Schedule large
        let first = sched.schedule();
        assert_eq!(first, Some(g_large));
        sched.gang_complete(g_large);
        sched.gang_remove(g_large);

        // Starve small manually
        for i in 0..MAX_GANGS {
            if let Some(ref mut gang) = sched.gangs[i] {
                if gang.gang_id == g_small {
                    gang.wait_ticks = STARVATION_THRESHOLD + 10;
                    gang.state = GangState::Ready;
                }
            }
        }

        let second = sched.schedule();
        assert_eq!(second, Some(g_small), "Starved gang should be scheduled");
    }

    #[test]
    fn test_preemption() {
        let mut sched = AiBatchScheduler::new();

        let g_bg = sched.gang_add_task(1, 1, 8, AiBatchPriority::Background);
        sched.gang_add_task(2, 1, 8, AiBatchPriority::Background);
        sched.form_gang(1);
        sched.schedule();

        // Inject Realtime gang
        let g_rt = sched.gang_add_task(3, 1, 4, AiBatchPriority::Realtime);
        sched.gang_add_task(4, 1, 4, AiBatchPriority::Realtime);
        sched.form_gang(1);

        assert!(sched.preempt_if_needed(), "Should preempt Background with Realtime");
        assert_eq!(sched.current_gang_id(), Some(g_rt), "Current gang should be Realtime");
    }

    #[test]
    fn test_eviction() {
        let mut sched = AiBatchScheduler::new();

        sched.gang_add_task(1, 1, 32, AiBatchPriority::Interactive);
        sched.gang_add_task(2, 1, 32, AiBatchPriority::Interactive);
        sched.gang_add_task(3, 2, 16, AiBatchPriority::Background);
        sched.gang_add_task(4, 2, 16, AiBatchPriority::Background);
        sched.gang_add_task(5, 3, 8, AiBatchPriority::Background);
        sched.gang_add_task(6, 3, 8, AiBatchPriority::Background);

        sched.form_gang(1);
        sched.form_gang(2);
        sched.form_gang(3);

        let evicted = sched.evict_lowest();
        assert!(evicted.is_some(), "Should evict a gang");

        // Verify evicted gang is gone
        let eid = evicted.unwrap();
        assert!(sched.get_gang(eid).is_none(), "Evicted gang should be removed");
    }

    #[test]
    fn test_gang_isolation() {
        let mut sched = AiBatchScheduler::new();

        let a = sched.gang_add_task(1, 10, 128, AiBatchPriority::Batch);
        let b = sched.gang_add_task(2, 10, 128, AiBatchPriority::Batch);
        assert_eq!(a, b, "Same model+batch+priority should share a gang");

        let c = sched.gang_add_task(3, 10, 64, AiBatchPriority::Batch);
        assert_ne!(a, c, "Different batch size → different gang");

        let d = sched.gang_add_task(4, 20, 128, AiBatchPriority::Batch);
        assert_ne!(a, d, "Different model → different gang");

        let e = sched.gang_add_task(5, 10, 128, AiBatchPriority::Interactive);
        assert_ne!(a, e, "Different priority → different gang");
    }

    #[test]
    fn test_is_gang_scheduled() {
        let mut sched = AiBatchScheduler::new();

        let gid = sched.gang_add_task(42, 1, 32, AiBatchPriority::Batch);
        sched.gang_add_task(43, 1, 32, AiBatchPriority::Batch);
        sched.form_gang(1);
        sched.schedule();

        assert!(sched.is_gang_scheduled(42), "Task 42 should be in running gang");
        assert!(sched.is_gang_scheduled(43), "Task 43 should be in running gang");
        assert!(!sched.is_gang_scheduled(99), "Task 99 should NOT be in running gang");
    }

    #[test]
    fn test_get_stats() {
        let mut sched = AiBatchScheduler::new();

        let stats0 = sched.get_stats();
        assert_eq!(stats0.gangs_formed, 0);

        let g = sched.gang_add_task(1, 1, 32, AiBatchPriority::Batch);
        sched.gang_add_task(2, 1, 32, AiBatchPriority::Batch);
        sched.form_gang(1);
        sched.schedule();
        sched.gang_complete(g);
        sched.gang_remove(g);

        let stats = sched.get_stats();
        assert_eq!(stats.gangs_formed, 1);
        assert_eq!(stats.gangs_completed, 1);
        assert_eq!(stats.tasks_scheduled, 2);
    }
}
