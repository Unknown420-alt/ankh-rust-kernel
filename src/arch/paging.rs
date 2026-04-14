//! Page table structures

pub mod flags {
    pub const PRESENT: u64 = 1 << 0;
    pub const WRITABLE: u64 = 1 << 1;
    pub const USER_ACCESSIBLE: u64 = 1 << 2;
    pub const KERNEL: u64 = PRESENT | WRITABLE;
}

#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct Pte(u64);

impl Pte {
    pub fn new(addr: u64, flags: u64) -> Self {
        Pte((addr & 0x000FFFFFFFFFF000) | flags)
    }

    pub fn address(&self) -> u64 {
        self.0 & 0x000FFFFFFFFFF000
    }

    pub fn is_present(&self) -> bool {
        (self.0 & flags::PRESENT) != 0
    }
}

#[repr(transparent)]
pub struct Pde(u64);

impl Pde {
    pub fn new(addr: u64, flags: u64) -> Self {
        Pde((addr & 0x000FFFFFFFFFF000) | flags)
    }
}

#[repr(transparent)]
pub struct Pml4e(u64);

impl Pml4e {
    pub fn new(addr: u64, flags: u64) -> Self {
        Pml4e((addr & 0x000FFFFFFFFFF000) | flags)
    }
}
