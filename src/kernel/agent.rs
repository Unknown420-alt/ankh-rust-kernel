//! AI Agent Management for ANKH Kernel
//!
//! This module provides the core agent abstraction for the AI-native kernel.
//! Agents are the fundamental primitive - each AI agent gets its own identity,
//! state tracking, cost budgeting, and resource limits.

use core::option::Option;

/// Maximum number of concurrent agents
const MAX_AGENTS: usize = 256;

/// Maximum number of models an agent can access
const MAX_MODEL_ACCESS: usize = 16;

/// Maximum number of streams an agent can own
const MAX_STREAMS: usize = 32;

/// Agent ID - unique identifier for each AI agent
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AgentId(pub u64);

impl AgentId {
    /// Create a new AgentId
    pub const fn new(id: u64) -> Self {
        AgentId(id)
    }

    /// Get the raw ID value
    pub const fn as_u64(&self) -> u64 {
        self.0
    }

    /// Check if this is the null/invalid ID
    pub const fn is_null(&self) -> bool {
        self.0 == 0
    }
}

/// Agent state machine
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentState {
    /// Agent is idle, waiting for work
    Idle,
    /// Agent is actively running inference
    Inference,
    /// Agent is streaming tokens to a sink
    Streaming,
    /// Agent is blocked (waiting for I/O, memory, etc.)
    Blocked,
    /// Agent has been terminated
    Terminated,
}

impl AgentState {
    /// Check if the agent is actively doing work
    pub const fn is_active(&self) -> bool {
        matches!(self, AgentState::Inference | AgentState::Streaming)
    }

    /// Check if the agent can be scheduled
    pub const fn is_schedulable(&self) -> bool {
        matches!(
            self,
            AgentState::Idle | AgentState::Inference | AgentState::Streaming
        )
    }
}

/// Agent priority levels for scheduling
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AgentPriority {
    /// Real-time priority - voice, real-time translation (<10ms latency)
    RealTime,
    /// Interactive priority - chat, code generation (<100ms latency)
    Interactive,
    /// Batch priority - bulk processing, can be deferred
    Batch,
    /// Background priority - training, fine-tuning, lowest priority
    Background,
}

impl AgentPriority {
    /// Get numeric priority value (higher = more urgent)
    pub const fn as_u8(&self) -> u8 {
        match self {
            AgentPriority::RealTime => 4,
            AgentPriority::Interactive => 3,
            AgentPriority::Batch => 2,
            AgentPriority::Background => 1,
        }
    }
}

/// Cost budget for an agent - enforces resource limits
#[derive(Debug, Clone, Copy)]
pub struct CostBudget {
    /// Maximum tokens this agent can consume
    pub max_tokens: u64,
    /// Maximum GPU milliseconds this agent can use
    pub max_gpu_ms: u64,
    /// Maximum memory this agent can allocate (bytes)
    pub max_memory: usize,
}

impl CostBudget {
    /// Create a new cost budget
    pub const fn new(max_tokens: u64, max_gpu_ms: u64, max_memory: usize) -> Self {
        CostBudget {
            max_tokens,
            max_gpu_ms,
            max_memory,
        }
    }

    /// Create an unlimited budget (for kernel agents)
    pub const fn unlimited() -> Self {
        CostBudget {
            max_tokens: u64::MAX,
            max_gpu_ms: u64::MAX,
            max_memory: usize::MAX,
        }
    }

    /// Check if budget is exceeded
    pub fn is_exceeded(&self, tokens_used: u64, gpu_ms_used: u64, memory_used: usize) -> bool {
        tokens_used >= self.max_tokens
            || gpu_ms_used >= self.max_gpu_ms
            || memory_used >= self.max_memory
    }

    /// Get remaining token budget
    pub fn remaining_tokens(&self, tokens_used: u64) -> u64 {
        self.max_tokens.saturating_sub(tokens_used)
    }

    /// Get remaining GPU time budget
    pub fn remaining_gpu_ms(&self, gpu_ms_used: u64) -> u64 {
        self.max_gpu_ms.saturating_sub(gpu_ms_used)
    }

    /// Get remaining memory budget
    pub fn remaining_memory(&self, memory_used: usize) -> usize {
        self.max_memory.saturating_sub(memory_used)
    }
}

