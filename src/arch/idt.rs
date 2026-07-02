//! Interrupt Descriptor Table — single init function that populates + loads.

#[repr(C)]
#[derive(Debug, Clone, Copy)]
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
        IdtEntry { offset_low: 0, selector: 0, ist: 0, type_attr: 0, offset_mid: 0, offset_high: 0, reserved: 0 }
    }
}

#[repr(C, packed)]
pub struct IdtPtr {
    pub limit: u16,
    pub base: u64,
}

/// Saved register frame passed from assembly ISR stubs to isr_dispatch.
/// Layout: r15 r14 r13 r12 r11 r10 r9 r8 rbp rdi rsi rdx rcx rbx rax error_code
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct InterruptFrame {
    pub r15: u64,
    pub r14: u64,
    pub r13: u64,
    pub r12: u64,
    pub r11: u64,
    pub r10: u64,
    pub r9: u64,
    pub r8: u64,
    pub rbp: u64,
    pub rdi: u64,
    pub rsi: u64,
    pub rdx: u64,
    pub rcx: u64,
    pub rbx: u64,
    pub rax: u64,
    pub error_code: u64,
}

pub static mut IDT: [IdtEntry; 256] = [IdtEntry::absent(); 256];

pub static mut TIMER_TICKS: u64 = 0;
pub static mut COM1_IRQ_COUNT: u64 = 0;

extern "C" {
    fn isr_divide_error_stub();
    fn isr_debug_stub();
    fn isr_nmi_stub();
    fn isr_breakpoint_stub();
    fn isr_overflow_stub();
    fn isr_bound_stub();
    fn isr_invalid_op_stub();
    fn isr_device_na_stub();
    fn isr_double_fault_stub();
    fn isr_invalid_tss_stub();
    fn isr_seg_np_stub();
    fn isr_stack_fault_stub();
    fn isr_gp_fault_stub();
    fn isr_page_fault_stub();
    fn isr_float_point_stub();
    fn isr_alignment_check_stub();
    fn isr_machine_check_stub();
    fn isr_simd_stub();
    fn isr_irq0_stub();
    fn isr_irq1_stub();
    fn isr_irq2_stub();
    fn isr_irq3_stub();
    fn isr_irq4_stub();
    fn isr_irq5_stub();
    fn isr_irq6_stub();
    fn isr_irq7_stub();
    fn isr_irq8_stub();
    fn isr_irq9_stub();
    fn isr_irq10_stub();
    fn isr_irq11_stub();
    fn isr_irq12_stub();
    fn isr_irq13_stub();
    fn isr_irq14_stub();
    fn isr_irq15_stub();
}

fn stub_addr(f: unsafe extern "C" fn()) -> u64 {
    f as *const () as u64
}

