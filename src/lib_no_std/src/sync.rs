//! Synchronization primitives for no_std

/// Spinlock implementation
pub mod spin {
    use core::sync::atomic::{AtomicBool, Ordering};
    
    pub struct SpinLock {
        locked: AtomicBool,
    }
    
    impl SpinLock {
        pub const fn new() -> Self {
            SpinLock {
                locked: AtomicBool::new(false),
            }
        }
        
        #[inline]
        pub fn lock(&self) {
            while self.locked.swap(true, Ordering::Acquire) {
                while self.locked.load(Ordering::Relaxed) {
                    core::hint::spin_loop();
                }
            }
        }
        
        #[inline]
        pub fn unlock(&self) {
            self.locked.store(false, Ordering::Release);
        }
        
        pub fn try_lock(&self) -> bool {
            !self.locked.swap(true, Ordering::Acquire)
        }
    }
    
    impl Default for SpinLock {
        fn default() -> Self {
            Self::new()
        }
    }
    
    /// Guard for automatic unlocking
    pub struct SpinLockGuard<'a> {
        lock: &'a SpinLock,
    }
    
    impl<'a> SpinLockGuard<'a> {
        pub fn new(lock: &'a SpinLock) -> Self {
            lock.lock();
            SpinLockGuard { lock }
        }
    }
    
    impl<'a> Drop for SpinLockGuard<'a> {
        fn drop(&mut self) {
            self.lock.unlock();
        }
    }
    
    impl<'a> core::ops::Deref for SpinLockGuard<'a> {
        type Target = ();
        fn deref(&self) -> &Self::Target {
            unsafe { &*self.lock as *const _ as *const () }
        }
    }
}

/// Mutex (alias for SpinLock in no_std context)
pub mod mutex {
    pub use super::spin::SpinLock;
    pub use super::spin::SpinLockGuard;
}

/// Atomic operations wrapper
pub mod atomic {
    pub use core::sync::atomic::*;
    
    /// Atomic pointer for no_std
    pub struct AtomicPtr<T> {
        ptr: core::sync::atomic::AtomicUsize,
        _phantom: core::marker::PhantomData<T>,
    }
    
    impl<T> AtomicPtr<T> {
        pub const fn new(ptr: *mut T) -> Self {
            AtomicPtr {
                ptr: core::sync::atomic::AtomicUsize::new(ptr as usize),
                _phantom: core::marker::PhantomData,
            }
        }
        
        pub fn load(&self, order: Ordering) -> *mut T {
            self.ptr.load(order) as *mut T
        }
        
        pub fn store(&self, ptr: *mut T, order: Ordering) {
            self.ptr.store(ptr as usize, order);
        }
        
        pub fn swap(&self, ptr: *mut T, order: Ordering) -> *mut T {
            self.ptr.swap(ptr as usize, order) as *mut T
        }
        
        pub fn compare_exchange(
            &self,
            current: *mut T,
            new: *mut T,
            success: Ordering,
            failure: Ordering,
        ) -> Result<*mut T, *mut T> {
            self.ptr.compare_exchange(current as usize, new as usize, success, failure)
                .map(|v| v as *mut T)
                .map_err(|v| v as *mut T)
        }
    }
}

/// Semaphore (basic implementation)
pub mod semaphore {
    use core::sync::atomic::{AtomicU32, Ordering};
    
    pub struct Semaphore {
        count: AtomicU32,
    }
    
    impl Semaphore {
        pub const fn new(count: u32) -> Self {
            Semaphore {
                count: AtomicU32::new(count),
            }
        }
        
        pub fn acquire(&self) {
            loop {
                let current = self.count.load(Ordering::Acquire);
                if current > 0 {
                    if self.count.compare_exchange(current, current - 1, 
                        Ordering::Acquire, Ordering::Acquire).is_ok() {
                        return;
                    }
                }
                core::hint::spin_loop();
            }
        }
        
        pub fn release(&self) {
            self.count.fetch_add(1, Ordering::Release);
        }
        
        pub fn try_acquire(&self) -> bool {
            loop {
                let current = self.count.load(Ordering::Acquire);
                if current > 0 {
                    return self.count.compare_exchange(current, current - 1,
                        Ordering::Acquire, Ordering::Acquire).is_ok();
                }
                return false;
            }
        }
    }
}
