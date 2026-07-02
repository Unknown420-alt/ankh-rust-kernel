//! ANKH Kernel library

#![no_std]
#![allow(static_mut_refs, unused_unsafe, unused_imports, unused_variables, dead_code, unused_mut, unused_assignments, non_camel_case_types, unused_doc_comments)]

pub mod arch;
pub mod boot_stub;
pub mod kernel;
pub mod multiboot;
pub mod pvh_note;
pub mod userspace;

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
