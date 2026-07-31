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
            let idx = (((vaddr + i * 0x200000) >> 39) & 0x1FF) as usize;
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

/// Set up user page tables and return CR3 value.
///
/// Creates completely independent page tables for the user process.
/// The kernel's own page tables are NOT modified.
///
/// Architecture:
///   New PML4 → new PDPT → new PD with 4KB page tables for user code
///   Higher-half entries copied from kernel for kernel access
pub fn setup_user_page_tables(entry: usize, _stack_top: usize) -> usize {
    let kernel_cr3 = unsafe { crate::arch::cpu::cr3() } as usize;

    // Track allocations for cleanup on failure
    let mut new_pml4: *mut u8 = core::ptr::null_mut();
    let mut new_pdpt: *mut u8 = core::ptr::null_mut();
    let mut new_pd: *mut u8 = core::ptr::null_mut();
    let mut page_tables: [*mut u8; 512] = [core::ptr::null_mut(); 512];
    let mut pt_count = 0usize;

    let result = unsafe {
        let kernel_pml4 = kernel_cr3 as *mut u64;

        // Allocate new PML4 for the user process
        new_pml4 = crate::kernel::heap::kmalloc_aligned(4096, 4096);
        if new_pml4.is_null() { return kernel_cr3; }
        let new_pml4_phys = new_pml4 as usize;
        let new_pml4_ptr = new_pml4_phys as *mut u64;
        for i in 0..512 { core::ptr::write(new_pml4_ptr.add(i), 0u64); }

        // Copy ALL PML4 entries from kernel (both lower and higher half)
        // This ensures kernel code/data is accessible from the user's address space
        for i in 0..512 {
            core::ptr::write(new_pml4_ptr.add(i), core::ptr::read(kernel_pml4.add(i)));
        }

        // Allocate new PDPT for lower 1GB (indices 0-255)
        new_pdpt = crate::kernel::heap::kmalloc_aligned(4096, 4096);
        if new_pdpt.is_null() {
            crate::kernel::heap::kfree(new_pml4);
            return kernel_cr3;
        }
        let new_pdpt_phys = new_pdpt as usize;
        let new_pdpt_ptr = new_pdpt_phys as *mut u64;

        // Copy kernel's PDPT[0] entries (for kernel access to 1-512MB)
        // but replace PDPT[0] with our custom PD that has USER bits
        let kernel_pdpt_e0 = core::ptr::read((kernel_pml4.add(0) as *const u64).wrapping_add(0));
        let kernel_pdpt_phys = (kernel_pdpt_e0 & 0x000FFFFFFFFFF000) as *mut u64;

        // Copy all kernel PDPT entries to our new PDPT
        for i in 0..512 {
            core::ptr::write(new_pdpt_ptr.add(i), core::ptr::read(kernel_pdpt_phys.add(i)));
        }

        // Allocate new PD for lower 512MB (PDPT[0] → PD)
        new_pd = crate::kernel::heap::kmalloc_aligned(4096, 4096);
        if new_pd.is_null() {
            crate::kernel::heap::kfree(new_pdpt);
            crate::kernel::heap::kfree(new_pml4);
            return kernel_cr3;
        }
        let new_pd_phys = new_pd as usize;
        let new_pd_ptr = new_pd_phys as *mut u64;

        // For each 2MB region in the kernel's PD, create 4KB page table entries
        // with USER bit set for user-accessible regions
        let kernel_pdpt_entry0 = core::ptr::read((kernel_pml4.add(0) as *const u64).wrapping_add(0));
        let kernel_pdpt_phys = (kernel_pdpt_entry0 & 0x000FFFFFFFFFF000) as *mut u64;
        let kernel_pd_entry0 = core::ptr::read(kernel_pdpt_phys.add(0));
        let kernel_pd_phys = (kernel_pd_entry0 & 0x000FFFFFFFFFF000) as *mut u64;

        for pd_idx in 0..512u64 {
            let kernel_pd_entry = core::ptr::read(kernel_pd_phys.add(pd_idx as usize));
            if kernel_pd_entry & 1 == 0 { continue; } // Not present

            if kernel_pd_entry & 0x80 != 0 {
                // Kernel uses 2MB huge page — split into 4KB pages for user region
                let base_phys = kernel_pd_entry & 0x000FFFFFFFFFF000;
                let is_user_region = pd_idx >= 4 && pd_idx <= 31; // 0x800000-0x4000000

                if is_user_region {
                    // Allocate a page table for this 2MB region
                    let pt = crate::kernel::heap::kmalloc_aligned(4096, 4096);
                    if pt.is_null() {
                        // Cleanup all previously allocated page tables
                        for &pt_ptr in page_tables.iter().take(pt_count) {
                            crate::kernel::heap::kfree(pt_ptr);
                        }
                        crate::kernel::heap::kfree(new_pd);
                        crate::kernel::heap::kfree(new_pdpt);
                        crate::kernel::heap::kfree(new_pml4);
                        return kernel_cr3;
                    }
                    page_tables[pt_count] = pt;
                    pt_count += 1;
                    let pt_phys = pt as usize;

                    // E14: Differentiate code pages from data pages
                    // pd_idx 4-15 (0x800000-0x2000000): code region — read+exec, NOT writable
                    // pd_idx 16-31 (0x2000000-0x4000000): data region — read+write, NOT executable
                    let (user_flags, pt_flags): (u64, u64) = if pd_idx < 16 {
                        // Code: PRESENT | USER (no WRITABLE) — executable but read-only
                        (0x5, 0x5)
                    } else {
                        // Data: PRESENT | WRITABLE | USER | NO_EXECUTE — writable but not executable
                        (0x7 | 0x8000000000000000, 0x7 | 0x8000000000000000)
                    };

                    // Create 512 × 4KB page entries with appropriate permissions
                    let pt_ptr = pt_phys as *mut u64;
                    for pt_idx in 0..512u64 {
                        let page_phys = base_phys + pt_idx * 0x1000;
                        core::ptr::write(pt_ptr.add(pt_idx as usize), page_phys | pt_flags);
                    }

                    // Point PD entry to this page table (not huge page) — uses PD-level flags too
                    core::ptr::write(new_pd_ptr.add(pd_idx as usize), pt_phys as u64 | user_flags);
                } else {
                    // Non-user region: copy kernel entry as-is (no USER bit)
                    core::ptr::write(new_pd_ptr.add(pd_idx as usize), kernel_pd_entry & !0x4);
                }
            } else {
                // Already 4KB granularity — copy as-is
                core::ptr::write(new_pd_ptr.add(pd_idx as usize), kernel_pd_entry);
            }
        }

        // Wire up: new PDPT[0] → new PD
        core::ptr::write(new_pdpt_ptr.add(0), new_pd_phys as u64 | 0x7);
        // Wire up: new PML4[0] → new PDPT
        core::ptr::write(new_pml4_ptr.add(0), new_pdpt_phys as u64 | 0x7);

        crate::kernel::io::early_print("[EXEC] Independent user page tables created\n");
        new_pml4_phys
    };

    result
}

/// Restore kernel page tables (no-op with independent page table approach).
pub fn restore_kernel_page_tables() {
    // With independent page tables, the kernel's own tables are never modified.
    // This function is a no-op.
}
