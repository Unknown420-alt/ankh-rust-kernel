//! Interrupt Descriptor Table - Full implementation

pub mod exceptions {
    pub const DIVIDE_ERROR: u8 = 0;
    pub const DEBUG: u8 = 1;
    pub const NMI: u8 = 2;
    pub const BREAKPOINT: u8 = 3;
    pub const OVERFLOW: u8 = 4;
    pub const BOUND_RANGE: u8 = 5;
    pub const INVALID_OPCODE: u8 = 6;
    pub const DEVICE_NA: u8 = 7;
    pub const DOUBLE_FAULT: u8 = 8;
    pub const COPROCESSOR: u8 = 9;
    pub const INVALID_TSS: u8 = 10;
    pub const SEGMENT_NP: u8 = 11;
    pub const STACK_FAULT: u8 = 12;
    pub const GENERAL_PROT: u8 = 13;
    pub const PAGE_FAULT: u8 = 14;
    pub const FLOAT_POINT: u8 = 16;
    pub const ALIGNMENT: u8 = 17;
    pub const MACHINE_CHECK: u8 = 18;
    pub const SIMD: u8 = 19;
}

pub mod idt {
    #[derive(Clone, Copy)]
    #[repr(C, packed)]
    pub struct IdtEntry {
        pub offset_low: u16,
        pub selector: u16,
        pub ist: u8,
        pub type_attr: u8,
        pub offset_mid: u16,
        pub offset_high: u32,
        pub reserved: u32,
    }

    impl IdtEntry {
        pub fn new(offset: u64, selector: u16, ist: u8) -> Self {
            IdtEntry {
                offset_low: offset as u16,
                selector,
                ist,
                type_attr: 0x8E,
                offset_mid: (offset >> 16) as u16,
                offset_high: (offset >> 32) as u32,
                reserved: 0,
            }
        }

        pub const fn absent() -> Self {
            IdtEntry {
                offset_low: 0,
                selector: 0,
                ist: 0,
                type_attr: 0,
                offset_mid: 0,
                offset_high: 0,
                reserved: 0,
            }
        }
    }

    #[repr(C, packed)]
    pub struct IdtPtr {
        pub limit: u16,
        pub base: u64,
    }

    #[inline]
    pub unsafe fn load(idt: &IdtPtr) {
        core::arch::asm!("lidt [{}]", in(reg) idt);
    }
}

static mut IDT: [idt::IdtEntry; 256] = [idt::IdtEntry::absent(); 256];

extern "C" fn isr0() {
    unsafe { crate::arch::isr::isr_timer() };
}
extern "C" fn isr1() {
    unsafe { crate::arch::isr::isr_keyboard() };
}
extern "C" fn isr2() {
    unsafe {
        crate::arch::isr::isr_cascade();
    }
}
extern "C" fn isr3() {
    unsafe {
        crate::arch::isr::isr_com2();
    }
}
extern "C" fn isr4() {
    unsafe {
        crate::arch::isr::isr_com1();
    }
}
extern "C" fn isr5() {
    unsafe {
        crate::arch::isr::isr_lpt2();
    }
}
extern "C" fn isr6() {
    unsafe {
        crate::arch::isr::isr_floppy();
    }
}
extern "C" fn isr7() {
    unsafe {
        crate::arch::isr::isr_lpt1();
    }
}
extern "C" fn isr8() {
    unsafe {
        crate::arch::isr::isr_rtc();
    }
}
extern "C" fn isr9() {
    unsafe {
        crate::arch::isr::isr_pci();
    }
}
extern "C" fn isr10() {
    unsafe {
        crate::arch::isr::isr_spare1();
    }
}
extern "C" fn isr11() {
    unsafe {
        crate::arch::isr::isr_spare2();
    }
}
extern "C" fn isr12() {
    unsafe {
        crate::arch::isr::isr_ps2mouse();
    }
}
extern "C" fn isr13() {
    unsafe {
        crate::arch::isr::isr_fpu();
    }
}
extern "C" fn isr14() {
    unsafe {
        crate::arch::isr::isr_ide1();
    }
}
extern "C" fn isr15() {
    unsafe {
        crate::arch::isr::isr_ide2();
    }
}

