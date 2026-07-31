//! Kernel Time Module

static mut TICKS: u64 = 0;
static mut UPTIME_MS: u64 = 0;
/// Set by timer IRQ every PREEMPT_INTERVAL ticks. Cleared by scheduler.
pub static mut SCHEDULE_PENDING: bool = false;

/// Preempt every N ticks (10 = 100ms at 100Hz)
const PREEMPT_INTERVAL: u64 = 10;

pub fn init() {
    use crate::kernel::io::early_print;
    early_print("[OK] Time initialized\n");
}

pub fn increment_ticks() {
    unsafe {
        TICKS += 1;
        UPTIME_MS += 10;
        if TICKS % PREEMPT_INTERVAL == 0 {
            SCHEDULE_PENDING = true;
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

/// Check and clear the preemption flag
pub fn check_and_clear_preempt() -> bool {
    unsafe {
        if SCHEDULE_PENDING {
            SCHEDULE_PENDING = false;
            true
        } else {
            false
        }
    }
}

pub fn sleep(ms: u64) {
    // Busy-wait using pause() — no timer interrupt (PIT/APIC) is configured,
    // so HLT would wait forever. This is a rough CPU-busy delay, NOT accurate
    // timekeeping. Replace with proper timer-based sleep when PIT/APIC is enabled.
    //
    // Calibration: ~100_000 pause iterations ≈ 1ms on a typical 2-4 GHz CPU.
    for _ in 0..ms {
        for _ in 0..100_000u32 {
            unsafe { core::arch::asm!("pause", options(nomem, nostack)); }
        }
    }
}
