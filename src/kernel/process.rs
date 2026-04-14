//! Process Management for ANKH Kernel

use core::sync::atomic::{AtomicU32, Ordering};

pub const MAX_PROCESSES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProcessState {
    Running,
    Sleeping,
    Stopped,
    Zombie,
    Created,
}

#[derive(Debug, Clone, Copy)]
pub struct Process {
    pub pid: u32,
    pub ppid: u32,
    // UID/GID removed - ANKH uses pure capability-based identity
    pub state: ProcessState,
    pub exit_code: i32,
    pub virtual_memory: usize,
    pub physical_memory: usize,
    pub heap_start: usize,
    pub heap_size: usize,
    pub stack_start: usize,
    pub stack_size: usize,
    pub program_entry: usize,
    pub cwd: [u8; 256],
    pub name: [u8; 64],
    // Capability table for this process - enables delegation
    pub cap_namespace_id: u32,
}

impl Process {
    pub fn new(pid: u32, ppid: u32, name: &str) -> Self {
        let mut p = Process {
            pid,
            ppid,
            // uid/gid removed - ANKH uses pure capability-based identity
            state: ProcessState::Created,
            exit_code: 0,
            virtual_memory: 0,
            physical_memory: 0,
            heap_start: 0,
            heap_size: 0,
            stack_start: 0,
            stack_size: 0,
            program_entry: 0,
            cwd: [0u8; 256],
            name: [0u8; 64],
            // Each process gets its own capability namespace
            cap_namespace_id: pid,
        };

        p.cwd[0] = b'/';

        let name_bytes = name.as_bytes();
        let len = name_bytes.len().min(63);
        p.name[..len].copy_from_slice(&name_bytes[..len]);

        p
    }

    pub fn set_heap(&mut self, start: usize, size: usize) {
        self.heap_start = start;
        self.heap_size = size;
    }

    pub fn set_stack(&mut self, start: usize, size: usize) {
        self.stack_start = start;
        self.stack_size = size;
    }

    pub fn set_state(&mut self, state: ProcessState) {
        self.state = state;
    }

    pub fn set_exit_code(&mut self, code: i32) {
        self.exit_code = code;
    }
}

pub static mut NEXT_PID: AtomicU32 = AtomicU32::new(1);
pub static mut PROCESSES: [Option<Process>; MAX_PROCESSES] = [None; MAX_PROCESSES];

pub fn create_process(name: &str) -> Option<usize> {
    unsafe {
        let pid = NEXT_PID.fetch_add(1, Ordering::SeqCst);

        for i in 0..MAX_PROCESSES {
            if PROCESSES[i].is_none() {
                PROCESSES[i] = Some(Process::new(pid, 0, name));
                return Some(i);
            }
        }
    }
    None
}

pub fn get_process(pid: u32) -> Option<&'static Process> {
    unsafe {
        for i in 0..MAX_PROCESSES {
            if let Some(ref p) = PROCESSES[i] {
                if p.pid == pid {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn get_process_mut(pid: u32) -> Option<&'static mut Process> {
    unsafe {
        for i in 0..MAX_PROCESSES {
            if let Some(ref mut p) = PROCESSES[i] {
                if p.pid == pid {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn get_process_by_index(index: usize) -> Option<&'static Process> {
    unsafe {
        if index < MAX_PROCESSES {
            PROCESSES[index].as_ref()
        } else {
            None
        }
    }
}

pub fn get_process_mut_by_index(index: usize) -> Option<&'static mut Process> {
    unsafe {
        if index < MAX_PROCESSES {
            PROCESSES[index].as_mut()
        } else {
            None
        }
    }
}

pub fn kill_process(pid: u32, signal: i32) -> bool {
    if let Some(p) = get_process_mut(pid) {
        match signal {
            9 => {
                p.set_state(ProcessState::Zombie);
                return true;
            }
            _ => {
                p.set_state(ProcessState::Stopped);
                return true;
            }
        }
    }
    false
}

pub fn init() {
    use crate::kernel::io::early_print;
    early_print("[OK] Process management initialized\n");
}
