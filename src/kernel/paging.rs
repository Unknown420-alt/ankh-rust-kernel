//! Virtual Memory / Paging

use core::ops::BitOr;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use crate::kernel::heap::kfree;

// Fork PML4 pool: pre-allocated 4 pages for cow_duplicate_pml4.
// Used instead of kmalloc to guarantee availability during fork.
const PML4_POOL_COUNT: usize = 4;
static mut PML4_POOL: [[u8; 4096]; PML4_POOL_COUNT] = [[0u8; 4096]; 4];
static mut PML4_POOL_USED: [bool; PML4_POOL_COUNT] = [false; 4];

/// Check if an address falls within the fork PML4 pool and return its index.
fn pml4_pool_index(addr: usize) -> Option<usize> {
    unsafe {
        let pool_start = PML4_POOL.as_ptr() as usize;
        let pool_size = core::mem::size_of_val(&PML4_POOL);
        let pool_end = pool_start + pool_size;
        if addr >= pool_start && addr < pool_end {
            let offset = addr - pool_start;
            if offset % 4096 == 0 {
                let idx = offset / 4096;
                if idx < PML4_POOL_COUNT {
                    return Some(idx);
                }
            }
        }
    }
    None
}

/// Free a pool-allocated PML4. Marks the slot as unused so it can be reused.
/// Returns true if the address was a pool entry (now freed), false otherwise.
unsafe fn free_pool_pml4(cr3: usize) -> bool {
    if let Some(idx) = pml4_pool_index(cr3) {
        PML4_POOL_USED[idx] = false;
        true
    } else {
        false
    }
}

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

    pub fn flags(&self) -> PteFlags {
        PteFlags { bits: self.bits }
    }

    pub fn set_flags(&mut self, flags: PteFlags) {
        self.bits = (self.bits & 0x000FFFFFFFFFF000) | flags.bits();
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
    pub fn new() -> Option<&'static mut PageTable> {
        let aligned = crate::kernel::heap::kmalloc_aligned(4096, 4096);
        if aligned.is_null() {
            None
        } else {
            let pt = aligned as *mut PageTable;
            unsafe {
                (*pt).zero();
                Some(&mut *pt)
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
    pub fn new() -> Option<&'static mut PageDirectoryPointerTable> {
        let aligned = crate::kernel::heap::kmalloc_aligned(4096, 4096);
        if aligned.is_null() {
            None
        } else {
            let pt = aligned as *mut PageDirectoryPointerTable;
            unsafe { Some(&mut *pt) }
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
    pub fn new() -> Option<&'static mut PageDirectory> {
        let aligned = crate::kernel::heap::kmalloc_aligned(4096, 4096);
        if aligned.is_null() {
            None
        } else {
            let pd = aligned as *mut PageDirectory;
            unsafe {
                (*pd).zero();
                Some(&mut *pd)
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
        // Allocate tables — unwrap Option from heap allocation
        let pml4 = PageTable::new().expect("PML4 alloc failed") as *mut PageTable as usize;
        let pdpt = PageDirectoryPointerTable::new().expect("PDPT alloc failed") as *mut PageDirectoryPointerTable as usize;
        let pd = PageDirectory::new().expect("PD alloc failed") as *mut PageDirectory as usize;
        let pd_user = PageDirectory::new().expect("PD user alloc failed") as *mut PageDirectory as usize;
        // Separate PD for MMIO mappings (PDPT[3] range 3-4GB) to avoid
        // corrupting identity-mapped entries in pd.
        let pd_mmio = PageDirectory::new().expect("PD mmio alloc failed") as *mut PageDirectory as usize;
        // Separate PD for ACPI region (PDPT[1] range: 1GB-2GB)
        let pd_acpi = PageDirectory::new().expect("PD acpi alloc failed") as *mut PageDirectory as usize;

        unsafe {
            // Get references
            let pml4_ref = &mut *(pml4 as *mut PageTable);
            let pdpt_ref = &mut *(pdpt as *mut PageDirectoryPointerTable);
            let pd_ref = &mut *(pd as *mut PageDirectory);
            let pd_user_ref = &mut *(pd_user as *mut PageDirectory);
            let pd_mmio_ref = &mut *(pd_mmio as *mut PageDirectory);
            let pd_acpi_ref = &mut *(pd_acpi as *mut PageDirectory);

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

	            // Create 2MB huge pages for first 1GB (covers kernel + alloc_phys_page at 32MB
	            // + ACPI/BIOS tables which can live anywhere in low memory, e.g. RSDT at 0xFFE2335)
	            // W^X enforcement: kernel code lives in the first 2MB (0x100000 entry).
	            // PD[0] must be executable (kernel .text), so no NO_EXECUTE.
	            // PD[1+] are data/heap and must NOT be executable.
	            pd_ref.entry(0).write(PageTableEntry::new(
	                0 * 0x200000,
	                PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::HUGE_PAGE,
	            ));
	            for i in 1..512 {
	                pd_ref.entry(i).write(PageTableEntry::new(
	                    i * 0x200000,
	                    PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::HUGE_PAGE | PteFlags::NO_EXECUTE,
	                ));
	            }

            // Map MMIO region (3-4GB) using a separate PD to avoid corrupting
            // identity-mapped entries in pd.
            pdpt_ref.entry(3).write(PageTableEntry::new(
                pd_mmio,
                PteFlags::PRESENT | PteFlags::WRITABLE,
            ));
            // 0xFEE00000 is in PDPT[3] range. PD index = (0xFEE00000 - 0xC0000000) / 0x200000 = 0x1F7
            pd_mmio_ref.entry(0x1F7).write(PageTableEntry::new(
                0xFEE00000,
                PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::HUGE_PAGE,
            ));
            // 0xFEC00000 is in PDPT[3] range. PD index = (0xFEC00000 - 0xC0000000) / 0x200000 = 0x1F6
            pd_mmio_ref.entry(0x1F6).write(PageTableEntry::new(
                0xFEC00000,
                PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::HUGE_PAGE,
            ));
            // 0xFEA00000 for VirtIO MMIO BAR (covers 0xFEA00000-0xFEBFFFFF)
            // PD index = (0xFEA00000 - 0xC0000000) / 0x200000 = 0x1F5
            pd_mmio_ref.entry(0x1F5).write(PageTableEntry::new(
                0xFEA00000,
                PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::HUGE_PAGE,
            ));
            // Map 0xFD000000-0xFFE00000 (VGA framebuffer + QEMU MMIO BARs)
            // PD index 0x1E8 = 0xFD000000 (VGA framebuffer)
            // PD index 0x1F0-0x1FE = 0xFE000000-0xFFE00000 (MMIO)
            for i in 0x1E8..0x1FFu32 {
                let phys = 0xC0000000usize + (i as usize) * 0x200000;
                pd_mmio_ref.entry(i as usize).write(PageTableEntry::new(
                    phys,
                    PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::HUGE_PAGE,
                ));
            }

            // Map ACPI region (PDPT[1] range: 1GB-2GB) at 0x7FE00000
            pdpt_ref.entry(1).write(PageTableEntry::new(
                pd_acpi,
                PteFlags::PRESENT | PteFlags::WRITABLE,
            ));
            // PD index = (0x7FE00000 - 0x40000000) / 0x200000 = 0x1F7
            pd_acpi_ref.entry(0x1F7).write(PageTableEntry::new(
                0x7FE00000,
                PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::HUGE_PAGE,
            ));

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
    let pml4_virt = crate::kernel::heap::kmalloc_aligned(4096, 4096) as usize;
    if pml4_virt == 0 {
        return 0;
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

    // Track freed page table addresses to prevent double-free when
    // two PML4 entries share the same page table.
    let mut freed: [usize; 16] = [0; 16];
    let mut freed_count = 0;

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
                // Non-huge entry: free only heap-allocated page table pages
                if addr >= 0x400000 && addr < 0x800000 && (addr & 0xFFF) == 0 {
                    // Check if already freed (shared page table)
                    let mut already_freed = false;
                    for j in 0..freed_count {
                        if freed[j] == addr {
                            already_freed = true;
                            break;
                        }
                    }
                    if !already_freed && freed_count < 16 {
                        freed[freed_count] = addr;
                        freed_count += 1;
                        kfree(addr as *mut u8);
                    }
                }
            }
        }
    }

    // Free the PML4 page itself (kmalloc'd by create_process_pml4)
    if !free_pool_pml4(cr3) {
        kfree(cr3 as *mut u8);
    }

    crate::kernel::io::early_print("[PAGING] Destroyed process PML4: ");
    crate::kernel::io::early_print_hex(cr3);
    crate::kernel::io::early_print("\n");
}

/// Physical page allocator â bump allocator after 32MB (tier pool end).
/// Returns a 4KB-aligned physical address of a fresh page, or 0 on OOM.
fn alloc_phys_page() -> usize {
    static mut NEXT_FREE: usize = 0x2000000; // Start after tier pools (32MB)
    const PHYS_ALLOC_LIMIT: usize = 0x8000000; // 128MB safe upper bound
    unsafe {
        let addr = NEXT_FREE;
        NEXT_FREE += 0x1000; // 4KB page
        // Don't allocate past the limit or into MMIO space
        if addr >= PHYS_ALLOC_LIMIT || addr >= 0xF0000000 {
            return 0;
        }
        // Zero the page
        let ptr = addr as *mut u8;
        for i in 0..4096 {
            core::ptr::write_volatile(ptr.add(i), 0);
        }
        crate::kernel::perfcounters::PERF.inc_pclaim();
        addr
    }
}

// Reentrancy guard: prevents infinite loop when a page fault handler triggers another fault.
static PF_RECURSE: AtomicBool = AtomicBool::new(false);

// User page allocation counter and limit.
// Prevents OOM via user-triggered page faults (C2).
// Each user page fault that maps a new page increments this counter.
const USER_PAGE_LIMIT: usize = 1024;
static USER_PAGE_COUNT: AtomicUsize = AtomicUsize::new(0);

const EMERGENCY_PAGES: usize = 4;
#[repr(align(4096))]
struct EmergencyPages([u8; 4096 * EMERGENCY_PAGES]);
static EMERGENCY_POOL: EmergencyPages = EmergencyPages([0u8; 4096 * EMERGENCY_PAGES]);
static EMERGENCY_NEXT: AtomicUsize = AtomicUsize::new(0);

fn emergency_alloc_phys() -> usize {
    let idx = EMERGENCY_NEXT.fetch_add(1, Ordering::SeqCst);
    if idx >= EMERGENCY_PAGES {
        return 0;
    }
    let page = &EMERGENCY_POOL.0[idx * 4096] as *const u8 as usize;
    unsafe {
        core::ptr::write_bytes(page as *mut u8, 0, 4096);
    }
    page
}

/// Map a 4KB page at virtual address `virt` to a fresh physical page in the current PML4.
/// Returns true on success, false on OOM or invalid address.
pub fn map_page(virt: usize) -> bool {
    // Enforce user page allocation limit to prevent OOM
    if USER_PAGE_COUNT.load(Ordering::Relaxed) >= USER_PAGE_LIMIT {
        return false;
    }
    let phys = alloc_phys_page();
    if phys == 0 {
        return false;
    }
    if map_page_at(virt, phys) {
        USER_PAGE_COUNT.fetch_add(1, Ordering::Relaxed);
        true
    } else {
        false
    }
}

/// Map `virt` to the provided physical address `phys` (page-table walk only).
fn map_page_at(virt: usize, phys: usize) -> bool {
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
            let pdpt = PageDirectoryPointerTable::new().expect("PDPT alloc failed") as *mut PageDirectoryPointerTable as usize;
            pml4.entry(pml4_idx).write(PageTableEntry::new(
                pdpt,
                PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::USER,
            ));
        }
        let pdpt = &mut *(pml4.entry(pml4_idx).address() as *mut PageDirectoryPointerTable);

        // Ensure PDPT entry exists
        if !pdpt.entry(pdpt_idx).is_present() {
            let pd = PageDirectory::new().expect("PD alloc failed") as *mut PageDirectory as usize;
            pdpt.entry(pdpt_idx).write(PageTableEntry::new(
                pd,
                PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::USER,
            ));
        }
        let pd = &mut *(pdpt.entry(pdpt_idx).address() as *mut PageDirectory);

        // Ensure PD entry exists (not huge page)
        if !pd.entry(pd_idx).is_present() {
            let pt = PageTable::new().expect("PT alloc failed") as *mut PageTable as usize;
            pd.entry(pd_idx).write(PageTableEntry::new(
                pt,
                PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::USER,
            ));
        }
        let pt = &mut *(pd.entry(pd_idx).address() as *mut PageTable);

        // Map the final page â writable data pages must not be executable (E14)
        pt.entry(pt_idx).write(PageTableEntry::new(
            phys,
            PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::USER | PteFlags::NO_EXECUTE,
        ));
    }

    true
}

/// Handle a page fault. Returns true if the fault was handled, false if it should panic.
pub fn handle_page_fault(virt_addr: usize, error_code: u64) -> bool {
    // Reentrancy guard â if kmalloc/alloc_phys_page inside the handler triggers
    // another fault, use the emergency pool instead of recursing infinitely.
    if PF_RECURSE.swap(true, Ordering::SeqCst) {
        let phys = emergency_alloc_phys();
        if phys == 0 {
            PF_RECURSE.store(false, Ordering::SeqCst);
            return false;
        }
        let result = map_page_at(virt_addr, phys);
        PF_RECURSE.store(false, Ordering::SeqCst);
        return result;
    }

    let result = handle_pf_impl(virt_addr, error_code);

    PF_RECURSE.store(false, Ordering::SeqCst);
    result
}

fn handle_pf_impl(virt_addr: usize, error_code: u64) -> bool {
    let was_present = error_code & 1 != 0;
    let was_write   = error_code & 2 != 0;

    if was_present && was_write {
        return false;
    }

    if was_present {
        // Page was present but fault was not a write => real access violation
        // (e.g., NX execute, supervisor page read from user mode).
        // Do NOT silently handle  return false to propagate the fault.
        return false;
    }

    if virt_addr < 0x8000000 || virt_addr >= 0xFFFF_8000_0000_0000 {
        return false;
    }

    if map_page(virt_addr) {
        return true;
    }

    false
}

/// Duplicate PML4 for fork. Shallow copy of all 512 PML4 entries.
/// NOTE: Parent and child share underlying page tables. True copy-on-write
/// requires clearing write bits on shared entries and handling page faults.
pub unsafe fn cow_duplicate_pml4(src_pml4: usize) -> Option<usize> {
    let mut new_pml4 = core::ptr::null_mut::<u8>();
    for i in 0..PML4_POOL_COUNT {
        if !PML4_POOL_USED[i] {
            PML4_POOL_USED[i] = true;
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
