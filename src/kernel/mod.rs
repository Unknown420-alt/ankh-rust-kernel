//! ANKH Kernel Core

pub mod agent;
pub mod ai_security;
pub mod ai_approval;
pub mod ai_chat;
pub mod ai_shell;
pub mod ai_tools;
pub mod capability;
pub mod device;
pub mod disk;
pub mod elf;
pub mod fd_table;
pub mod gpu_cmd;
pub mod gpu;
pub mod heap;
pub mod intent;
pub mod io;
pub mod ipc;
pub mod memory;
pub mod memory_tiers;
pub mod model;
pub mod net;
pub mod neural_mem;
pub mod pci;
pub mod paging;
pub mod plan;
pub mod process;
pub mod pty;
pub mod ramfs;
pub mod scheduler;
pub mod self_heal;
pub mod semantic_fs;
pub mod scheduler_ai;
pub mod secrets;
pub mod security;
pub mod shell_session;
pub mod snippets;
pub mod stream;
pub mod syscall;
pub mod syscall_ai;
pub mod user;
pub mod vec_search;
pub mod vfs;
pub mod virtio_net;

pub mod task {
    pub use super::scheduler::{Task, TaskContext, TaskState};
}

pub mod sched {
    pub use super::scheduler::{init as scheduler_init, Scheduler, SCHEDULER};
}

pub mod cap {
    pub use super::capability::{
        init_cap_table, CapNamespace, CapTable, Capability, CAP_ALL, CAP_CREATE, CAP_DELETE,
        CAP_EXEC, CAP_NONE, CAP_READ, CAP_WRITE,
    };
}

pub mod time;



pub mod driver {
    pub trait Driver {
        fn init(&mut self) -> bool;
        fn name(&self) -> &str;
    }

    pub struct DriverManager;

    impl DriverManager {
        pub fn init() {}
    }
}

pub mod debug {
    pub fn print(args: &str) {
        crate::kernel::io::early_print(args);
    }

    /// Print tier-pool allocation statistics to the serial port.
    /// Call this from the kernel's info/report path.
    pub fn print_tier_info() {
        crate::kernel::io::early_print("Tier pools:\n");
        crate::kernel::memory_tiers::print_tier_info();
    }
}

/// Initialize all kernel subsystems
pub fn init() {
    io::early_print("[OK] ANKH Kernel v0.1.0\n");
    io::early_print("    AI-Native Capability-Secure Microkernel\n");
}
