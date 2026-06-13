//! ISR Handlers - Complete

pub static mut TIMER_TICKS: u64 = 0;

#[no_mangle]
pub extern "C" fn isr_timer() {
    unsafe {
        TIMER_TICKS += 1;
        crate::kernel::time::increment_ticks();
    }
    // Send EOI BEFORE yielding — if we yield first, the next task runs
    // with the PIC still holding this IRQ, so timer interrupts are masked.
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(0);
    }
    // Yield to scheduler for preemption
    unsafe {
        crate::kernel::scheduler::SCHEDULER.yield_now();
    }
}

#[no_mangle]
pub extern "C" fn isr_keyboard() {
    crate::arch::keyboard::keyboard::handle();
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(1);
    }
}

#[no_mangle]
pub extern "C" fn isr_cascade() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(2);
    }
}
#[no_mangle]
pub extern "C" fn isr_com2() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(3);
    }
}
#[no_mangle]
pub extern "C" fn isr_com1() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(4);
    }
}
#[no_mangle]
pub extern "C" fn isr_lpt2() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(5);
    }
}
#[no_mangle]
pub extern "C" fn isr_floppy() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(6);
    }
}
#[no_mangle]
pub extern "C" fn isr_lpt1() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(7);
    }
}
#[no_mangle]
pub extern "C" fn isr_rtc() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(8);
    }
}
#[no_mangle]
pub extern "C" fn isr_pci() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(9);
    }
}
#[no_mangle]
pub extern "C" fn isr_mouse() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(12);
    }
}
#[no_mangle]
pub extern "C" fn isr_ide() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(14);
    }
}
#[no_mangle]
pub extern "C" fn isr_cmos() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(8);
    }
}
#[no_mangle]
pub extern "C" fn isr_spare1() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(9);
    }
}
#[no_mangle]
pub extern "C" fn isr_spare2() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(10);
    }
}
#[no_mangle]
pub extern "C" fn isr_spare3() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(11);
    }
}
#[no_mangle]
pub extern "C" fn isr_ps2mouse() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(12);
    }
}
#[no_mangle]
pub extern "C" fn isr_fpu() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(13);
    }
}
#[no_mangle]
pub extern "C" fn isr_ide1() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(14);
    }
}
#[no_mangle]
pub extern "C" fn isr_ide2() {
    unsafe {
        crate::arch::boot::pic::end_of_interrupt(15);
    }
}

#[no_mangle]
pub extern "C" fn isr_divide_error() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:DE\n");
        loop {}
    }
}
#[no_mangle]
pub extern "C" fn isr_debug() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:DB\n");
        loop {}
    }
}
#[no_mangle]
pub extern "C" fn isr_nmi() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:NMI\n");
        loop {}
    }
}
#[no_mangle]
pub extern "C" fn isr_breakpoint() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:BP\n");
        loop {}
    }
}
#[no_mangle]
pub extern "C" fn isr_overflow() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:OF\n");
    }
}
#[no_mangle]
pub extern "C" fn isr_bound() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:BR\n");
        loop {}
    }
}
#[no_mangle]
pub extern "C" fn isr_invalid_op() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:UD\n");
        loop {}
    }
}
#[no_mangle]
pub extern "C" fn isr_no_device() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:NM\n");
        loop {}
    }
}
#[no_mangle]
pub extern "C" fn isr_double_fault() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:DF\n");
        loop {}
    }
}
#[no_mangle]
pub extern "C" fn isr_coprocessor() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:CP\n");
        loop {}
    }
}
#[no_mangle]
pub extern "C" fn isr_invalid_tss() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:TS\n");
        loop {}
    }
}
#[no_mangle]
pub extern "C" fn isr_seg_np() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:NP\n");
        loop {}
    }
}
#[no_mangle]
pub extern "C" fn isr_stack_fault() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:SS\n");
        loop {}
    }
}
#[no_mangle]
pub extern "C" fn isr_general_prot() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:GP\n");
        loop {}
    }
}
/// Page fault handler - reads CR2 (faulting address) from argument
/// Prints the faulting address and halts
#[no_mangle]
pub extern "C" fn isr_page_fault(cr2: u64) {
    unsafe {
        use crate::kernel::io::early_print;
        use crate::kernel::io::early_print_hex;

        early_print("EXC:PF at 0x");
        early_print_hex(cr2 as usize);
        early_print("\n");
        loop {}
    }
}
#[no_mangle]
pub extern "C" fn isr_float_point() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:MF\n");
        loop {}
    }
}
#[no_mangle]
pub extern "C" fn isr_alignment_check() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:AC\n");
        loop {}
    }
}
#[no_mangle]
pub extern "C" fn isr_machine_check() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:MC\n");
        loop {}
    }
}
#[no_mangle]
pub extern "C" fn isr_simd() {
    unsafe {
        use crate::kernel::io::early_print;
        early_print("EXC:XF\n");
        loop {}
    }
}
