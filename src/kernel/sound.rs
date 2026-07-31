//! Sound - PC speaker and audio stubs
//!
//! PIT-based beep via the PC speaker (port 0x42/0x61).

pub fn init() {
    crate::kernel::io::early_print("[SOUND] Init (stub)\n");
}

pub fn play_beep(freq: u32, duration_ms: u32) {
    if freq == 0 || duration_ms == 0 {
        return;
    }
    let pit_freq = 1193182 / freq;
    unsafe {
        crate::kernel::io::outb(0x42, (pit_freq & 0xFF) as u8);
        crate::kernel::io::outb(0x42, ((pit_freq >> 8) & 0xFF) as u8);
        let ctrl = crate::kernel::io::inb(0x61);
        crate::kernel::io::outb(0x61, ctrl | 0x03);
        // Wait using a busy loop calibrated to ~100 ns per iteration
        for _ in 0..(duration_ms as u64 * 100000) {
            unsafe { core::arch::asm!("pause"); }
        }
        let ctrl = crate::kernel::io::inb(0x61);
        crate::kernel::io::outb(0x61, ctrl & 0xFC);
    }
}