/// Agent structure - represents a single AI agent instance
pub struct Agent {
    /// Unique agent identifier
    pub id: AgentId,
    /// Parent agent (if this agent was spawned by another)
    pub parent: Option<AgentId>,
    /// Current agent state
    pub state: AgentState,
    /// Scheduling priority
    pub priority: AgentPriority,
    /// Cost budget limits
    pub budget: CostBudget,
    /// Tokens consumed by this agent
    pub tokens_used: u64,
    /// GPU milliseconds consumed by this agent
    pub gpu_ms_used: u64,
    /// Memory consumed by this agent (bytes)
    pub memory_used: usize,
    /// Model IDs this agent can access
    pub model_access: [Option<u64>; MAX_MODEL_ACCESS],
    /// Stream IDs this agent owns
    pub streams: [Option<u64>; MAX_STREAMS],
    /// Number of valid entries in model_access
    pub model_count: usize,
    /// Number of valid entries in streams
    pub stream_count: usize,
    /// Creation timestamp (scheduler ticks)
    pub created_at: u64,
}

impl Agent {
    /// Create a new agent
    pub fn new(
        id: AgentId,
        parent: Option<AgentId>,
        priority: AgentPriority,
        budget: CostBudget,
        created_at: u64,
    ) -> Self {
        Agent {
            id,
            parent,
            state: AgentState::Idle,
            priority,
            budget,
            tokens_used: 0,
            gpu_ms_used: 0,
            memory_used: 0,
            model_access: [None; MAX_MODEL_ACCESS],
            streams: [None; MAX_STREAMS],
            model_count: 0,
            stream_count: 0,
            created_at,
        }
    }

    /// Add a model to the agent's access list
    pub fn add_model(&mut self, model_id: u64) -> bool {
        if self.model_count >= MAX_MODEL_ACCESS {
            return false;
        }
        // Check if model already exists
        for i in 0..self.model_count {
            if self.model_access[i] == Some(model_id) {
                return false;
            }
        }
        self.model_access[self.model_count] = Some(model_id);
        self.model_count += 1;
        true
    }

    /// Remove a model from the agent's access list
    pub fn remove_model(&mut self, model_id: u64) -> bool {
        for i in 0..self.model_count {
            if self.model_access[i] == Some(model_id) {
                // Shift remaining entries left
                for j in i..self.model_count - 1 {
                    self.model_access[j] = self.model_access[j + 1];
                }
                self.model_access[self.model_count - 1] = None;
                self.model_count -= 1;
                return true;
            }
        }
        false
    }

    /// Check if agent has access to a model
    pub fn has_model_access(&self, model_id: u64) -> bool {
        for i in 0..self.model_count {
            if self.model_access[i] == Some(model_id) {
                return true;
            }
        }
        false
    }

    /// Add a stream to the agent's ownership
    pub fn add_stream(&mut self, stream_id: u64) -> bool {
        if self.stream_count >= MAX_STREAMS {
            return false;
        }
        self.streams[self.stream_count] = Some(stream_id);
        self.stream_count += 1;
        true
    }

    /// Remove a stream from the agent's ownership
    pub fn remove_stream(&mut self, stream_id: u64) -> bool {
        for i in 0..self.stream_count {
            if self.streams[i] == Some(stream_id) {
                for j in i..self.stream_count - 1 {
                    self.streams[j] = self.streams[j + 1];
                }
                self.streams[self.stream_count - 1] = None;
                self.stream_count -= 1;
                return true;
            }
        }
        false
    }

    /// Check if agent owns a stream
    pub fn owns_stream(&self, stream_id: u64) -> bool {
        for i in 0..self.stream_count {
            if self.streams[i] == Some(stream_id) {
                return true;
            }
        }
        false
    }

    /// Record token usage
    pub fn record_tokens(&mut self, count: u64) {
        self.tokens_used += count;
    }

    /// Record GPU usage
    pub fn record_gpu_ms(&mut self, ms: u64) {
        self.gpu_ms_used += ms;
    }

    /// Record memory usage
    pub fn record_memory(&mut self, bytes: usize) {
        self.memory_used += bytes;
    }

    /// Check if agent has exceeded its budget
    pub fn budget_exceeded(&self) -> bool {
        self.budget
            .is_exceeded(self.tokens_used, self.gpu_ms_used, self.memory_used)
    }

