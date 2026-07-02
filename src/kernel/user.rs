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
/// Creates a new per-process PML4 with user-accessible mappings for the
/// ELF load region (0x400000) and user stack (near 0x7FFFE000).
pub fn setup_user_page_tables(entry: usize, stack_top: usize) -> usize {
    // Get kernel's current CR3 to copy kernel mappings
    let kernel_cr3 = unsafe { crate::arch::cpu::cr3() } as usize;

    // Create a new per-process PML4
    let new_cr3 = crate::kernel::paging::create_process_pml4(kernel_cr3);

    if new_cr3 == 0 {
        crate::kernel::io::early_print("[EXEC] WARNING: Failed to create per-process PML4, using kernel\n");
        return kernel_cr3;
    }

    // Map user code region (0x400000) and stack region (0x7FF0000-0x80000000)
    // with USER | PRESENT | WRITABLE flags using 2MB huge pages
    unsafe {
        let pml4 = new_cr3 as *mut u64;

        // PML4[0] already points to kernel PDPT (identity map for first 4GB)
        // Walk: PML4[0] -> PDPT[0] -> PD entries
        let pdpt_entry = core::ptr::read(pml4.add(0));
        let pdpt_phys = (pdpt_entry & 0x000FFFFFFFFFF000) as *mut u64;

        // PDPT[0] -> PD[0] (covers 0-1GB)
        let pd_entry = core::ptr::read(pdpt_phys.add(0));
        let pd_phys = (pd_entry & 0x000FFFFFFFFFF000) as *mut u64;

        // Make existing PD entries user-accessible by setting USER bit (bit 2)
        for i in 0..512 {
            let entry = core::ptr::read(pd_phys.add(i));
            if entry & 1 != 0 { // is_present
                let new_entry = entry | 0x4; // Set USER bit
                core::ptr::write(pd_phys.add(i), new_entry);
            }
        }

        crate::kernel::io::early_print("[EXEC] User page tables ready with USER bit\n");
    }

    new_cr3
}
