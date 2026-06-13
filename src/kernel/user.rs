//! User space process management with page tables

use crate::kernel::process::{Process, ProcessState};

pub const USER_BASE: usize = 0x40000000;
pub const USER_STACK_TOP: usize = 0x7FFF_E000;
pub const USER_STACK_SIZE: usize = 0x200000;
pub const USER_HEAP_BASE: usize = 0x60000000;
pub const USER_HEAP_SIZE: usize = 0x10000000;

pub const KERNEL_VIRT_BASE: usize = 0xFFFF_8000_0000_0000;

/// Page table entry
#[derive(Clone, Copy)]
pub struct PageTableEntry {
    pub present: bool,
    pub writable: bool,
    pub user_accessible: bool,
    pub write_through: bool,
    pub cache_disable: bool,
    pub accessed: bool,
    pub dirty: bool,
    pub frame: usize,
}

impl PageTableEntry {
    pub const fn new() -> Self {
        PageTableEntry {
            present: false,
            writable: false,
            user_accessible: false,
            write_through: false,
            cache_disable: false,
            accessed: false,
            dirty: false,
            frame: 0,
        }
    }

    pub fn set(&mut self, frame: usize, present: bool, writable: bool, user: bool) {
        self.frame = frame & !0x1FFFFF; // Clear low 21 bits (flags)
        self.present = present;
        self.writable = writable;
        self.user_accessible = user;
        self.write_through = false;
        self.cache_disable = false;
        self.accessed = false;
        self.dirty = false;
    }
}

/// Page table (PML4 for x86_64)
#[derive(Clone, Copy)]
pub struct PageTable {
    entries: [PageTableEntry; 512],
}

impl PageTable {
    pub const fn new() -> Self {
        PageTable {
            entries: [PageTableEntry::new(); 512],
        }
    }

    pub fn init_kernel(&mut self) {
        // Identity map first 1MB
        for i in 0..256 {
            self.entries[i].set(i * 0x200000, true, true, false);
        }
    }

    /// Map user virtual address range with USER flag
    pub fn map_user_vaddr(&mut self, vaddr: usize, size: usize) {
        let pages = (size + 0x200000 - 1) / 0x200000;
        for i in 0..pages.min(512) {
            let paddr = vaddr + i * 0x200000;
            // Calculate PML4 index
            let idx = ((vaddr >> 39) & 0x1FF) as usize;
            self.entries[idx].set(paddr, true, true, true);
        }
    }
}

/// User process structure
#[derive(Clone, Copy)]
pub struct UserProcess {
    pub pid: usize,
    pub ppid: usize,
    pub entry_point: usize,
    pub stack_top: usize,
    pub heap_top: usize,
    pub is_kernel: bool,
    pub task_id: usize,
    pub cr3: usize,
}

impl UserProcess {
    pub fn new(pid: usize, entry: usize) -> Self {
        UserProcess {
            pid,
            ppid: 0,
            entry_point: entry,
            stack_top: USER_STACK_TOP,
            heap_top: USER_HEAP_BASE,
            is_kernel: false,
            task_id: 0,
            cr3: 0,
        }
    }
}

/// Set up user page tables and return CR3 value
/// 
/// Creates a new per-process PML4 for memory isolation between processes.
/// Each process gets its own page table root with kernel mappings copied
/// and user space mappings unique to that process.
pub fn setup_user_page_tables(entry: usize, stack_top: usize) -> usize {
    // Get kernel's current CR3 to copy kernel mappings
    let kernel_cr3 = unsafe { crate::arch::cpu::cr3() } as usize;
    
    // Create a new per-process PML4
    let new_cr3 = crate::kernel::paging::create_process_pml4(kernel_cr3);
    
    if new_cr3 == 0 {
        // Fall back to kernel page tables if allocation fails
        crate::kernel::io::early_print("[EXEC] WARNING: Failed to create per-process PML4, using kernel\n");
        return kernel_cr3;
    }
    
    crate::kernel::io::early_print("[EXEC] Using per-process CR3: ");
    crate::kernel::io::early_print_hex(new_cr3);
    crate::kernel::io::early_print("\n");
    
    // For now, user space is identity-mapped similar to kernel setup
    // In a full implementation, we'd map the ELF segments here
    
    new_cr3
}
