//! ANKH Kernel library

#![no_std]

pub mod arch;
pub mod kernel;
pub mod pvh_note;

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    use kernel::io::early_print;
    early_print("KERNEL PANIC!\n");
    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}