extern "C" fn exc_divide() {
    unsafe {
        crate::arch::isr::isr_divide_error();
    }
}
extern "C" fn exc_debug() {
    unsafe {
        crate::arch::isr::isr_debug();
    }
}
extern "C" fn exc_nmi() {
    unsafe {
        crate::arch::isr::isr_nmi();
    }
}
extern "C" fn exc_breakpoint() {
    unsafe {
        crate::arch::isr::isr_breakpoint();
    }
}
extern "C" fn exc_overflow() {
    unsafe {
        crate::arch::isr::isr_overflow();
    }
}
extern "C" fn exc_bound() {
    unsafe {
        crate::arch::isr::isr_bound();
    }
}
extern "C" fn exc_invalid_op() {
    unsafe {
        crate::arch::isr::isr_invalid_op();
    }
}
extern "C" fn exc_device_na() {
    unsafe {
        crate::arch::isr::isr_no_device();
    }
}
/// Double fault (#DF) - exception with error code, uses IST
extern "C" fn exc_double_fault() {
    unsafe {
        crate::arch::isr::isr_double_fault();
    }
}
extern "C" fn exc_invalid_tss() {
    unsafe {
        crate::arch::isr::isr_invalid_tss();
    }
}
extern "C" fn exc_seg_np() {
    unsafe {
        crate::arch::isr::isr_seg_np();
    }
}
extern "C" fn exc_stack_fault() {
    unsafe {
        crate::arch::isr::isr_stack_fault();
    }
}
extern "C" fn exc_gp_fault() {
    unsafe {
        crate::arch::isr::isr_general_prot();
    }
}

/// Read Control Register 2 (CR2) - contains the faulting address for page faults
fn read_cr2() -> u64 {
    let val: u64;
    unsafe {
        core::arch::asm!("mov {0}, cr2", out(reg) val, options(nostack, preserves_flags));
    }
    val
}

extern "C" fn exc_page_fault() {
    let cr2 = read_cr2();
    unsafe {
        crate::arch::isr::isr_page_fault(cr2);
    }
}

extern "C" fn exc_float_point() {
    unsafe {
        crate::arch::isr::isr_float_point();
    }
}
extern "C" fn exc_alignment_check() {
    unsafe {
        crate::arch::isr::isr_alignment_check();
    }
}
extern "C" fn exc_machine_check() {
    unsafe {
        crate::arch::isr::isr_machine_check();
    }
}
extern "C" fn exc_simd() {
    unsafe {
        crate::arch::isr::isr_simd();
    }
}

pub fn init() {
    use crate::kernel::io::early_print;

    unsafe {
        let isr_ptr = |n: usize| -> u64 {
            let func: extern "C" fn() = match n {
                0 => isr0,
                1 => isr1,
                2 => isr2,
                3 => isr3,
                4 => isr4,
                5 => isr5,
                6 => isr6,
                7 => isr7,
                8 => isr8,
                9 => isr9,
                10 => isr10,
                11 => isr11,
                12 => isr12,
                13 => isr13,
                14 => isr14,
                15 => isr15,
                _ => isr0,
            };
            func as *const () as u64
        };

        for i in 0..16 {
            IDT[i] = idt::IdtEntry::new(isr_ptr(i), 0x08, 0);
        }

        IDT[exceptions::DIVIDE_ERROR as usize] =
            idt::IdtEntry::new(exc_divide as *const () as u64, 0x08, 0);
        IDT[exceptions::DEBUG as usize] =
            idt::IdtEntry::new(exc_debug as *const () as u64, 0x08, 0);
        IDT[exceptions::NMI as usize] = idt::IdtEntry::new(exc_nmi as *const () as u64, 0x08, 0);
        IDT[exceptions::BREAKPOINT as usize] =
            idt::IdtEntry::new(exc_breakpoint as *const () as u64, 0x08, 0);
        IDT[exceptions::OVERFLOW as usize] =
            idt::IdtEntry::new(exc_overflow as *const () as u64, 0x08, 0);
        IDT[exceptions::BOUND_RANGE as usize] =
            idt::IdtEntry::new(exc_bound as *const () as u64, 0x08, 0);
        IDT[exceptions::INVALID_OPCODE as usize] =
            idt::IdtEntry::new(exc_invalid_op as *const () as u64, 0x08, 0);
        IDT[exceptions::DEVICE_NA as usize] =
            idt::IdtEntry::new(exc_device_na as *const () as u64, 0x08, 0);
        // Double fault uses IST=1 (stack provided by TSS.ist1)
        IDT[exceptions::DOUBLE_FAULT as usize] =
            idt::IdtEntry::new(exc_double_fault as *const () as u64, 0x08, 1);
        IDT[exceptions::INVALID_TSS as usize] =
            idt::IdtEntry::new(exc_invalid_tss as *const () as u64, 0x08, 0);
        IDT[exceptions::SEGMENT_NP as usize] =
            idt::IdtEntry::new(exc_seg_np as *const () as u64, 0x08, 0);
        IDT[exceptions::STACK_FAULT as usize] =
            idt::IdtEntry::new(exc_stack_fault as *const () as u64, 0x08, 0);
        IDT[exceptions::GENERAL_PROT as usize] =
            idt::IdtEntry::new(exc_gp_fault as *const () as u64, 0x08, 0);
        IDT[exceptions::PAGE_FAULT as usize] =
            idt::IdtEntry::new(exc_page_fault as *const () as u64, 0x08, 0);

        // Map vectors 16-19 (x87 FPU, Alignment Check, Machine Check, SIMD)
        IDT[exceptions::FLOAT_POINT as usize] =
            idt::IdtEntry::new(exc_float_point as *const () as u64, 0x08, 0);
        IDT[exceptions::ALIGNMENT as usize] =
            idt::IdtEntry::new(exc_alignment_check as *const () as u64, 0x08, 0);
        IDT[exceptions::MACHINE_CHECK as usize] =
            idt::IdtEntry::new(exc_machine_check as *const () as u64, 0x08, 0);
        IDT[exceptions::SIMD as usize] =
            idt::IdtEntry::new(exc_simd as *const () as u64, 0x08, 0);

        // Install IRQ handlers at PIC-remapped vectors (0x20-0x2F)
        // PIC master: IRQ0-7 → INT 0x20-0x27, PIC slave: IRQ8-15 → INT 0x28-0x2F
        for i in 0..16 {
            IDT[0x20 + i] = idt::IdtEntry::new(isr_ptr(i), 0x08, 0);
        }

        let idt_ptr = idt::IdtPtr {
            limit: (core::mem::size_of::<[idt::IdtEntry; 256]>() - 1) as u16,
            base: (&IDT) as *const _ as u64,
        };
        idt::load(&idt_ptr);
    }

    early_print("[OK] IDT initialized with ISR handlers\n");
}