    /// Get budget utilization as a percentage (0-100)
    pub fn budget_utilization_pct(&self) -> (u8, u8, u8) {
        let tokens_pct = if self.budget.max_tokens == 0 {
            0
        } else {
            ((self.tokens_used * 100) / self.budget.max_tokens).min(100) as u8
        };
        let gpu_pct = if self.budget.max_gpu_ms == 0 {
            0
        } else {
            ((self.gpu_ms_used * 100) / self.budget.max_gpu_ms).min(100) as u8
        };
        let mem_pct = if self.budget.max_memory == 0 {
            0
        } else {
            ((self.memory_used as u64 * 100) / self.budget.max_memory as u64).min(100) as u8
        };
        (tokens_pct, gpu_pct, mem_pct)
    }
}

/// Agent table - manages all agents in the system
pub struct AgentTable {
    /// Fixed-size array of agents
    agents: [Option<Agent>; MAX_AGENTS],
    /// Next ID to assign
    next_id: u64,
    /// Number of active agents
    active_count: usize,
    /// Current scheduler tick
    tick_count: u64,
}

impl AgentTable {
    /// Create a new agent table
    pub const fn new() -> Self {
        AgentTable {
            agents: [const { None }; MAX_AGENTS],
            next_id: 1,
            active_count: 0,
            tick_count: 0,
        }
    }

    /// Create a new agent
    pub fn create(
        &mut self,
        parent: Option<AgentId>,
        priority: AgentPriority,
        budget: CostBudget,
    ) -> Option<AgentId> {
        // Find an empty slot
        let slot = self.find_empty_slot()?;

        let id = AgentId(self.next_id);
        self.next_id += 1;

        self.agents[slot] = Some(Agent::new(id, parent, priority, budget, self.tick_count));
        self.active_count += 1;

        Some(id)
    }

    /// Destroy an agent
    pub fn destroy(&mut self, id: AgentId) -> bool {
        for i in 0..MAX_AGENTS {
            if let Some(ref agent) = self.agents[i] {
                if agent.id == id {
                    // Mark as terminated
                    if let Some(ref mut agent) = self.agents[i] {
                        agent.state = AgentState::Terminated;
                    }
                    // Remove from table
                    self.agents[i] = None;
                    self.active_count -= 1;
                    return true;
                }
            }
        }
        false
    }

    /// Get a reference to an agent
    pub fn get(&self, id: AgentId) -> Option<&Agent> {
        for agent in self.agents.iter() {
            if let Some(ref agent) = agent {
                if agent.id == id {
                    return Some(agent);
                }
            }
        }
        None
    }

    /// Get a mutable reference to an agent
    pub fn get_mut(&mut self, id: AgentId) -> Option<&mut Agent> {
        for agent in self.agents.iter_mut() {
            if let Some(ref mut agent) = agent {
                if agent.id == id {
                    return Some(agent);
                }
            }
        }
        None
    }

    /// Called every scheduler tick to update agent states
    pub fn tick(&mut self) {
        self.tick_count += 1;

        // Update all active agents
        for agent in self.agents.iter_mut() {
            if let Some(ref mut agent) = agent {
                // Check budget limits
                if agent.budget_exceeded() {
                    agent.state = AgentState::Blocked;
                }

                // Auto-transition from Inference to Idle if no tokens used recently
                // (This is a simplification - real implementation would track activity)
                if agent.state == AgentState::Inference && agent.tokens_used == 0 {
                    agent.state = AgentState::Idle;
                }
            }
        }
    }

    /// Get the number of active agents
    pub fn active_count(&self) -> usize {
        self.active_count
    }

    /// Get the current tick count
    pub fn tick_count(&self) -> u64 {
        self.tick_count
    }

    /// Find the highest priority active agent
    pub fn get_highest_priority_agent(&self) -> Option<&Agent> {
        let mut best: Option<&Agent> = None;

        for agent in self.agents.iter() {
            if let Some(ref agent) = agent {
                if agent.state.is_schedulable() {
                    if let Some(current_best) = best {
                        if agent.priority > current_best.priority {
                            best = Some(agent);
                        }
                    } else {
                        best = Some(agent);
                    }
                }
            }
        }

        best
    }

