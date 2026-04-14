//! Primitive types and constants

/// Physical address type
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct PhysAddr(pub u64);

/// Virtual address type
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct VirtAddr(pub u64);

/// Pointer-sized address
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct PAddr(pub usize);

impl PhysAddr {
    pub const fn new(addr: u64) -> Self {
        PhysAddr(addr)
    }
    
    pub fn as_u64(self) -> u64 {
        self.0
    }
    
    pub fn as_ptr<T>(self) -> *const T {
        self.0 as *const T
    }
    
    pub fn as_mut_ptr<T>(self) -> *mut T {
        self.0 as *mut T
    }
    
    pub fn page_offset(self) -> u64 {
        self.0 & 0xFFF
    }
    
    pub fn page_number(self) -> u64 {
        self.0 >> 12
    }
}

impl VirtAddr {
    pub const fn new(addr: u64) -> Self {
        VirtAddr(addr)
    }
    
    pub fn as_u64(self) -> u64 {
        self.0
    }
    
    pub fn as_ptr<T>(self) -> *const T {
        self.0 as *const T
    }
    
    pub fn as_mut_ptr<T>(self) -> *mut T {
        self.0 as *mut T
    }
    
    pub fn page_offset(self) -> u64 {
        self.0 & 0xFFF
    }
    
    pub fn page_number(self) -> u64 {
        self.0 >> 12
    }
    
    pub fn is_canonical(self) -> bool {
        let addr = self.0;
        // 48-bit canonical addresses: upper 16 bits are all 0 or all 1
        (addr >> 48) == 0 || (addr >> 48) == 0xFFFF
    }
}

impl PAddr {
    pub fn new(addr: usize) -> Self {
        PAddr(addr)
    }
    
    pub fn as_usize(self) -> usize {
        self.0
    }
    
    pub fn as_ptr<T>(self) -> *const T {
        self.0 as *const T
    }
    
    pub fn as_mut_ptr<T>(self) -> *mut T {
        self.0 as *mut T
    }
}

/// Page size constants
pub mod page {
    pub const SIZE_4KB: usize = 4096;
    pub const SIZE_2MB: usize = 2 * 1024 * 1024;
    pub const SIZE_1GB: usize = 1024 * 1024 * 1024;
    
    pub const SHIFT_4KB: u64 = 12;
    pub const SHIFT_2MB: u64 = 21;
    pub const SHIFT_1GB: u64 = 30;
    
    pub const MASK_4KB: u64 = !(SIZE_4KB as u64 - 1);
    pub const MASK_2MB: u64 = !(SIZE_2MB as u64 - 1);
    pub const MASK_1GB: u64 = !(SIZE_1GB as u64 - 1);
}

/// Virtual memory layout constants
pub mod vmem {
    pub const KERNEL_BASE: u64 = 0xFFFF800000000000;
    pub const USER_BASE: u64 = 0x00007FFF_FFFF_FFFF;
    
    pub const KERNEL_CODE_START: u64 = 0xFFFF800000000000;
    pub const KERNEL_CODE_END: u64 = 0xFFFF800000100000;
    
    pub const KERNEL_DATA_START: u64 = 0xFFFF800000100000;
    pub const KERNEL_DATA_END: u64 = 0xFFFF800000200000;
    
    pub const KERNEL_HEAP_START: u64 = 0xFFFF800000200000;
    pub const KERNEL_HEAP_SIZE: u64 = 128 * 1024 * 1024; // 128 MB
    pub const KERNEL_HEAP_END: u64 = KERNEL_HEAP_START + KERNEL_HEAP_SIZE;
    
    pub const DIRECT_MAP_BASE: u64 = 0xFFFF880000000000;
}

/// Physical memory layout
pub mod pmem {
    pub const KERNEL_LOAD: u64 = 0x100000; // 1 MB
    pub const INITIAL_STACK: u64 = 0x200000; // 2 MB
    pub const INITIAL_PAGE_TABLES: u64 = 0x300000; // 3 MB
    pub const BOOT_INFO: u64 = 0x400000; // 4 MB
}

/// CPU feature flags
pub mod cpu_flags {
    pub const FLAG_PRESENT: u64 = 1 << 0;
    pub const FLAG_RW: u64 = 1 << 1;
    pub const FLAG_USER: u64 = 1 << 2;
    pub const FLAG_WRITE_THROUGH: u64 = 1 << 3;
    pub const FLAG_CACHE_DISABLE: u64 = 1 << 4;
    pub const FLAG_ACCESSED: u64 = 1 << 5;
    pub const FLAG_DIRTY: u64 = 1 << 6;
    pub const FLAG_LARGE_PAGE: u64 = 1 << 7;
    pub const FLAG_GLOBAL: u64 = 1 << 8;
    pub const FLAG_NO_EXECUTE: u64 = 1 << 63;
}

/// IDT gate types
pub mod idt {
    pub const GATE_INTERRUPT: u8 = 0xE;
    pub const GATE_TRAP: u8 = 0xF;
    pub const DPL_RING0: u8 = 0;
    pub const DPL_RING3: u8 = 3;
    pub const PRESENT: u8 = 0x80;
}

/// GDT selectors
pub mod gdt {
    pub const KERNEL_CODE: u16 = 0x08;
    pub const KERNEL_DATA: u16 = 0x10;
    pub const USER_CODE: u16 = 0x18;
    pub const USER_DATA: u16 = 0x20;
    pub const TSS: u16 = 0x28;
}

/// System call numbers
pub mod syscall {
    pub const TASK_CREATE: u64 = 0;
    pub const TASK_EXIT: u64 = 1;
    pub const TASK_YIELD: u64 = 2;
    pub const TASK_WAIT: u64 = 3;
    pub const TASK_SET_PRIORITY: u64 = 4;
    pub const TASK_GET_ID: u64 = 5;
    
    pub const MAP: u64 = 64;
    pub const UNMAP: u64 = 65;
    pub const PROTECT: u64 = 66;
    pub const MEM_INFO: u64 = 67;
    
    pub const IPC_SEND: u64 = 128;
    pub const IPC_RECV: u64 = 129;
    pub const IPC_CALL: u64 = 130;
    pub const IPC_REPLY: u64 = 131;
    
    pub const CAP_GRANT: u64 = 192;
    pub const CAP_REVOKE: u64 = 193;
    pub const CAP_DUPLICATE: u64 = 194;
    
    pub const TENSOR_BIND: u64 = 320;
    pub const ACCELERATOR_GET: u64 = 321;
    pub const MEMORY_BANDWIDTH: u64 = 322;
    
    pub const DEBUG_WRITE: u64 = 480;
    pub const DEBUG_READ: u64 = 481;
}

/// MSR addresses
pub mod msr {
    pub const IA32_APIC_BASE: u32 = 0x1B;
    pub const IA32_EFER: u32 = 0xC0000080;
    pub const IA32_STAR: u32 = 0xC0000081;
    pub const IA32_LSTAR: u32 = 0xC0000082;
    pub const IA32_FMASK: u32 = 0xC0000084;
    pub const IA32_KERNEL_GS_BASE: u32 = 0xC0000102;
    pub const IA32_TSC_AUX: u32 = 0xC0000103;
    
    // Per-CPU
    pub const IA32_FS_BASE: u32 = 0xC0000100;
    pub const IA32_GS_BASE: u32 = 0xC0000101;
}