pub fn page_fault_handler(error_code: u64, cr2: u64) {
    use crate::kernel::io::early_print;
    early_print("PAGE FAULT at ");
    early_print(hex64(cr2));
    early_print(" err=");
    early_print(hex64(error_code));
    early_print("\n");
    loop_halt();
}

pub fn hex64(n: u64) -> &'static str {
    static mut BUF: [u8; 24] = [0; 24];
    unsafe {
        if n == 0 {
            return "0x0";
        }
        let mut i = 22;
        BUF[23] = b'x';
        BUF[22] = b'0';
        let mut v = n;
        while v > 0 {
            i -= 1;
            BUF[i] = if (v & 0xF) < 10 {
                (v & 0xF) as u8 + b'0'
            } else {
                (v & 0xF) as u8 - 10 + b'a'
            };
            v >>= 4;
        }
        core::str::from_utf8_unchecked(&BUF[i..24])
    }
}

fn loop_halt() -> ! {
    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}

pub mod syscall {
    pub const SYS_WRITE: usize = 1;
    pub const SYS_READ: usize = 2;
    pub const SYS_EXIT: usize = 3;
    pub const SYS_GETPID: usize = 10;
    pub const SYS_YIELD: usize = 11;
    pub const SYS_DEBUG: usize = 999;
    pub const SYS_MMAP: usize = 9;
    pub const SYS_MUNMAP: usize = 11;
    pub const SYS_BRK: usize = 12;

    pub fn handle(syscall_num: usize, arg1: usize, arg2: usize, arg3: usize) -> usize {
        use crate::kernel::io::early_print;

        match syscall_num {
            SYS_WRITE => {
                let buf = arg2 as *const u8;
                let len = arg3;
                unsafe {
                    for i in 0..len {
                        let c = *buf.add(i);
                        if c == 0 {
                            break;
                        }
                        early_print(core::str::from_utf8_unchecked(core::slice::from_raw_parts(
                            buf.add(i),
                            1,
                        )));
                    }
                }
                len
            }
            SYS_READ => 0,
            SYS_EXIT => {
                early_print("\n[EXIT]\n");
                loop {
                    unsafe {
                        core::arch::asm!("hlt");
                    }
                }
            }
            SYS_GETPID => 1,
            SYS_YIELD => 0,
            SYS_DEBUG => {
                early_print("[DEBUG] syscall\n");
                arg1 as usize
            }
            SYS_BRK => 0,
            _ => {
                early_print("[UNKNOWN SYSCALL]\n");
                0xFFFFFFFF
            }
        }
    }
}