    /// Get all agents with a specific state
    pub fn agents_by_state(&self, state: AgentState) -> impl Iterator<Item = &Agent> {
        self.agents.iter().filter_map(move |agent| {
            agent.as_ref().filter(|a| a.state == state)
        })
    }

    /// Get all agents
    pub fn iter(&self) -> impl Iterator<Item = &Agent> {
        self.agents.iter().filter_map(|agent| agent.as_ref())
    }

    /// Find an empty slot in the agent table
    fn find_empty_slot(&self) -> Option<usize> {
        for i in 0..MAX_AGENTS {
            if self.agents[i].is_none() {
                return Some(i);
            }
        }
        None
    }
}

/// Global agent table - static initialization
pub static mut AGENT_TABLE: AgentTable = AgentTable::new();

/// Initialize the agent system
pub fn init() {
    use crate::kernel::io::early_print;
    early_print("[OK] Agent system initialized\n");
    early_print("    Max agents: 256\n");
    early_print("    Max models per agent: 16\n");
    early_print("    Max streams per agent: 32\n");
}

/// Create a new agent (safe wrapper)
pub fn create_agent(
    parent: Option<AgentId>,
    priority: AgentPriority,
    budget: CostBudget,
) -> Option<AgentId> {
    unsafe { AGENT_TABLE.create(parent, priority, budget) }
}

/// Destroy an agent (safe wrapper)
pub fn destroy_agent(id: AgentId) -> bool {
    unsafe { AGENT_TABLE.destroy(id) }
}

/// Get an agent by ID (safe wrapper)
pub fn get_agent(id: AgentId) -> Option<&'static Agent> {
    unsafe { AGENT_TABLE.get(id) }
}

/// Get a mutable agent by ID (safe wrapper)
pub fn get_agent_mut(id: AgentId) -> Option<&'static mut Agent> {
    unsafe { AGENT_TABLE.get_mut(id) }
}

/// Agent system tick (called by scheduler)
pub fn agent_tick() {
    unsafe {
        AGENT_TABLE.tick();
    }
}

// ============================================================================
// Built-in Agent Registry
// ============================================================================

/// Agent type classification - defines the role and specialization of an agent
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentType {
    /// Writes and modifies code
    Coder,
    /// Reviews code for correctness and quality
    Reviewer,
    /// Designs system architecture
    Architect,
    /// Debugs and fixes issues
    Debugger,
    /// Researches solutions and gathers information
    Researcher,
    /// Manages builds, deployments, and infrastructure
    DevOps,
    /// Writes documentation
    Docs,
    /// Custom/user-defined agent
    Custom,
}

/// A builtin agent template - static configuration for common agent roles
#[derive(Debug, Clone, Copy)]
pub struct BuiltinAgent {
    /// The agent type this template represents
    pub agent_type: AgentType,
    /// Human-readable name for this agent
    pub name: &'static str,
    /// System prompt / instructions for this agent
    pub instructions: &'static str,
    /// Default scheduling priority
    pub default_priority: AgentPriority,
    /// Default resource budget
    pub default_budget: CostBudget,
}

// ---------------------------------------------------------------------------
// Agent instruction constants - system prompts for each agent type
// ---------------------------------------------------------------------------

/// Instructions for the Coder agent
pub const CODER_INSTRUCTIONS: &str =
    "Write, modify, and optimize code across the codebase. Follow project conventions \
     and best practices. Generate clean, efficient, well-documented code.";

/// Instructions for the Reviewer agent
pub const REVIEWER_INSTRUCTIONS: &str =
    "Review code for correctness, security, performance, and style. \
     Identify bugs, anti-patterns, and improvement opportunities.";

/// Instructions for the Architect agent
pub const ARCHITECT_INSTRUCTIONS: &str =
    "Design and document system architecture. Define module boundaries, \
     interfaces, data flow, and component relationships.";

/// Instructions for the Debugger agent
pub const DEBUGGER_INSTRUCTIONS: &str =
    "Diagnose and fix runtime issues, crashes, and logic errors. \
     Trace execution, analyze state, and implement targeted fixes.";

/// Instructions for the Researcher agent
pub const RESEARCHER_INSTRUCTIONS: &str =
    "Investigate problems, explore solutions, and gather information. \
     Analyze trade-offs and recommend approaches backed by evidence.";

