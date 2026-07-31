import re

# H18: Add reentrancy guard to early_print
with open("E:/vmtest/kerneltest1/src/kernel/io.rs", "rb") as f:
    raw = f.read()
content = raw.decode("utf-8")

# Add the static guard after the existing static declarations
old_static = 'use crate::kernel::heap::kmalloc_aligned;'
new_static = '''use crate::kernel::heap::kmalloc_aligned;
use core::sync::atomic::{AtomicBool, Ordering};

/// Reentrancy guard for early_print: prevents an ISR from corrupting serial output
/// when it interrupts an in-progress early_print call.
static EARLY_PRINT_BUSY: AtomicBool = AtomicBool::new(false);'''

content = content.replace(old_static, new_static, 1)

# Add reentrancy check at start of early_print
old_start = 'pub fn early_print(s: &str) {'
new_start = '''pub fn early_print(s: &str) {
    // Reentrancy guard: skip if already printing (e.g., ISR interrupted a prior call)
    if EARLY_PRINT_BUSY.swap(true, Ordering::SeqCst) {
        return;
    }'''

content = content.replace(old_start, new_start, 1)

# Add release before the next function
old_end = "}\n\n/// Print hex value for debugging"
new_end = '''    }
    EARLY_PRINT_BUSY.store(false, Ordering::SeqCst);
}

/// Print hex value for debugging'''

content = content.replace(old_end, new_end, 1)

with open("E:/vmtest/kerneltest1/src/kernel/io.rs", "wb") as f:
    f.write(content.encode("utf-8"))

print("H18: early_print reentrancy guard added")
