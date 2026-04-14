//! Kernel Heap

static mut HEAP_START: usize = 0;
static mut HEAP_END: usize = 0;

#[repr(C)]
struct BlockHeader {
    size: usize,
    used: bool,
}

pub fn init(start: usize, size: usize) {
    unsafe {
        HEAP_START = start;
        HEAP_END = start + size;
        let h = &mut *(HEAP_START as *mut BlockHeader);
        h.size = size - core::mem::size_of::<BlockHeader>();
        h.used = false;
    }
    crate::kernel::io::early_print("[OK] Heap initialized\n");
}

pub fn kmalloc(size: usize) -> *mut u8 {
    if size == 0 {
        return core::ptr::null_mut();
    }
    let align_size = (size + 7) & !7;
    unsafe {
        let mut cur = HEAP_START;
        while cur < HEAP_END {
            let h = &mut *(cur as *mut BlockHeader);
            let block = cur + core::mem::size_of::<BlockHeader>();
            if !h.used && h.size >= align_size {
                h.used = true;
                return block as *mut u8;
            }
            cur = block + h.size;
        }
    }
    crate::kernel::io::early_print("OOM!\n");
    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}

pub fn kfree(ptr: *mut u8) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        let h = &mut *((ptr as usize - core::mem::size_of::<BlockHeader>()) as *mut BlockHeader);
        h.used = false;
    }
}
