//! Global Descriptor Table (GDT) implementation
//! x86_64 GDT with TSS descriptor support for user mode and IST

/// GDT selector constants
pub const KERNEL_CS: u16 = 0x08;
pub const KERNEL_DS: u16 = 0x10;
pub const USER_CS: u16 = 0x18; // Index 3, RPL will be ORed by caller
pub const USER_DS: u16 = 0x20; // Index 4, RPL will be ORed by caller
pub const TSS_SELECTOR: u16 = 0x28; // Index 5 (2 consecutive entries)

/// User-mode selector with RPL=3
pub const USER_CS_RPL3: u16 = USER_CS | 3; // 0x1B
pub const USER_DS_RPL3: u16 = USER_DS | 3; // 0x23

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

    pub const fn null() -> Self {
        GdtEntry {
            limit_low: 0,
            base_low: 0,
            base_middle: 0,
            access: 0,
            granularity: 0,
            base_high: 0,
        }
    }

    pub fn code_segment(base: u32, limit: u32, dpl: u8) -> Self {
        let access = 0x9A | (dpl << 5);
        // x86_64: G=1, D=0, L=1, AVL=0 => upper nibble 0xA
        let granularity = (0xA0 | ((limit >> 16) & 0x0F)) as u8;
        GdtEntry::new(base, limit, access, granularity)
    }

    pub fn data_segment(base: u32, limit: u32, dpl: u8) -> Self {
        let access = 0x92 | (dpl << 5);
        // x86_64 data: G=1, D=0, L=0, AVL=0 => upper nibble 0xA
        let granularity = (0xA0 | ((limit >> 16) & 0x0F)) as u8;
        GdtEntry::new(base, limit, access, granularity)
    }
}

#[derive(Clone, Copy)]
#[repr(C, packed)]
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
    entries: [GdtEntry; 7],
}

impl Gdt {
    pub const fn new() -> Self {
        Gdt {
            entries: [GdtEntry::null(); 7],
        }
    }

    pub fn init(&mut self) {
        self.entries[0] = GdtEntry::null();
        self.entries[1] = GdtEntry::code_segment(0, 0xFFFFF, 0); // 0x08: Kernel code ring 0
        self.entries[2] = GdtEntry::data_segment(0, 0xFFFFF, 0); // 0x10: Kernel data ring 0
        self.entries[3] = GdtEntry::code_segment(0, 0xFFFFF, 3); // 0x18: User code ring 3
        self.entries[4] = GdtEntry::data_segment(0, 0xFFFFF, 3); // 0x20: User data ring 3
        // entries[5] and [6] are TSS descriptor - left zeroed until set_tss is called
    }

    /// Set the TSS descriptor at entries 5-6 (selector 0x28)
    /// On x86_64, a TSS descriptor occupies 2 consecutive GDT entries (16 bytes)
    pub fn set_tss(&mut self, base: u64, limit: u32) {
        // First descriptor (lower 8 bytes)
        self.entries[5] = GdtEntry {
            limit_low: (limit & 0xFFFF) as u16,
            base_low: (base & 0xFFFF) as u16,
            base_middle: ((base >> 16) & 0xFF) as u8,
            access: 0x89, // Present, DPL=0, system segment, available 64-bit TSS (type=1001)
            granularity: ((limit >> 16) & 0x0F) as u8, // G=0 (byte granularity for TSS)
            base_high: ((base >> 24) & 0xFF) as u8,
        };
        // Second descriptor (upper 8 bytes): base[63:32] + reserved (zero)
        self.entries[6] = GdtEntry {
            limit_low: (base >> 32) as u16, // Base[47:32]
            base_low: (base >> 48) as u16, // Base[63:48]
            base_middle: 0,                // Reserved
            access: 0,                     // Reserved
            granularity: 0,                // Reserved
            base_high: 0,                  // Reserved
        };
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

/// Global GDT instance
pub static mut GDT: Gdt = Gdt::new();

/// Initialize and load the GDT
pub fn init() {
    unsafe {
        GDT.init();
        let desc = GDT.descriptor();
        load_gdt(&desc);
        // Reload segment registers after GDT change.
        // CS is reloaded via far return; data segments are written directly.
        // Uses explicit registers: cx=CS selector, ax=DS selector, dx=scratch.
        core::arch::asm!(
            "pushq %rcx",
            "leaq 1f(%rip), %rdx",
            "pushq %rdx",
            "lretq",
            "1:",
            "movw %ax, %ds",
            "movw %ax, %es",
            "movw %ax, %fs",
            "movw %ax, %gs",
            "movw %ax, %ss",
            in("cx") KERNEL_CS as u64,
            in("ax") KERNEL_DS as u16,
            out("dx") _,
            options(att_syntax)
        );
    }
}

/// Set the TSS descriptor in the GDT and load the TSS via LTR
pub fn tss_install(base: u64, limit: u32) {
    unsafe {
        GDT.set_tss(base, limit);
        // Reload GDT descriptor (lgdt) so the CPU sees the updated TSS entries.
        // Without this, the TSS segment selector (0x28) points to stale data.
        let desc = GDT.descriptor();
        load_gdt(&desc);
        load_tss();

        // Far jump to flush GDT/segment cache after TSS load.
        // Some CPUs cache the GDT internally and need a far jump to flush.
        core::arch::asm!(
            "pushq %rcx",
            "leaq 1f(%rip), %rdx",
            "pushq %rdx",
            "lretq",
            "1:",
            in("cx") 0x08u64,
            out("dx") _,
            options(att_syntax)
        );
    }
}

/// Load the GDT using lgdt
pub unsafe fn load_gdt(gdt: &GdtDescriptor) {
    core::arch::asm!("lgdt [{}]", in(reg) gdt, options(nostack, preserves_flags));
}

/// Load the TSS via LTR instruction (privileged, ring 0 only)
pub unsafe fn load_tss() {
    core::arch::asm!("ltr {0:x}", in(reg) TSS_SELECTOR, options(nostack, preserves_flags));
}
