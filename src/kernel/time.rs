//! Kernel Time Module

static mut TICKS: u64 = 0;
static mut UPTIME_MS: u64 = 0;

pub fn init() {
    use crate::kernel::io::early_print;
    early_print("[OK] Time initialized\n");
}

pub fn increment_ticks() {
    unsafe {
        TICKS += 1;
        if TICKS % 100 == 0 {
            UPTIME_MS += 100;
        }
    }
}

pub fn get_ticks() -> u64 {
    unsafe { TICKS }
}

pub fn get_uptime_ms() -> u64 {
    unsafe { UPTIME_MS }
}

pub fn get_uptime_seconds() -> u64 {
    unsafe { UPTIME_MS / 1000 }
}

pub fn sleep(ms: u64) {
    let start = unsafe { TICKS };
    while unsafe { TICKS - start < ms as u64 } {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}