/// Instructions for the DevOps agent
pub const DEVOPS_INSTRUCTIONS: &str =
    "Manage builds, deployments, infrastructure, and CI/CD pipelines. \
     Ensure system reliability, observability, and operational excellence.";

/// Instructions for the Docs agent
pub const DOCS_INSTRUCTIONS: &str =
    "Write clear, comprehensive documentation. Cover APIs, usage patterns, \
     architecture decisions, and onboarding guides.";

/// Instructions for the Custom agent
pub const CUSTOM_INSTRUCTIONS: &str =
    "Adapt to any task based on user instructions. Flexible general-purpose \
     agent with no predefined specialization.";

// ---------------------------------------------------------------------------
// Built-in agent registry - static table of all standard agent types
// ---------------------------------------------------------------------------

/// Static registry of all builtin agent configurations
pub static BUILTIN_AGENTS: [BuiltinAgent; 8] = [
    BuiltinAgent {
        agent_type: AgentType::Coder,
        name: "coder",
        instructions: CODER_INSTRUCTIONS,
        default_priority: AgentPriority::Interactive,
        default_budget: CostBudget::new(100_000, 30_000, 256 * 1024 * 1024),
    },
    BuiltinAgent {
        agent_type: AgentType::Reviewer,
        name: "reviewer",
        instructions: REVIEWER_INSTRUCTIONS,
        default_priority: AgentPriority::Interactive,
        default_budget: CostBudget::new(50_000, 15_000, 128 * 1024 * 1024),
    },
    BuiltinAgent {
        agent_type: AgentType::Architect,
        name: "architect",
        instructions: ARCHITECT_INSTRUCTIONS,
        default_priority: AgentPriority::Interactive,
        default_budget: CostBudget::new(50_000, 20_000, 128 * 1024 * 1024),
    },
    BuiltinAgent {
        agent_type: AgentType::Debugger,
        name: "debugger",
        instructions: DEBUGGER_INSTRUCTIONS,
        default_priority: AgentPriority::Interactive,
        default_budget: CostBudget::new(100_000, 30_000, 128 * 1024 * 1024),
    },
    BuiltinAgent {
        agent_type: AgentType::Researcher,
        name: "researcher",
        instructions: RESEARCHER_INSTRUCTIONS,
        default_priority: AgentPriority::Batch,
        default_budget: CostBudget::new(200_000, 60_000, 256 * 1024 * 1024),
    },
    BuiltinAgent {
        agent_type: AgentType::DevOps,
        name: "devops",
        instructions: DEVOPS_INSTRUCTIONS,
        default_priority: AgentPriority::Batch,
        default_budget: CostBudget::new(50_000, 30_000, 128 * 1024 * 1024),
    },
    BuiltinAgent {
        agent_type: AgentType::Docs,
        name: "docs",
        instructions: DOCS_INSTRUCTIONS,
        default_priority: AgentPriority::Batch,
        default_budget: CostBudget::new(50_000, 15_000, 64 * 1024 * 1024),
    },
    BuiltinAgent {
        agent_type: AgentType::Custom,
        name: "custom",
        instructions: CUSTOM_INSTRUCTIONS,
        default_priority: AgentPriority::Interactive,
        default_budget: CostBudget::unlimited(),
    },
];

/// Look up a builtin agent configuration by type
pub fn get_builtin_agent(agent_type: AgentType) -> Option<&'static BuiltinAgent> {
    for agent in BUILTIN_AGENTS.iter() {
        if agent.agent_type == agent_type {
            return Some(agent);
        }
    }
    None
}

/// Get a reference to the full builtin agent registry
pub fn list_builtin_agents() -> &'static [BuiltinAgent] {
    &BUILTIN_AGENTS
}

impl Agent {
    /// Create a new Agent from a builtin agent type template.
    ///
    /// Automatically populates priority and budget from the builtin
    /// configuration, with no parent and no initial model/stream access.
    pub fn from_builtin(id: AgentId, agent_type: AgentType, created_at: u64) -> Self {
        match get_builtin_agent(agent_type) {
            Some(builtin) => Agent::new(
                id,
                None,
                builtin.default_priority,
                builtin.default_budget,
                created_at,
            ),
            None => Agent::new(
                id,
                None,
                AgentPriority::Background,
                CostBudget::unlimited(),
                created_at,
            ),
        }
    }
}

