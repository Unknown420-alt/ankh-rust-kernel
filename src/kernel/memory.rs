//! Physical Memory Manager

/// Memory block size for allocation (4KB pages)
const PAGE_SIZE: usize = 4096;

/// Maximum physical memory we can manage (256MB for now)
const MAX_MEMORY: usize = 256 * 1024 * 1024;

pub struct PhysicalMemoryManager {
    /// Bitmap of allocated pages (true = allocated)
    bitmap: *mut u64,
    /// Total number of pages
    total_pages: usize,
    /// Number of free pages
    free_pages: usize,
}

impl PhysicalMemoryManager {
    /// Initialize the physical memory manager
    ///
    /// # Safety
    /// This function modifies the bitmap in memory and should only be called once
    pub unsafe fn new(kernel_end: usize) -> Self {
        let bitmap_size = (MAX_MEMORY / PAGE_SIZE) / 8;
        let bitmap_pages = (bitmap_size + PAGE_SIZE - 1) / PAGE_SIZE;

        // Start bitmap after kernel
        let bitmap_start = kernel_end;

        // Reserve pages for bitmap
        let bitmap_ptr = bitmap_start as *mut u64;

        // Zero the bitmap before use (uninitialized memory contains garbage)
        core::ptr::write_bytes(bitmap_ptr as *mut u8, 0, bitmap_size);

        // Reserve kernel pages
        let kernel_pages = (kernel_end + PAGE_SIZE - 1) / PAGE_SIZE;

        let mut pmm = PhysicalMemoryManager {
            bitmap: bitmap_ptr,
            total_pages: MAX_MEMORY / PAGE_SIZE,
            free_pages: (MAX_MEMORY / PAGE_SIZE) - kernel_pages - bitmap_pages,
        };

        // Mark kernel pages as allocated
        for _ in 0..kernel_pages + bitmap_pages {
            pmm.allocate_page();
        }

        pmm
    }

    /// Allocate a physical page
    /// Returns the physical address of the page, or 0 if out of memory
    pub fn allocate_page(&mut self) -> usize {
        if self.free_pages == 0 {
            return 0;
        }

        let bitmap = self.bitmap;

        // Find a free page
        for i in 0..self.total_pages {
            let word = i / 64;
            let bit = i % 64;

            if unsafe { bitmap.add(word).read_volatile() & (1 << bit) } == 0 {
                // Mark as allocated
                unsafe {
                    bitmap
                        .add(word)
                        .write_volatile(bitmap.add(word).read_volatile() | (1 << bit));
                }
                self.free_pages -= 1;
                return i * PAGE_SIZE;
            }
        }

        0
    }

    /// Free a physical page
    pub fn free_page(&mut self, addr: usize) {
        let page = addr / PAGE_SIZE;
        if page >= self.total_pages {
            return;
        }

        let bitmap = self.bitmap;
        let word = page / 64;
        let bit = page % 64;

        unsafe {
            bitmap
                .add(word)
                .write_volatile(bitmap.add(word).read_volatile() & !(1 << bit));
        }
        self.free_pages += 1;
    }

    /// Get number of free pages
    pub fn free_pages(&self) -> usize {
        self.free_pages
    }

    /// Get total pages
    pub fn total_pages(&self) -> usize {
        self.total_pages
    }
}
