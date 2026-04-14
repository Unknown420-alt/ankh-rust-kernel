//! Task State Segment (TSS) for user mode transitions

use core::mem::size_of;

#[derive(Clone, Copy)]
#[repr(C, packed)]
pub struct TssEntry {
    pub reserved: u32,
    pub rsp0: u64,
    pub rsp1: u64,
    pub rsp2: u64,
    pub reserved2: u64,
    pub ist1: u64,
    pub ist2: u64,
    pub ist3: u64,
    pub ist4: u64,
    pub ist5: u64,
    pub ist6: u64,
    pub ist7: u64,
    pub reserved3: u64,
    pub reserved4: u16,
    pub iopb_offset: u16,
}

impl TssEntry {
    pub const fn new() -> Self {
        TssEntry {
            reserved: 0,
            rsp0: 0,
            rsp1: 0,
            rsp2: 0,
            reserved2: 0,
            ist1: 0,
            ist2: 0,
            ist3: 0,
            ist4: 0,
            ist5: 0,
            ist6: 0,
            ist7: 0,
            reserved3: 0,
            reserved4: 0,
            iopb_offset: size_of::<TssEntry>() as u16,
        }
    }

    pub fn set_rsp0(&mut self, rsp: u64) {
        self.rsp0 = rsp;
    }
}

pub static mut TSS: TssEntry = TssEntry::new();

pub fn init() {
    use crate::kernel::io::early_print;

    unsafe {
        TSS.set_rsp0(0xFFFF_FF00);
    }

    early_print("[OK] TSS initialized\n");
}