/// Central dispatch called from assembly stubs after saving all registers.
/// frame points to saved GP registers; vector is the IDT vector number.
#[no_mangle]
pub extern "C" fn isr_dispatch(frame: *mut InterruptFrame, vector: u64) {
    match vector {
        0 => { crate::kernel::io::early_print("EXC:DE\n"); }
        1 => { /* Debug — return */ }
        2 => { crate::kernel::io::early_print("EXC:NMI\n"); }
        3 => { /* Breakpoint — return */ }
        4 => { crate::kernel::io::early_print("EXC:OF\n"); }
        5 => { crate::kernel::io::early_print("EXC:BR\n"); }
        6 => { crate::kernel::io::early_print("EXC:UD\n"); }
        7 => { crate::kernel::io::early_print("EXC:NM\n"); }
        8 => { crate::kernel::io::early_print("EXC:DF\n"); }
        10 => {
            let ec = unsafe { (*frame).error_code };
            crate::kernel::io::early_print("EXC:TS ec=");
            crate::kernel::io::early_print_hex(ec as usize);
            crate::kernel::io::early_print("\n");
        }
        11 => {
            let ec = unsafe { (*frame).error_code };
            crate::kernel::io::early_print("EXC:NP ec=");
            crate::kernel::io::early_print_hex(ec as usize);
            crate::kernel::io::early_print("\n");
        }
        12 => {
            let ec = unsafe { (*frame).error_code };
            crate::kernel::io::early_print("EXC:SS ec=");
            crate::kernel::io::early_print_hex(ec as usize);
            crate::kernel::io::early_print("\n");
        }
        13 => {
            let ec = unsafe { (*frame).error_code };
            crate::kernel::io::early_print("EXC:GP ec=");
            crate::kernel::io::early_print_hex(ec as usize);
            crate::kernel::io::early_print("\n");
        }
        14 => {
            let ec = unsafe { (*frame).error_code };
            let cr2: u64;
            unsafe { core::arch::asm!("mov {}, cr2", out(reg) cr2) };
            let fault_addr = cr2 as usize;

            // Try to handle the fault (lazy allocation, demand paging)
            if crate::kernel::paging::handle_page_fault(fault_addr, ec) {
                return;
            }

            // Unrecoverable page fault — print once per unique address to avoid flood
            static mut LAST_PF: usize = 0;
            let last = unsafe { LAST_PF };
            if fault_addr != last {
                unsafe { LAST_PF = fault_addr; }
                crate::kernel::io::early_print("EXC:PF at 0x");
                crate::kernel::io::early_print_hex(fault_addr);
                crate::kernel::io::early_print(" ec=");
                crate::kernel::io::early_print_hex(ec as usize);
                crate::kernel::io::early_print("\n");
            }
        }
        16 => { crate::kernel::io::early_print("EXC:MF\n"); }
        17 => { crate::kernel::io::early_print("EXC:AC\n"); }
        18 => { crate::kernel::io::early_print("EXC:MC\n"); }
        19 => { crate::kernel::io::early_print("EXC:XF\n"); }

        0x20 => {
            unsafe {
                TIMER_TICKS += 1;
                crate::kernel::time::increment_ticks();

                // Always print for first 5 ticks to confirm timer fires
                if TIMER_TICKS <= 5 {
                    crate::kernel::io::early_print("[T]");
                }

                // Run neural memory scheduler inference every tick
                if TIMER_TICKS % 50 == 0 {
                    crate::kernel::neural_mem::neural_sched_tick();
                }
                // Run self-healing integrity checks every 500 ticks (5 sec)
                if TIMER_TICKS % 500 == 0 {
                    crate::kernel::self_heal::self_heal_tick();
                }

                // Force context switch every 10 ticks (100ms)
                // This preempts ring 3 tasks that never yield
                if TIMER_TICKS % 10 == 0 {
                    crate::kernel::scheduler::SCHEDULER.yield_now();
                }

                crate::arch::boot::pic::end_of_interrupt(0);
            }
        }
        0x21 => {
            crate::arch::keyboard::keyboard::handle();
            unsafe { crate::arch::boot::pic::end_of_interrupt(1); }
        }
        0x22 => { unsafe { crate::arch::boot::pic::end_of_interrupt(2); } }
        0x23 => { unsafe { crate::arch::boot::pic::end_of_interrupt(3); } }
        0x24 => {
            unsafe { COM1_IRQ_COUNT += 1; }
            crate::kernel::io::com1_receive();
            unsafe { crate::arch::boot::pic::end_of_interrupt(4); }
        }
        0x25 => { unsafe { crate::arch::boot::pic::end_of_interrupt(5); } }
        0x26 => { unsafe { crate::arch::boot::pic::end_of_interrupt(6); } }
        0x27 => { unsafe { crate::arch::boot::pic::end_of_interrupt(7); } }
        0x28 => { unsafe { crate::arch::boot::pic::end_of_interrupt(8); } }
        0x29 => { unsafe { crate::arch::boot::pic::end_of_interrupt(9); } }
        0x2A => { unsafe { crate::arch::boot::pic::end_of_interrupt(10); } }
        0x2B => { unsafe { crate::arch::boot::pic::end_of_interrupt(11); } }
        0x2C => { unsafe { crate::arch::boot::pic::end_of_interrupt(12); } }
        0x2D => { unsafe { crate::arch::boot::pic::end_of_interrupt(13); } }
        0x2E => { unsafe { crate::arch::boot::pic::end_of_interrupt(14); } }
        0x2F => { unsafe { crate::arch::boot::pic::end_of_interrupt(15); } }
        _ => {}
    }
}

/// Populate all IDT entries from assembly stubs and load into CPU.
pub fn init() {
    unsafe {
        let noerr: &[(usize, unsafe extern "C" fn())] = &[
            (0,  isr_divide_error_stub), (1,  isr_debug_stub), (2,  isr_nmi_stub),
            (3,  isr_breakpoint_stub),   (4,  isr_overflow_stub), (5,  isr_bound_stub),
            (6,  isr_invalid_op_stub),   (7,  isr_device_na_stub),
            (16, isr_float_point_stub),  (18, isr_machine_check_stub), (19, isr_simd_stub),
        ];
        for &(v, s) in noerr { IDT[v] = IdtEntry::new(stub_addr(s), 0x08, 0); }

        let with_ec: &[(usize, unsafe extern "C" fn())] = &[
            (8,  isr_double_fault_stub), (10, isr_invalid_tss_stub),
            (11, isr_seg_np_stub),       (12, isr_stack_fault_stub),
            (13, isr_gp_fault_stub),     (14, isr_page_fault_stub),
            (17, isr_alignment_check_stub),
        ];
        for &(v, s) in with_ec {
            IDT[v] = IdtEntry::new(stub_addr(s), 0x08, if v == 8 { 1 } else { 0 });
        }

        let irqs: &[unsafe extern "C" fn()] = &[
            isr_irq0_stub, isr_irq1_stub, isr_irq2_stub, isr_irq3_stub,
            isr_irq4_stub, isr_irq5_stub, isr_irq6_stub, isr_irq7_stub,
            isr_irq8_stub, isr_irq9_stub, isr_irq10_stub, isr_irq11_stub,
            isr_irq12_stub, isr_irq13_stub, isr_irq14_stub, isr_irq15_stub,
        ];
        for (i, &s) in irqs.iter().enumerate() { IDT[0x20 + i] = IdtEntry::new(stub_addr(s), 0x08, 0); }

        let ptr = IdtPtr {
            limit: (core::mem::size_of::<[IdtEntry; 256]>() - 1) as u16,
            base: (&IDT) as *const _ as u64,
        };
        core::arch::asm!("lidt [{}]", in(reg) &ptr);
    }
}
