//! ANKH Kernel Core

pub mod capability;
pub mod device;
pub mod disk;
pub mod elf;
pub mod gpu_cmd;
pub mod heap;
pub mod io;
pub mod ipc;
pub mod memory;
pub mod memory_tiers;
pub mod net;
pub mod paging;
pub mod process;
pub mod ramfs;
pub mod scheduler;
pub mod syscall;
pub mod syscall_ai;
pub mod user;
pub mod vfs;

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
    use crate::kernel::io::{SerialPort, COM1_PORT};

    pub fn print(args: &str) {
        unsafe {
            if let Some(s) = SerialPort::new(COM1_PORT) {
                s.write_string(args);
            }
        }
    }

    /// Print tier-pool allocation statistics to the serial port.
    /// Call this from the kernel's info/report path.
    pub fn print_tier_info() {
        unsafe {
            if let Some(ref mut s) = SerialPort::new(COM1_PORT) {
                s.write_string("Tier pools:\n");
            }
        }
        crate::kernel::memory_tiers::print_tier_info();
    }
}

/// Initialize all kernel subsystems
pub fn init() {
    io::early_print("[OK] ANKH Kernel v0.1.0\n");
    io::early_print("    AI-Native Capability-Secure Microkernel\n");
}
