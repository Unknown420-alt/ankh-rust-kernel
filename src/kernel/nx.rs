//! NX (No-Execute) bit enforcement
//! Prevents code execution on stack and heap pages

use crate::kernel::paging::{PageTableEntry, PteFlags};

/// Mark a page table entry as non-executable
pub fn mark_nx(entry: &mut PageTableEntry) {
    entry.set_flags(entry.flags() | PteFlags::NO_EXECUTE);
}

/// Check if a page table entry is non-executable
pub fn is_nx(entry: &PageTableEntry) -> bool {
    entry.flags().bits() & PteFlags::NO_EXECUTE.bits() != 0
}

/// Check if a page is executable (NX bit NOT set)
pub fn is_executable(entry: &PageTableEntry) -> bool {
    !is_nx(entry)
}