// ============================================================================
// Subagent System - Agent-to-Agent Communication
// ============================================================================

/// Maximum number of child subagents per parent agent
const MAX_SUBAGENTS_PER_PARENT: usize = 16;

/// Inter-agent message types for subagent communication
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentMsgType {
    /// Parent assigns a task to a subagent
    TaskAssigned,
    /// Subagent returns a result to the parent
    ResultReturned,
    /// Progress / status update from a subagent
    StatusUpdate,
    /// Parent cancels a running subagent
    Cancellation,
    /// GPU / memory resource usage report
    ResourceReport,
}

/// A message sent between agents for inter-agent communication.
///
/// Carries a fixed-size payload to avoid dynamic allocation.
#[derive(Debug, Clone, Copy)]
pub struct InterAgentMessage {
    pub from_id: AgentId,
    pub to_id: AgentId,
    pub msg_type: AgentMsgType,
    pub payload: [u8; 256],
    pub payload_len: u16,
    pub timestamp: u64,
}

/// Per-agent message queue implemented as a fixed-size 8-slot FIFO.
#[derive(Debug, Clone, Copy)]
pub struct AgentMailbox {
    pub messages: [Option<InterAgentMessage>; 8],
    pub count: u8,
    pub head: u8,
    pub tail: u8,
}

impl AgentMailbox {
    /// Create a new empty mailbox
    pub const fn new() -> Self {
        AgentMailbox {
            messages: [None; 8],
            count: 0,
            head: 0,
            tail: 0,
        }
    }

    /// Push a message into the mailbox.
    /// Returns `false` if the mailbox is full.
    pub fn push(&mut self, msg: InterAgentMessage) -> bool {
        if (self.count as usize) >= 8 {
            return false;
        }
        self.messages[self.tail as usize] = Some(msg);
        self.tail = (self.tail + 1) & 7;
        self.count += 1;
        true
    }

    /// Pop the oldest message from the mailbox (FIFO order).
    /// Returns `None` if the mailbox is empty.
    pub fn pop(&mut self) -> Option<InterAgentMessage> {
        if self.count == 0 {
            return None;
        }
        let msg = self.messages[self.head as usize].take();
        self.head = (self.head + 1) & 7;
        self.count -= 1;
        msg
    }

    /// Peek at the oldest message without removing it.
    pub fn peek(&self) -> Option<&InterAgentMessage> {
        if self.count == 0 {
            return None;
        }
        self.messages[self.head as usize].as_ref()
    }
}

/// Result returned by a subagent after completing a task.
#[derive(Debug, Clone, Copy)]
pub struct SubagentResult {
    pub success: bool,
    pub output: [u8; 512],
    pub output_len: u16,
    pub error_code: u32,
    pub exit_reason: [u8; 128],
}

impl SubagentResult {
    /// Create a new empty SubagentResult (all fields zeroed)
    pub const fn new() -> Self {
        SubagentResult {
            success: false,
            output: [0u8; 512],
            output_len: 0,
            error_code: 0,
            exit_reason: [0u8; 128],
        }
    }
}

/// Errors that can occur during agent operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentError {
    /// No available slot in the agent table
    NoSlot,
    /// Target agent's message mailbox is full
    MailboxFull,
    /// The requested agent was not found
    AgentNotFound,
    /// The operation timed out
    Timeout,
    /// The agent is already in Terminated state
    AlreadyTerminated,
}

// ---------------------------------------------------------------------------
// Global mailbox storage
// ---------------------------------------------------------------------------

/// Static storage for agent mailboxes.
///
/// Indexed by `(agent_id.0 as usize) % MAX_AGENTS` to give each agent a
/// dedicated message queue without dynamic allocation.
pub static mut AGENT_MAILBOXES: [AgentMailbox; MAX_AGENTS] =
    [const { AgentMailbox::new() }; MAX_AGENTS];

/// Map an AgentId to its mailbox index
fn mailbox_index(id: AgentId) -> usize {
    (id.0 as usize) % MAX_AGENTS
}

/// Count the number of active (non-terminated) child agents for a given parent
fn count_children(parent_id: AgentId) -> usize {
    unsafe {
        let mut count = 0usize;
        for i in 0..MAX_AGENTS {
            if let Some(ref agent) = AGENT_TABLE.agents[i] {
                if agent.parent == Some(parent_id) && agent.state != AgentState::Terminated {
                    count += 1;
                }
            }
        }
        count
    }
}

