//! Interrupt Descriptor Table — single init function that populates + loads.

use core::sync::atomic::{AtomicUsize, Ordering};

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
/// Layout: r15 r14 r13 r12 r11 r10 r9 r8 rbp rdi rsi rdx rcx rbx rax
/// Then stub-pushed: vector (pushed by stub BEFORE reg save, NOT via %rsi)
/// Then CPU/stub: error_code
/// Then CPU-pushed: rip cs rflags rsp ss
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
    pub vector: u64,        // ← NEW: vector pushed by stub (preserves interrupted %rsi)
    pub error_code: u64,
    // CPU-pushed interrupt frame (above saved GP regs)
    pub rip: u64,
    pub cs: u64,
    pub rflags: u64,
    pub rsp: u64,
    pub ss: u64,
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
    fn isr_coproc_stub();
    fn isr_reserved_15_stub();
    fn isr_reserved_20_stub();
    fn isr_reserved_21_stub();
    fn isr_reserved_22_stub();
    fn isr_reserved_23_stub();
    fn isr_reserved_24_stub();
    fn isr_reserved_25_stub();
    fn isr_reserved_26_stub();
    fn isr_reserved_27_stub();
    fn isr_reserved_28_stub();
    fn isr_reserved_29_stub();
    fn isr_reserved_30_stub();
    fn isr_reserved_31_stub();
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
    fn isr_tlb_shootdown_stub();
    fn isr_ap_wake_stub();
}

fn stub_addr(f: unsafe extern "C" fn()) -> u64 {
    f as *const () as u64
}

/// If the exception came from user mode, terminate the current process
/// instead of returning to the faulting instruction (which would re-trigger).
/// Returns true if the process was terminated (never returns), false if kernel mode.
fn terminate_if_user(frame: &InterruptFrame) -> bool {
    if frame.cs == 0x1B {
        crate::kernel::io::early_print("EXC: killing user process (CS=0x1B)\n");
        unsafe {
            crate::kernel::scheduler::SCHEDULER.terminate_current();
            crate::kernel::scheduler::SCHEDULER.yield_now();
        }
        loop { unsafe { core::arch::asm!("hlt"); } }
    }
    false
}

/// Deliver SIGSEGV to the current user process on an unrecoverable page fault.
/// Modifies the interrupt frame to redirect to the signal handler.
/// Returns true if signal was delivered (frame modified), false if no user handler.
fn deliver_sigsegv_from_pf(frame: &mut InterruptFrame, pid: u32) -> bool {
    if let Some(p) = crate::kernel::process::get_process_mut(pid) {
        let handler = p.signal_handlers[crate::kernel::ipc::SIGSEGV];

        // SIG_IGN — ignore the fault (dangerous for SIGSEGV but follows POSIX spec)
        if handler.handler == crate::kernel::ipc::SIG_IGN {
            return true;
        }

        // SIG_DFL — terminate (current behavior)
        if handler.handler == crate::kernel::ipc::SIG_DFL || handler.handler <= crate::kernel::ipc::SIG_IGN {
            let _ = p; // End mutable borrow before kill_process
            crate::kernel::process::kill_process(pid, crate::kernel::ipc::SIGSEGV as i32);
            return false;
        }

        // User-defined handler — set up sigframe
        let user_rip = frame.rip;
        let user_rsp = frame.rsp;

        const FRAME_SIZE: u64 = 48;

        // Safety check: RSP must be in valid user space
        if user_rsp < FRAME_SIZE || (user_rsp - FRAME_SIZE) < 0x8000000u64 {
            let _ = p; // End mutable borrow before kill_process
            crate::kernel::process::kill_process(pid, crate::kernel::ipc::SIGSEGV as i32);
            return false;
        }

        let base = (user_rsp - FRAME_SIZE) as usize;
        let tramp_addr = base.wrapping_add(24);

        // Save original context for sigreturn
        p.signal_frame_rip = user_rip as usize;
        p.signal_frame_rsp = user_rsp as usize;

        // Clear SIGSEGV pending bit (shouldn't be set during fault, but be safe)
        p.pending_signals &= !crate::kernel::process::sig_bit(crate::kernel::ipc::SIGSEGV);

        // Write frame in userspace memory — same layout as signal_check_frame
        unsafe {
            core::ptr::write_volatile(base as *mut u32, crate::kernel::ipc::SIGSEGV as u32);
            core::ptr::write_volatile(base.wrapping_add(4) as *mut u32, 0); // pad
            core::ptr::write_volatile(base.wrapping_add(8) as *mut usize, user_rip as usize);
            core::ptr::write_volatile(base.wrapping_add(16) as *mut usize, user_rsp as usize);
            core::ptr::copy_nonoverlapping(
                crate::kernel::process::SIGRETURN_TRAMPOLINE.as_ptr(),
                base.wrapping_add(24) as *mut u8,
                7,
            );
            core::ptr::write_volatile(
                base.wrapping_add(32) as *mut usize,
                tramp_addr,
            );
        }

        // Override the interrupt frame to redirect to handler
        frame.rip = handler.handler as u64;
        frame.rsp = base.wrapping_add(32) as u64;

        return true;
    }
    false
}

