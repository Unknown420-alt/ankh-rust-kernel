//! ANKH Kernel - No Standard Library
//!
//! Minimal replacements for standard library functionality

#![no_std]
#![feature(lang_items)]
#![feature(panic_info_message)]
#![feature(asm)]
#![feature(abi_x86_interrupt)]

pub mod collections;
pub mod sync;
pub mod io;
pub mod primitives;
pub mod arch;

/// Global allocator - using a simple bump allocator for now
#[global_allocator]
static ALLOCATOR: BumpAllocator = BumpAllocator::new();

/// Bump allocator - simple and fast
pub struct BumpAllocator {
    next: usize,
    end: usize,
}

impl BumpAllocator {
    pub const fn new() -> Self {
        BumpAllocator {
            next: 0,
            end: 0,
        }
    }

    pub fn init(&mut self, start: usize, size: usize) {
        self.next = start;
        self.end = start + size;
    }
}

unsafe impl core::alloc::GlobalAlloc for BumpAllocator {
    unsafe fn alloc(&self, layout: core::alloc::Layout) -> *mut u8 {
        let aligned = align_up(self.next, layout.align());
        if aligned + layout.size() <= self.end {
            self.next = aligned + layout.size();
            aligned as *mut u8
        } else {
            core::ptr::null_mut()
        }
    }

    unsafe fn dealloc(&self, _ptr: *mut u8, _layout: core::alloc::Layout) {
        // Bump allocator doesn't reclaim memory
    }
}

fn align_up(addr: usize, align: usize) -> usize {
    (addr + align - 1) & !(align - 1)
}

/// Panic handler
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    let message = if let Some(s) = info.message() {
        s.as_str()
    } else if let Some(location) = info.location() {
        return crate::arch::panic(
            "Panic at unknown location",
            location.file(),
            location.line(),
            location.column(),
        );
    } else {
        "Unknown panic"
    };

    let location = info.location();
    if let Some(loc) = location {
        crate::arch::panic(
            message,
            loc.file(),
            loc.line(),
            loc.column(),
        );
    } else {
        crate::arch::panic(message, "unknown", 0, 0);
    }
}

/// Panic handler for 32-bit
#[panic_handler]
fn panic32(info: &core::panic::PanicInfo) -> ! {
    let message = if let Some(s) = info.message() {
        s.as_str()
    } else {
        "Unknown panic"
    };

    let location = info.location();
    if let Some(loc) = location {
        crate::arch::panic(
            message,
            loc.file(),
            loc.line(),
            loc.column(),
        );
    } else {
        crate::arch::panic(message, "unknown", 0, 0);
    }
}

/// Lang items - required by Rust
#[lang = "eh_personality"]
fn eh_personality() {}

#[lang = "eh_unwind_resume"]
fn eh_unwind_resume() {}

/// Init array for constructors (optional)
#[cfg(feature = "ctors")]
#[used(linkage = "section")]
#[link_section = ".init_array"]
static INIT_ARRAY: [fn(); 0] = [];
