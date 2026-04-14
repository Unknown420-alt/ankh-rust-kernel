//! Virtual Memory / Paging

use core::ops::BitOr;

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