/// Central dispatch called from assembly stubs after saving all registers.
/// frame points to saved GP registers; vector is the IDT vector number.
#[no_mangle]
pub extern "C" fn isr_dispatch(frame: *mut InterruptFrame, vector: u64) {
    // Count ISA IRQs (vectors 0x20..0x2F)
    if vector >= 0x20 && vector <= 0x2F {
        crate::kernel::perfcounters::PERF.inc_irq((vector - 0x20) as u32);
    }
    match vector {
        0 => {
            crate::kernel::io::early_print("EXC:DE\n");
            terminate_if_user(unsafe { &*frame });
        }
        1 => { /* Debug — return */ }
        2 => {
            crate::kernel::io::early_print("EXC:NMI\n");
            terminate_if_user(unsafe { &*frame });
        }
        3 => { /* Breakpoint — return */ }
        4 => {
            crate::kernel::io::early_print("EXC:OF\n");
            terminate_if_user(unsafe { &*frame });
        }
        5 => {
            crate::kernel::io::early_print("EXC:BR\n");
            terminate_if_user(unsafe { &*frame });
        }
        6 => {
            crate::kernel::io::early_print("EXC:UD\n");
            terminate_if_user(unsafe { &*frame });
        }
        7 => {
            crate::kernel::io::early_print("EXC:NM\n");
            terminate_if_user(unsafe { &*frame });
        }
        8 => {
            crate::kernel::io::early_print("EXC:DF (DOUBLE FAULT)\n");
            // Halt to prevent infinite loop
            loop { unsafe { core::arch::asm!("hlt"); } }
        }
        10 => {
            let ec = unsafe { (*frame).error_code };
            crate::kernel::io::early_print("EXC:TS ec=");
            crate::kernel::io::early_print_hex(ec as usize);
            crate::kernel::io::early_print("\n");
            terminate_if_user(unsafe { &*frame });
        }
        11 => {
            let ec = unsafe { (*frame).error_code };
            crate::kernel::io::early_print("EXC:NP ec=");
            crate::kernel::io::early_print_hex(ec as usize);
            crate::kernel::io::early_print("\n");
            terminate_if_user(unsafe { &*frame });
        }
        12 => {
            let ec = unsafe { (*frame).error_code };
            crate::kernel::io::early_print("EXC:SS ec=");
            crate::kernel::io::early_print_hex(ec as usize);
            crate::kernel::io::early_print("\n");
            terminate_if_user(unsafe { &*frame });
        }
        13 => {
            let ec = unsafe { (*frame).error_code };
            let rip = unsafe { (*frame).rip };
            let rflags = unsafe { (*frame).rflags };
            crate::kernel::io::early_print("EXC:GP ec=0x");
            crate::kernel::io::early_print_hex(ec as usize);
            crate::kernel::io::early_print(" rip=0x");
            crate::kernel::io::early_print_hex(rip as usize);
            crate::kernel::io::early_print(" rflags=0x");
            crate::kernel::io::early_print_hex(rflags as usize);
            crate::kernel::io::early_print("\n");
            terminate_if_user(unsafe { &*frame });
        }
        14 => {
            let ec = unsafe { (*frame).error_code };
            let cr2: u64;
            unsafe { core::arch::asm!("mov {}, cr2", out(reg) cr2) };
            let fault_addr = cr2 as usize;

            crate::kernel::perfcounters::PERF.inc_page_fault();

            // Try to handle the fault (lazy allocation, demand paging)
            if crate::kernel::paging::handle_page_fault(fault_addr, ec) {
                return;
            }

            // Unrecoverable page fault — print once per unique address to avoid log flood
            // AtomicUsize prevents SMP races when two cores fault simultaneously.
            static LAST_PF: AtomicUsize = AtomicUsize::new(0xFFFF_FFFF_FFFF_FFFF);
            let last = LAST_PF.load(Ordering::Relaxed);
            if fault_addr != last {
                LAST_PF.store(fault_addr, Ordering::Relaxed);
                let rip = unsafe { (*frame).rip };
                crate::kernel::io::early_print("EXC:PF at 0x");
                crate::kernel::io::early_print_hex(fault_addr);
                crate::kernel::io::early_print(" ec=");
                crate::kernel::io::early_print_hex(ec as usize);
                crate::kernel::io::early_print(" rip=0x");
                crate::kernel::io::early_print_hex(rip as usize);
                crate::kernel::io::early_print("\n");
            }
            // Try SIGSEGV delivery for user-mode page faults
            let is_user = unsafe { (*frame).cs == 0x1B };
            if is_user {
                let cur_pid = crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::SeqCst);
                if deliver_sigsegv_from_pf(unsafe { &mut *frame }, cur_pid) {
                    return; // Frame redirected to signal handler
                }
            }
            // Fall through to terminate (kernel PF or no user handler)
            terminate_if_user(unsafe { &*frame });
        }
        16 => {
            crate::kernel::io::early_print("EXC:MF\n");
            terminate_if_user(unsafe { &*frame });
        }
        17 => {
            crate::kernel::io::early_print("EXC:AC\n");
            terminate_if_user(unsafe { &*frame });
        }
        18 => {
            crate::kernel::io::early_print("EXC:MC\n");
            terminate_if_user(unsafe { &*frame });
        }
        19 => {
            crate::kernel::io::early_print("EXC:XF\n");
            terminate_if_user(unsafe { &*frame });
        }

        // ── Newly added exception vectors ──────────────────────────────
        9  => {
            crate::kernel::io::early_print("EXC:CO (Coprocessor Segment Overrun)\n");
            terminate_if_user(unsafe { &*frame });
        }
        15 => {
            crate::kernel::io::early_print("EXC:RES (Reserved)\n");
            terminate_if_user(unsafe { &*frame });
        }
        20 => {
            crate::kernel::io::early_print("EXC:RES (Reserved 20)\n");
            terminate_if_user(unsafe { &*frame });
        }
        21 => {
            crate::kernel::io::early_print("EXC:RES (Reserved 21)\n");
            terminate_if_user(unsafe { &*frame });
        }
        22 => {
            crate::kernel::io::early_print("EXC:RES (Reserved 22)\n");
            terminate_if_user(unsafe { &*frame });
        }
        23 => {
            crate::kernel::io::early_print("EXC:RES (Reserved 23)\n");
            terminate_if_user(unsafe { &*frame });
        }
        24 => {
            crate::kernel::io::early_print("EXC:RES (Reserved 24)\n");
            terminate_if_user(unsafe { &*frame });
        }
        25 => {
            crate::kernel::io::early_print("EXC:RES (Reserved 25)\n");
            terminate_if_user(unsafe { &*frame });
        }
        26 => {
            crate::kernel::io::early_print("EXC:RES (Reserved 26)\n");
            terminate_if_user(unsafe { &*frame });
        }
        27 => {
            crate::kernel::io::early_print("EXC:RES (Reserved 27)\n");
            terminate_if_user(unsafe { &*frame });
        }
        28 => {
            crate::kernel::io::early_print("EXC:RES (Reserved 28)\n");
            terminate_if_user(unsafe { &*frame });
        }
        29 => {
            crate::kernel::io::early_print("EXC:RES (Reserved 29)\n");
            terminate_if_user(unsafe { &*frame });
        }
        30 => {
            crate::kernel::io::early_print("EXC:RES (Reserved 30)\n");
            terminate_if_user(unsafe { &*frame });
        }
        31 => {
            crate::kernel::io::early_print("EXC:RES (Reserved 31)\n");
            terminate_if_user(unsafe { &*frame });
        }

        0x20 => {
            unsafe {
                TIMER_TICKS += 1;
                crate::kernel::time::increment_ticks();

                // Send EOI to PIC (clears PIC ISR) AND LAPIC (clears LAPIC ISR — needed
                // because ExtINT mode causes LAPIC to accept the interrupt and set its
                // own ISR; without LAPIC EOI, the LAPIC won't accept further interrupts).
                crate::arch::boot::pic::end_of_interrupt(0);
                crate::arch::apic::lapic::eoi();

                // DO NOT call yield_now() from interrupt context — kernel stack is
                // too small (4KB) and context_switch() + yield_now() overflows it
                // when timer fires repeatedly (100Hz). Preemption is deferred to
                // in-kernel yield points (shell loop, syscall return).
                // Preemption flag is still set by increment_ticks() for SCHED_POLICY.
            }
        }
        0x21 => {
            crate::arch::keyboard::keyboard::handle();
            unsafe {
                crate::arch::boot::pic::end_of_interrupt(1);
                crate::arch::apic::lapic::eoi();
            }
        }
        0x22 => {
            unsafe {
                crate::arch::boot::pic::end_of_interrupt(2);
                crate::arch::apic::lapic::eoi();
            }
        }
        0x23 => {
            unsafe {
                crate::arch::boot::pic::end_of_interrupt(3);
                crate::arch::apic::lapic::eoi();
            }
        }
        0x24 => {
            unsafe { COM1_IRQ_COUNT += 1; }
            crate::kernel::io::com1_receive();
            unsafe {
                crate::arch::boot::pic::end_of_interrupt(4);
                crate::arch::apic::lapic::eoi();
            }
        }
        0x25 => {
            unsafe {
                crate::arch::boot::pic::end_of_interrupt(5);
                crate::arch::apic::lapic::eoi();
            }
        }
        0x26 => {
            unsafe {
                crate::arch::boot::pic::end_of_interrupt(6);
                crate::arch::apic::lapic::eoi();
            }
        }
        0x27 => {
            unsafe {
                crate::arch::boot::pic::end_of_interrupt(7);
                crate::arch::apic::lapic::eoi();
            }
        }
        0x28 => {
            unsafe {
                crate::arch::boot::pic::end_of_interrupt(8);
                crate::arch::apic::lapic::eoi();
            }
        }
        0x29 => {
            unsafe {
                crate::arch::boot::pic::end_of_interrupt(9);
                crate::arch::apic::lapic::eoi();
            }
        }
        0x2A => {
            unsafe {
                crate::arch::boot::pic::end_of_interrupt(10);
                crate::arch::apic::lapic::eoi();
            }
        }
        0x2B => {
            unsafe {
                crate::arch::boot::pic::end_of_interrupt(11);
                crate::arch::apic::lapic::eoi();
            }
        }
        0x2C => {
            crate::arch::mouse::handle();
            unsafe {
                crate::arch::boot::pic::end_of_interrupt(12);
                crate::arch::apic::lapic::eoi();
            }
        }
        0x2D => {
            unsafe {
                crate::arch::boot::pic::end_of_interrupt(13);
                crate::arch::apic::lapic::eoi();
            }
        }
        0x2E => {
            unsafe {
                crate::arch::boot::pic::end_of_interrupt(14);
                crate::arch::apic::lapic::eoi();
            }
        }
        0x2F => {
            unsafe {
                crate::arch::boot::pic::end_of_interrupt(15);
                crate::arch::apic::lapic::eoi();
            }
        }
        0xE0 => {
            // TLB shootdown IPI: invalidate the target page on this CPU
            let page_addr = crate::arch::apic::TLB_SHOOTDOWN_ADDR.load(core::sync::atomic::Ordering::SeqCst);
            if page_addr != 0 {
                unsafe {
                    core::arch::asm!("invlpg [{}]", in(reg) page_addr as usize);
                }
            }
            crate::arch::apic::ipi_ack_tlb();
            unsafe {
                crate::arch::apic::lapic::eoi();
            }
        }
        0xE1 => {
            // AP wake IPI: signal scheduler to pick up work
            unsafe {
                crate::arch::apic::lapic::eoi();
            }
        }
        _ => {
            terminate_if_user(unsafe { &*frame });
        }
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
            (9,  isr_coproc_stub),       (15, isr_reserved_15_stub),
        ];
        for &(v, s) in noerr {
            let ist = match v {
                2 => 2,   // NMI
                18 => 6,  // Machine Check
                _ => 0,
            };
            IDT[v] = IdtEntry::new(stub_addr(s), 0x08, ist);
        }

        let reserved: &[(usize, unsafe extern "C" fn())] = &[
            (20, isr_reserved_20_stub), (21, isr_reserved_21_stub),
            (22, isr_reserved_22_stub), (23, isr_reserved_23_stub),
            (24, isr_reserved_24_stub), (25, isr_reserved_25_stub),
            (26, isr_reserved_26_stub), (27, isr_reserved_27_stub),
            (28, isr_reserved_28_stub), (29, isr_reserved_29_stub),
            (30, isr_reserved_30_stub), (31, isr_reserved_31_stub),
        ];
        for &(v, s) in reserved { IDT[v] = IdtEntry::new(stub_addr(s), 0x08, 0); }

        let with_ec: &[(usize, unsafe extern "C" fn())] = &[
            (8,  isr_double_fault_stub), (10, isr_invalid_tss_stub),
            (11, isr_seg_np_stub),       (12, isr_stack_fault_stub),
            (13, isr_gp_fault_stub),     (14, isr_page_fault_stub),
            (17, isr_alignment_check_stub),
        ];
        for &(v, s) in with_ec {
            let ist = match v {
                8 => 1,   // Double Fault
                12 => 5,  // Stack Fault
                13 => 4,  // GP Fault
                14 => 3,  // Page Fault
                _ => 0,
            };
            IDT[v] = IdtEntry::new(stub_addr(s), 0x08, ist);
        }

        let irqs: &[unsafe extern "C" fn()] = &[
            isr_irq0_stub, isr_irq1_stub, isr_irq2_stub, isr_irq3_stub,
            isr_irq4_stub, isr_irq5_stub, isr_irq6_stub, isr_irq7_stub,
            isr_irq8_stub, isr_irq9_stub, isr_irq10_stub, isr_irq11_stub,
            isr_irq12_stub, isr_irq13_stub, isr_irq14_stub, isr_irq15_stub,
        ];
        for (i, &s) in irqs.iter().enumerate() { IDT[0x20 + i] = IdtEntry::new(stub_addr(s), 0x08, 0); }

        // Software IPI vectors — IST=0 (no dedicated stack)
        IDT[0xE0] = IdtEntry::new(stub_addr(isr_tlb_shootdown_stub), 0x08, 0);
        IDT[0xE1] = IdtEntry::new(stub_addr(isr_ap_wake_stub), 0x08, 0);

        let ptr = IdtPtr {
            limit: (core::mem::size_of::<[IdtEntry; 256]>() - 1) as u16,
            base: (&IDT) as *const _ as u64,
        };

        // Debug: print IDT entry for timer interrupt (vector 0x20)
        let timer_entry = &IDT[0x20];
        let timer_addr = timer_entry.offset_low as u64
            | ((timer_entry.offset_mid as u64) << 16)
            | ((timer_entry.offset_high as u64) << 32);
        crate::kernel::io::early_print("[IDT] Timer handler addr: 0x");
        crate::kernel::io::early_print_hex(timer_addr as usize);
        crate::kernel::io::early_print("\n");
        core::arch::asm!("lidt [{}]", in(reg) &ptr);
    }
}