// ---------------------------------------------------------------------------
// Public subagent API
// ---------------------------------------------------------------------------

/// Spawn a new subagent of the given type, assigning it a task.
///
/// Returns the new subagent's `AgentId` on success, or an `AgentError` on
/// failure. The parent must not already have 16 active children.
#[no_mangle]
pub fn spawn_subagent(
    parent_id: AgentId,
    task: &str,
    agent_type: &str,
) -> Result<AgentId, AgentError> {
    unsafe {
        // Validate parent exists
        if AGENT_TABLE.get(parent_id).is_none() {
            return Err(AgentError::AgentNotFound);
        }

        // Enforce per-parent child limit
        if count_children(parent_id) >= MAX_SUBAGENTS_PER_PARENT {
            return Err(AgentError::NoSlot);
        }

        // Resolve agent type name to a builtin configuration
        let builtin = match agent_type {
            "coder" => get_builtin_agent(AgentType::Coder),
            "reviewer" => get_builtin_agent(AgentType::Reviewer),
            "architect" => get_builtin_agent(AgentType::Architect),
            "debugger" => get_builtin_agent(AgentType::Debugger),
            "researcher" => get_builtin_agent(AgentType::Researcher),
            "devops" => get_builtin_agent(AgentType::DevOps),
            "docs" => get_builtin_agent(AgentType::Docs),
            "custom" => get_builtin_agent(AgentType::Custom),
            _ => return Err(AgentError::AgentNotFound),
        };

        let builtin = match builtin {
            Some(b) => b,
            None => return Err(AgentError::AgentNotFound),
        };

        // Create the subagent with parent linkage
        let sub_id = match AGENT_TABLE.create(
            Some(parent_id),
            builtin.default_priority,
            builtin.default_budget,
        ) {
            Some(id) => id,
            None => return Err(AgentError::NoSlot),
        };

        // Pack the task string into the payload (max 256 bytes)
        let mut payload = [0u8; 256];
        let task_bytes = task.as_bytes();
        let payload_len = core::cmp::min(task_bytes.len(), 256) as u16;
        payload[..payload_len as usize].copy_from_slice(&task_bytes[..payload_len as usize]);

        // Send TaskAssigned message to the subagent's mailbox
        let msg = InterAgentMessage {
            from_id: parent_id,
            to_id: sub_id,
            msg_type: AgentMsgType::TaskAssigned,
            payload,
            payload_len,
            timestamp: AGENT_TABLE.tick_count(),
        };

        let idx = mailbox_index(sub_id);
        if !AGENT_MAILBOXES[idx].push(msg) {
            // Mailbox full — clean up the agent and fail
            AGENT_TABLE.destroy(sub_id);
            return Err(AgentError::MailboxFull);
        }

        Ok(sub_id)
    }
}

/// Wait for a subagent to complete its task.
///
/// Spin-loops until a `ResultReturned` message is received or
/// `timeout_ticks` have elapsed. Destroys the subagent after consuming
/// the result.
#[no_mangle]
pub fn wait_subagent(subagent_id: AgentId, timeout_ticks: u64) -> SubagentResult {
    let start_tick: u64;

    unsafe {
        start_tick = AGENT_TABLE.tick_count();
    }

    loop {
        unsafe {
            // Bail if the subagent no longer exists
            if AGENT_TABLE.get(subagent_id).is_none() {
                let mut result = SubagentResult::new();
                result.error_code = 1;
                let reason = b"subagent not found\0";
                let rlen = core::cmp::min(reason.len(), 128);
                result.exit_reason[..rlen].copy_from_slice(&reason[..rlen]);
                return result;
            }

            // Peek at the head of the mailbox — only consume ResultReturned
            let idx = mailbox_index(subagent_id);
            let should_pop = AGENT_MAILBOXES[idx]
                .peek()
                .map(|m| m.msg_type == AgentMsgType::ResultReturned)
                .unwrap_or(false);

            if should_pop {
                if let Some(msg) = AGENT_MAILBOXES[idx].pop() {
                    let mut result = SubagentResult::new();
                    result.success = true;
                    let olen = core::cmp::min(msg.payload_len as usize, 512);
                    result.output[..olen].copy_from_slice(&msg.payload[..olen]);
                    result.output_len = olen as u16;
                    result.error_code = 0;

                    // Clean up subagent state
                    AGENT_TABLE.destroy(subagent_id);

                    return result;
                }
            }

            // Check timeout
            let elapsed = AGENT_TABLE.tick_count().wrapping_sub(start_tick);
            if elapsed >= timeout_ticks {
                let mut result = SubagentResult::new();
                result.error_code = 3;
                let reason = b"timeout\0";
                let rlen = core::cmp::min(reason.len(), 128);
                result.exit_reason[..rlen].copy_from_slice(&reason[..rlen]);
                return result;
            }
        }

        // Yield CPU hint for spin-loop
        core::hint::spin_loop();
    }
}

