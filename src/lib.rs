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
fn panic(info: &core::panic::PanicInfo) -> ! {
    use kernel::io::early_print;
    early_print("KERNEL PANIC!\n");
    if let Some(loc) = info.location() {
        early_print("  at ");
        early_print(loc.file());
        early_print(":");
        let line = loc.line();
        let mut buf = [0u8; 12];
        let mut n = 0;
        let mut v = line;
        if v == 0 { buf[0] = b'0'; n = 1; }
        else { while v > 0 && n < 12 { buf[11-n] = b'0' + (v % 10) as u8; v /= 10; n += 1; } }
        early_print(core::str::from_utf8(&buf[12-n..12]).unwrap_or("?"));
        early_print("\n");
    }
	    // Try keyboard controller reset, then triple-fault
	    unsafe {
	        core::arch::asm!("mov al, 0xFE", "out 0x64, al", out("al") _,);
	        core::arch::asm!("lidt [0]", "sti", "hlt", options(att_syntax));
	    }
	    loop { unsafe { core::arch::asm!("hlt"); } }
}
