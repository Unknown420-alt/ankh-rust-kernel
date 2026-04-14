//! Global Descriptor Table (GDT) implementation

#[derive(Clone, Copy)]
#[repr(C)]
pub struct GdtEntry {
    limit_low: u16,
    base_low: u16,
    base_middle: u8,
    access: u8,
    granularity: u8,
    base_high: u8,
}

impl GdtEntry {
    pub fn new(base: u32, limit: u32, access: u8, granularity: u8) -> Self {
        GdtEntry {
            limit_low: (limit & 0xFFFF) as u16,
            base_low: (base & 0xFFFF) as u16,
            base_middle: ((base >> 16) & 0xFF) as u8,
            access,
            granularity,
            base_high: ((base >> 24) & 0xFF) as u8,
        }
    }

    pub fn null() -> Self {
        GdtEntry::new(0, 0, 0, 0)
    }

    pub fn code_segment(base: u32, limit: u32, dpl: u8) -> Self {
        let access = 0x9A | (dpl << 5);
        let granularity = (0xA0 | ((limit >> 16) & 0x0F)) as u8;
        GdtEntry::new(base, limit, access, granularity)
    }

    pub fn data_segment(base: u32, limit: u32, dpl: u8) -> Self {
        let access = 0x92 | (dpl << 5);
        let granularity = (0xA0 | ((limit >> 16) & 0x0F)) as u8;
        GdtEntry::new(base, limit, access, granularity)
    }
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct GdtDescriptor {
    limit: u16,
    base: u64,
}

impl GdtDescriptor {
    pub fn new(gdt: &[GdtEntry]) -> Self {
        GdtDescriptor {
            limit: (gdt.len() * core::mem::size_of::<GdtEntry>() - 1) as u16,
            base: gdt.as_ptr() as u64,
        }
    }
}

pub struct Gdt {
    entries: [GdtEntry; 5],
}

impl Gdt {
    pub fn new() -> Self {
        Gdt {
            entries: [GdtEntry::null(); 5],
        }
    }

    pub fn init(&mut self) {
        self.entries[0] = GdtEntry::null();
        self.entries[1] = GdtEntry::code_segment(0, 0xFFFFF, 0);
        self.entries[2] = GdtEntry::data_segment(0, 0xFFFFF, 0);
        self.entries[3] = GdtEntry::code_segment(0, 0xFFFFF, 3);
        self.entries[4] = GdtEntry::data_segment(0, 0xFFFFF, 3);
    }

    pub fn descriptor(&self) -> GdtDescriptor {
        GdtDescriptor {
            limit: (self.entries.len() * core::mem::size_of::<GdtEntry>() - 1) as u16,
            base: self.entries.as_ptr() as u64,
        }
    }
}

impl Default for Gdt {
    fn default() -> Self {
        Self::new()
    }
}

pub unsafe fn load_gdt(gdt: &GdtDescriptor) {
    core::arch::asm!("lgdt [{}]", in(reg) gdt);
}
