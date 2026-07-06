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
    /// Allocate a new page table from the kernel heap, 4096-byte aligned.
    /// Each call returns a distinct instance, enabling per-process page tables.
    pub fn new() -> &'static mut PageTable {
        let raw = crate::kernel::heap::kmalloc(4096 + 4096) as usize;
        if raw == 0 {
            // Fallback: use static for early boot before heap is available
            static mut PML4: PageTable = PageTable {
                entries: [PageTableEntry { bits: 0 }; 512],
            };
            unsafe { &mut PML4 }
        } else {
            let aligned = (raw + 4095) & !4095;
            let pt = aligned as *mut PageTable;
            unsafe {
                (*pt).zero();
                &mut *pt
            }
        }
    }

    /// Zero all 512 entries.
    pub fn zero(&mut self) {
        for entry in self.entries.iter_mut() {
            entry.bits = 0;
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
        let raw = crate::kernel::heap::kmalloc(4096 + 4096) as usize;
        if raw == 0 {
            static mut PDPT: PageDirectoryPointerTable = PageDirectoryPointerTable {
                entries: [PageTableEntry { bits: 0 }; 512],
            };
            unsafe { &mut PDPT }
        } else {
            let aligned = (raw + 4095) & !4095;
            let pt = aligned as *mut PageDirectoryPointerTable;
            unsafe { &mut *pt }
        }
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
        let raw = crate::kernel::heap::kmalloc(4096 + 4096) as usize;
        if raw == 0 {
            static mut PD: PageDirectory = PageDirectory {
                entries: [PageTableEntry { bits: 0 }; 512],
            };
            unsafe { &mut PD }
        } else {
            let aligned = (raw + 4095) & !4095;
            let pd = aligned as *mut PageDirectory;
            unsafe {
                (*pd).zero();
                &mut *pd
            }
        }
    }

    /// Zero all 512 entries.
    pub fn zero(&mut self) {
        for entry in self.entries.iter_mut() {
            entry.bits = 0;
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

            // PDP[0] -> PD[0] (kernel)
            pdpt_ref.entry(0).write(PageTableEntry::new(
                pd,
                PteFlags::PRESENT | PteFlags::WRITABLE,
            ));

            // Create 2MB huge pages for first 64MB (covers kernel + alloc_phys_page at 32MB)
            for i in 0..32 {
                pd_ref.entry(i).write(PageTableEntry::new(
                    i * 0x200000,
                    PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::HUGE_PAGE,
                ));
            }

            // Map LAPIC MMIO at 0xFEE00000
            // PDPT[3] covers virtual 3-4GB. Point it to the same kernel PD —
            // entries 0-3 map 0-8MB, entry 0x1F7 maps LAPIC. No conflict.
            pdpt_ref.entry(3).write(PageTableEntry::new(
                pd,
                PteFlags::PRESENT | PteFlags::WRITABLE,
            ));
            // 0xFEE00000 is in PDPT[3] range. PD index = (0xFEE00000 - 0xC0000000) / 0x200000 = 0x1F7
            pd_ref.entry(0x1F7).write(PageTableEntry::new(
                0xFEE00000,
                PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::HUGE_PAGE,
            ));
            // 0xFEC00000 is in PDPT[3] range. PD index = (0xFEC00000 - 0xC0000000) / 0x200000 = 0x1F6
            pd_ref.entry(0x1F6).write(PageTableEntry::new(
                0xFEC00000,
                PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::HUGE_PAGE,
            ));
            // 0xFEA00000 for VirtIO MMIO BAR (covers 0xFEA00000-0xFEBFFFFF)
            // PD index = (0xFEA00000 - 0xC0000000) / 0x200000 = 0x1F5
            pd_ref.entry(0x1F5).write(PageTableEntry::new(
                0xFEA00000,
                PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::HUGE_PAGE,
            ));
            // Map 0xFD000000-0xFFE00000 (VGA framebuffer + QEMU MMIO BARs)
            // PD index 0x1E8 = 0xFD000000 (VGA framebuffer)
            // PD index 0x1F0-0x1FE = 0xFE000000-0xFFE00000 (MMIO)
            for i in 0x1E8..0x1FFu32 {
                let phys = 0xC0000000usize + (i as usize) * 0x200000;
                pd_ref.entry(i as usize).write(PageTableEntry::new(
                    phys,
                    PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::HUGE_PAGE,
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
    // Allocate page for PML4 with 4096-byte alignment required by CR3.
    // Allocate extra space to handle alignment, then return the aligned address.
    let raw = crate::kernel::heap::kmalloc(4096 + 4096) as usize;
    
    if raw == 0 {
        return 0; // Allocation failed
    }
    
    // Align to 4096-byte boundary
    let pml4_virt = (raw + 4095) & !4095;
    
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

/// Physical page allocator — bump allocator after 32MB (tier pool end).
/// Returns a 4KB-aligned physical address of a fresh page, or 0 on OOM.
fn alloc_phys_page() -> usize {
    static mut NEXT_FREE: usize = 0x2000000; // Start after tier pools (32MB)
    unsafe {
        let addr = NEXT_FREE;
        NEXT_FREE += 0x1000; // 4KB page
        // Safety: don't allocate into mapped MMIO space (0xFExxxxxx)
        if addr >= 0xF0000000 {
            return 0;
        }
        // Zero the page
        let ptr = addr as *mut u8;
        for i in 0..4096 {
            core::ptr::write_volatile(ptr.add(i), 0);
        }
        addr
    }
}

/// Map a 4KB page at virtual address `virt` to a fresh physical page in the current PML4.
/// Returns true on success, false on OOM or invalid address.
pub fn map_page(virt: usize) -> bool {
    let phys = alloc_phys_page();
    if phys == 0 {
        return false;
    }

    let pml4_idx = (virt >> 39) & 0x1FF;
    let pdpt_idx = (virt >> 30) & 0x1FF;
    let pd_idx   = (virt >> 21) & 0x1FF;
    let pt_idx   = (virt >> 12) & 0x1FF;

    unsafe {
        let cr2_val: u64;
        core::arch::asm!("mov {}, cr3", out(reg) cr2_val);
        let pml4_phys = cr2_val as usize;

        let pml4 = &mut *(pml4_phys as *mut PageTable);

        // Ensure PML4 entry exists
        if !pml4.entry(pml4_idx).is_present() {
            let pdpt = PageDirectoryPointerTable::new() as *mut PageDirectoryPointerTable as usize;
            pml4.entry(pml4_idx).write(PageTableEntry::new(
                pdpt,
                PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::USER,
            ));
        }
        let pdpt = &mut *(pml4.entry(pml4_idx).address() as *mut PageDirectoryPointerTable);

        // Ensure PDPT entry exists
        if !pdpt.entry(pdpt_idx).is_present() {
            let pd = PageDirectory::new() as *mut PageDirectory as usize;
            pdpt.entry(pdpt_idx).write(PageTableEntry::new(
                pd,
                PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::USER,
            ));
        }
        let pd = &mut *(pdpt.entry(pdpt_idx).address() as *mut PageDirectory);

        // Ensure PD entry exists (not huge page)
        if !pd.entry(pd_idx).is_present() {
            let pt = PageTable::new() as *mut PageTable as usize;
            pd.entry(pd_idx).write(PageTableEntry::new(
                pt,
                PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::USER,
            ));
        }
        let pt = &mut *(pd.entry(pd_idx).address() as *mut PageTable);

        // Map the final page
        pt.entry(pt_idx).write(PageTableEntry::new(
            phys,
            PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::USER,
        ));
    }

    true
}

/// Handle a page fault. Returns true if the fault was handled, false if it should panic.
pub fn handle_page_fault(virt_addr: usize, error_code: u64) -> bool {
    // Error code bits: 0=present, 1=write, 2=user, 4=reserved_write, 5=instruction_fetch
    let was_present = error_code & 1 != 0;
    let was_write   = error_code & 2 != 0;
    let was_user    = error_code & 4 != 0;

    // Present page + write = protection fault (write to read-only page)
    if was_present && was_write {
        return false; // Can't fix protection faults
    }

    // Present page + other = just return (spurious or access bit)
    if was_present {
        return true;
    }

    // Not-present page: try to map it

    // Kernel space (high addresses >= 0xFFFF800000000000 or < 0x8000000)
    if virt_addr < 0x8000000 || virt_addr >= 0xFFFF_8000_0000_0000 {
        return false; // Kernel fault = bug
    }

    // User space: try to lazily map a page
    if map_page(virt_addr) {
        return true;
    }

    false
}

/// Duplicate PML4 for fork. Copy all 512 PML4 entries.
pub unsafe fn cow_duplicate_pml4(src_pml4: usize) -> Option<usize> {
    static mut PML4_POOL: [[u8; 4096]; 4] = [[0u8; 4096]; 4];
    static mut PML4_USED: [bool; 4] = [false, false, false, false];
    let mut new_pml4 = core::ptr::null_mut::<u8>();
    for i in 0..4 {
        if !PML4_USED[i] {
            PML4_USED[i] = true;
            new_pml4 = PML4_POOL[i].as_mut_ptr();
            break;
        }
    }
    if new_pml4.is_null() { return None; }
    core::ptr::copy_nonoverlapping(src_pml4 as *const u8, new_pml4, 4096);
    Some(new_pml4 as usize)
}

pub unsafe fn cow_handle_fault(_fault_addr: usize, _pml4: usize) -> bool {
    false
}

/// Map IOAPIC (0xFEC00000) and LAPIC (0xFEE00000) MMIO as 2MB identity pages.
pub fn map_ioapic_mmio() {
    unsafe {
        let cr3 = crate::arch::cpu::cr3() as usize;
        let pdpt_e = core::ptr::read((cr3 as *const u64).add(0));
        let pdpt = (pdpt_e & 0x000FFFFFFFFFF000) as *mut u64;
        let pdpt_entry = core::ptr::read(pdpt.add(3));
        if pdpt_entry & 1 == 0 { return; }
        let pd = (pdpt_entry & 0x000FFFFFFFFFF000) as *mut u64;

        // Map IOAPIC at 0xFEC00000 (2MB identity page)
        let ioapic_idx = (0xFEC00000usize >> 21) & 0x1FF;
        let ioapic_entry = 0xFEC00000u64 | (1 << 7) | (1 << 1) | 1;
        core::ptr::write(pd.add(ioapic_idx), ioapic_entry);

        // Map LAPIC at 0xFEE00000 (2MB identity page)
        let lapic_idx = (0xFEE00000usize >> 21) & 0x1FF;
        let lapic_entry = 0xFEE00000u64 | (1 << 7) | (1 << 1) | 1;
        core::ptr::write(pd.add(lapic_idx), lapic_entry);

        // Invalidate TLB for both regions
        core::arch::asm!("invlpg [{}]", in(reg) 0xFEC00000usize);
        core::arch::asm!("invlpg [{}]", in(reg) 0xFEE00000usize);
    }
}
