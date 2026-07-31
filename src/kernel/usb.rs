//! USB - Universal Serial Bus (stub)
//!
//! Placeholder for future USB host controller and device enumeration.

pub fn init() {
    crate::kernel::io::early_print("[USB] Init (stub)\n");
}

pub fn enumerate_devices() {
    crate::kernel::io::early_print("[USB] No devices found\n");
}
