//! Virtual Memory / Paging

use core::ops::BitOr;
use crate::kernel::heap::kfree;

/// Page table entry flags
#[derive(Clone, Copy)]
pub struct PteFlags {
    bits: u64,
}

impl PteFlags {
    pub const PRESENT: Self = Self { bits: 1 };
    pub const WRITABLE: Self = Self { bits: 2 };
    pub const USER: Self = Self { bits: 4 };
    pub const WRITE_THROUGH: Self = Self { bits: 8 };
    pub const CACHE_DISABLE: Self = Self { bits: 16 };
    pub const ACCESSED: Self = Self { bits: 32 };
    pub const DIRTY: Self = Self { bits: 64 };
    pub const HUGE_PAGE: Self = Self { bits: 0x80 };
    pub const GLOBAL: Self = Self { bits: 0x100 };
    pub const NO_EXECUTE: Self = Self {
        bits: 0x8000000000000000,
    };

    pub fn bits(&self) -> u64 {
        self.bits
    }
}

impl BitOr for PteFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self {
            bits: self.bits | rhs.bits,
        }
    }
}

/// Page table entry
#[derive(Clone, Copy)]
#[repr(C)]
pub struct PageTableEntry {
    bits: u64,
}

impl PageTableEntry {
    pub fn new(addr: usize, flags: PteFlags) -> Self {
        PageTableEntry {
            bits: ((addr as u64) & 0x000FFFFFFFFFF000) | flags.bits(),
        }
    }

    pub fn is_present(&self) -> bool {
        self.bits & 1 != 0
    }

    pub fn is_writable(&self) -> bool {
        self.bits & 2 != 0
    }

    pub fn address(&self) -> usize {
        (self.bits & 0x000FFFFFFFFFF000) as usize
    }

    pub fn is_huge(&self) -> bool {
        self.bits & 0x80 != 0
    }

    pub fn write(&mut self, entry: PageTableEntry) {
        *self = entry;
    }
}

/// A page table (512 entries for x86_64)
#[repr(align(4096))]
pub struct PageTable {
    entries: [PageTableEntry; 512],
}

impl PageTable {
    pub fn new() -> &'static mut PageTable {
        static mut PML4: PageTable = PageTable {
            entries: [PageTableEntry { bits: 0 }; 512],
        };
        unsafe {
            for entry in &mut PML4.entries {
                *entry = PageTableEntry { bits: 0 };
            }
            &mut PML4
        }
    }

    pub fn entry(&mut self, idx: usize) -> &mut PageTableEntry {
        &mut self.entries[idx]
    }
}

/// Page directory pointer table
#[repr(align(4096))]
pub struct PageDirectoryPointerTable {
    entries: [PageTableEntry; 512],
}

impl PageDirectoryPointerTable {
    pub fn new() -> &'static mut PageDirectoryPointerTable {
        static mut PDPT: PageDirectoryPointerTable = PageDirectoryPointerTable {
            entries: [PageTableEntry { bits: 0 }; 512],
        };
        unsafe { &mut PDPT }
    }

    pub fn entry(&mut self, idx: usize) -> &mut PageTableEntry {
        &mut self.entries[idx]
    }
}

/// Page directory
#[repr(align(4096))]
pub struct PageDirectory {
    entries: [PageTableEntry; 512],
}

impl PageDirectory {
    pub fn new() -> &'static mut PageDirectory {
        static mut PD: PageDirectory = PageDirectory {
            entries: [PageTableEntry { bits: 0 }; 512],
        };
        unsafe {
            for entry in &mut PD.entries {
                *entry = PageTableEntry { bits: 0 };
            }
            &mut PD
        }
    }

    pub fn entry(&mut self, idx: usize) -> &mut PageTableEntry {
        &mut self.entries[idx]
    }
}

/// Virtual memory manager
pub struct VirtualMemoryManager {
    /// Physical address of PML4 table
    pml4_phys: usize,
}