/// Send a message to an agent's mailbox.
///
/// Returns `false` if the mailbox is full or the target agent does not exist.
#[no_mangle]
pub fn send_to_agent(
    from_id: AgentId,
    to_id: AgentId,
    msg_type: AgentMsgType,
    payload: &[u8],
) -> bool {
    unsafe {
        // Destination must exist
        if AGENT_TABLE.get(to_id).is_none() {
            return false;
        }

        let mut msg_payload = [0u8; 256];
        let payload_len = core::cmp::min(payload.len(), 256) as u16;
        msg_payload[..payload_len as usize].copy_from_slice(&payload[..payload_len as usize]);

        let msg = InterAgentMessage {
            from_id,
            to_id,
            msg_type,
            payload: msg_payload,
            payload_len,
            timestamp: AGENT_TABLE.tick_count(),
        };

        let idx = mailbox_index(to_id);
        AGENT_MAILBOXES[idx].push(msg)
    }
}

/// Receive the next message from an agent's mailbox (FIFO).
///
/// Returns `None` if the mailbox is empty.
#[no_mangle]
pub fn recv_from_mailbox(agent_id: AgentId) -> Option<InterAgentMessage> {
    unsafe {
        let idx = mailbox_index(agent_id);
        AGENT_MAILBOXES[idx].pop()
    }
}

/// Cancel a running subagent by sending a `Cancellation` message and
/// transitioning it to the `Terminated` state.
///
/// Returns `true` if the subagent was successfully cancelled.
#[no_mangle]
pub fn cancel_subagent(parent_id: AgentId, subagent_id: AgentId) -> bool {
    unsafe {
        // Parent must exist
        if AGENT_TABLE.get(parent_id).is_none() {
            return false;
        }

        // Subagent must exist and belong to this parent
        if let Some(agent) = AGENT_TABLE.get(subagent_id) {
            if agent.parent != Some(parent_id) {
                return false;
            }
            if agent.state == AgentState::Terminated {
                return false;
            }
        } else {
            return false;
        }

        // Send Cancellation message
        if !send_to_agent(parent_id, subagent_id, AgentMsgType::Cancellation, &[]) {
            return false;
        }

        // Transition to Terminated
        if let Some(agent) = AGENT_TABLE.get_mut(subagent_id) {
            agent.state = AgentState::Terminated;
            true
        } else {
            false
        }
    }
}

/// Write the `AgentId`s of all active child subagents for `parent_id` into
/// the provided buffer.
///
/// Returns the number of children written.
pub fn get_subagent_children_into(parent_id: AgentId, dest: &mut [AgentId]) -> u32 {
    unsafe {
        let mut written = 0u32;
        for i in 0..MAX_AGENTS {
            if written as usize >= dest.len() {
                break;
            }
            if let Some(ref agent) = AGENT_TABLE.agents[i] {
                if agent.parent == Some(parent_id) && agent.state != AgentState::Terminated {
                    dest[written as usize] = agent.id;
                    written += 1;
                }
            }
        }
        written
    }
}

/// Check whether a subagent has a `ResultReturned` message waiting in its
/// mailbox.
pub fn subagent_result_pending(subagent_id: AgentId) -> bool {
    unsafe {
        let idx = mailbox_index(subagent_id);
        AGENT_MAILBOXES[idx]
            .peek()
            .map(|m| m.msg_type == AgentMsgType::ResultReturned)
            .unwrap_or(false)
    }
}
