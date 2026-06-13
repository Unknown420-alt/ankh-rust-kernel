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
pub mod ai_syscalls;
pub mod syscall_user;

use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::mem;
use core::ptr;

/// Global allocator - simple bump allocator with free list reclamation
///
/// Freed blocks are tracked in a singly-linked free list embedded within
/// the freed memory itself. Allocation searches the free list first, then
/// falls back to bump allocation from the pre-reserved region.
#[global_allocator]
static ALLOCATOR: BumpAllocator = BumpAllocator::new();

/// Simple allocator combining bump allocation with a free list
pub struct BumpAllocator {
    bump_next: UnsafeCell<usize>,
    bump_end: UnsafeCell<usize>,
    free_head: UnsafeCell<*mut u8>,
}

/// Minimum freed-block size needed to hold free-list metadata (next ptr + size).
/// Freed blocks smaller than this are leaked (tiny allocations are rare in kernel code).
const MIN_BLOCK_SIZE: usize = mem::size_of::<*mut u8>() * 2; // 16 bytes on x86_64

impl BumpAllocator {
    pub const fn new() -> Self {
        BumpAllocator {
            bump_next: UnsafeCell::new(0),
            bump_end: UnsafeCell::new(0),
            free_head: UnsafeCell::new(ptr::null_mut()),
        }
    }

    pub fn init(&mut self, start: usize, size: usize) {
        unsafe {
            *self.bump_next.get() = start;
            *self.bump_end.get() = start + size;
            *self.free_head.get() = ptr::null_mut();
        }
    }
}

unsafe impl GlobalAlloc for BumpAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let size = layout.size();
        let align = layout.align();

        // 1. Try free list first: find the first suitable block
        let mut prev_ptr = self.free_head.get() as *mut *mut u8;
        loop {
            let current = *prev_ptr;
            if current.is_null() {
                break;
            }

            // Read block size stored at offset 8 (after the 'next' pointer)
            let block_size = *(current.add(mem::size_of::<*mut u8>()) as *const usize);

            // Check if block is large enough and satisfies alignment
            if block_size >= size && (current as usize) % align == 0 {
                // Remove block from free list
                *prev_ptr = *(current as *const *mut u8);
                return current;
            }

            prev_ptr = current as *mut *mut u8;
        }

        // 2. No suitable free block; bump allocate from the reserved region
        let current = *self.bump_next.get();
        let aligned = align_up(current, align);
        let new_next = aligned + size;

        if new_next <= *self.bump_end.get() {
            *self.bump_next.get() = new_next;
            aligned as *mut u8
        } else {
            ptr::null_mut()
        }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if ptr.is_null() {
            return;
        }

        // Only track blocks large enough to hold free-list metadata
        if layout.size() < MIN_BLOCK_SIZE {
            return;
        }

        // Store block size at offset 8 (after the 'next' pointer slot)
        (ptr.add(mem::size_of::<*mut u8>()) as *mut usize).write(layout.size());

        // Prepend to free list: block.next = old_head; head = block
        let old_head = *self.free_head.get();
        (ptr as *mut *mut u8).write(old_head);
        *self.free_head.get() = ptr;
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