impl VirtualMemoryManager {
    /// Create a new virtual memory manager with identity-mapped first 4GB
    pub fn new(_kernel_end: usize) -> Self {
        // Allocate tables
        let pml4 = PageTable::new() as *mut PageTable as usize;
        let pdpt = PageDirectoryPointerTable::new() as *mut PageDirectoryPointerTable as usize;
        let pd = PageDirectory::new() as *mut PageDirectory as usize;
        let pd_user = PageDirectory::new() as *mut PageDirectory as usize;

        unsafe {
            // Get references
            let pml4_ref = &mut *(pml4 as *mut PageTable);
            let pdpt_ref = &mut *(pdpt as *mut PageDirectoryPointerTable);
            let pd_ref = &mut *(pd as *mut PageDirectory);
            let pd_user_ref = &mut *(pd_user as *mut PageDirectory);

            // PML4[0] -> PDPT[0] (kernel space - identity mapped)
            pml4_ref.entry(0).write(PageTableEntry::new(
                pdpt,
                PteFlags::PRESENT | PteFlags::WRITABLE,
            ));

            // PML4[256] -> PDPT for user space (0x40000000 / 512GB = 0x80000000 / 1GB)
            // In x86_64, PML4 index 256 (0x100) maps to the lower half of virtual memory
            pml4_ref.entry(256).write(PageTableEntry::new(
                pd_user,
                PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::USER,
            ));

            // PDP[0] -> PD[0] (kernel)
            pdpt_ref.entry(0).write(PageTableEntry::new(
                pd,
                PteFlags::PRESENT | PteFlags::WRITABLE,
            ));

            // Create 2MB huge pages for first 8MB (kernel)
            for i in 0..4 {
                pd_ref.entry(i).write(PageTableEntry::new(
                    i * 0x200000,
                    PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::HUGE_PAGE,
                ));
            }

            // Map user space (0x400000 - 0x80000000) with 2MB pages
            // This gives user programs 2GB of addressable space
            for i in 0..256 {
                let vaddr = 0x400000 + i * 0x200000;
                let paddr = 0x400000 + i * 0x200000;
                pd_user_ref.entry(i).write(PageTableEntry::new(
                    paddr,
                    PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::USER | PteFlags::HUGE_PAGE,
                ));
            }

            // Enable paging - load PML4
            crate::arch::cpu::set_cr3(pml4 as u64);

            VirtualMemoryManager { pml4_phys: pml4 }
        }
    }

    /// Get PML4 physical address
    pub fn pml4_phys(&self) -> usize {
        self.pml4_phys
    }
}

/// Create a new PML4 for a user process
/// 
/// Each process needs its own page table root with:
/// - Kernel space mappings (copy from kernel PML4)
/// - User space mappings (unique per process)
pub fn create_process_pml4(kernel_pml4_phys: usize) -> usize {
    // Allocate page for PML4
    let pml4_virt = crate::kernel::heap::kmalloc(4096) as usize;
    
    if pml4_virt == 0 {
        return 0; // Allocation failed
    }
    
    unsafe {
        // Zero the PML4
        let pml4 = &mut *(pml4_virt as *mut PageTable);
        for entry in &mut pml4.entries {
            *entry = PageTableEntry { bits: 0 };
        }
        
        // Get kernel's PML4 to copy kernel mappings from
        let kernel_pml4 = &*(kernel_pml4_phys as *const PageTable);
        
        // Copy kernel space entries (PML4[0]) - identity mapping for kernel
        // Use immutable access to read kernel PML4 entry
        pml4.entry(0).write(PageTableEntry::new(
            kernel_pml4.entries[0].address(),
            PteFlags::PRESENT | PteFlags::WRITABLE,
        ));
        
        // Create new user space mapping (PML4[256])
        // We'll map user space dynamically when process loads ELF
        // For now, just mark the entry as present with a placeholder
        
        crate::kernel::io::early_print("[PAGING] Created process PML4: ");
        crate::kernel::io::early_print_hex(pml4_virt);
        crate::kernel::io::early_print("\n");
        
        pml4_virt
    }
}

/// Destroy a per-process PML4 and free its allocated page table pages.
///
/// Walks the page tables starting at `cr3` (virtual address of the PML4),
/// freeing any non-kernel page table pages that were allocated for this
/// process, then frees the PML4 page itself.
///
/// # Safety
/// - `cr3` must be a valid kmalloc'd PML4 page (as returned by `create_process_pml4`)
/// - No other task may be using this PML4
/// - The kernel shared entries (index 0) are NOT freed
pub unsafe fn destroy_process_pml4(cr3: usize) {
    if cr3 == 0 {
        return;
    }

    // Read the process PML4 to find user page directory pages
    let pml4 = &*(cr3 as *const PageTable);

    // Walk PML4 entries beyond the kernel identity entry (index 0)
    // Index 256 = user space.  Any page-table pages allocated at user
    // indices should be freed.  With current 2 MB huge pages there are
    // no sub-page-tables to walk, but we handle the general case.
    for i in 1..512 {
        let entry = pml4.entries[i];
        if entry.is_present() {
            let addr = entry.address();
            // Skip kernel-shared entries (identity-mapped first 4 GB etc.).
            // Free pages that were allocated via kmalloc for per-process
            // page tables.  Currently we only map user space at index 256
            // using huge pages, so there are no deeper tables to free.
            if !entry.is_huge() {
                // Non-huge entry → it points to a page-directory-pointer
                // table page that was allocated; free it.
                if addr >= 0x400000 && addr < 0x1000000 {
                    kfree(addr as *mut u8);
                }
            }
        }
    }

    // Free the PML4 page itself (kmalloc'd by create_process_pml4)
    kfree(cr3 as *mut u8);

    crate::kernel::io::early_print("[PAGING] Destroyed process PML4: ");
    crate::kernel::io::early_print_hex(cr3);
    crate::kernel::io::early_print("\n");
}
