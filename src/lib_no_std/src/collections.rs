//! Minimal collections for no_std environments

/// Simple Vec implementation
pub mod vec {
    use core::mem::MaybeUninit;
    
    pub struct Vec<T> {
        ptr: *mut T,
        len: usize,
        cap: usize,
    }
    
    impl<T> Vec<T> {
        pub const fn new() -> Self {
            Vec {
                ptr: core::ptr::null_mut(),
                len: 0,
                cap: 0,
            }
        }
        
        pub fn push(&mut self, value: T) {
            if self.len >= self.cap {
                let new_cap = if self.cap == 0 { 4 } else { self.cap * 2 };
                let new_ptr = if self.cap == 0 {
                    let layout = core::alloc::Layout::new::<T>();
                    unsafe { core::alloc::alloc(layout) } as *mut T
                } else {
                    let layout = core::alloc::Layout::array::<T>(new_cap).unwrap();
                    unsafe { core::alloc::realloc(self.ptr as *mut u8, 
                        core::alloc::Layout::array::<T>(self.cap).unwrap(), 
                        layout.size()) } as *mut T
                };
                if new_ptr.is_null() {
                    panic!("Out of memory");
                }
                self.ptr = new_ptr;
                self.cap = new_cap;
            }
            unsafe {
                self.ptr.add(self.len).write(value);
            }
            self.len += 1;
        }
        
        pub fn len(&self) -> usize { self.len }
        
        pub fn is_empty(&self) -> bool { self.len == 0 }
        
        pub fn get(&self, index: usize) -> Option<&T> {
            if index < self.len {
                unsafe { Some(&*self.ptr.add(index)) }
            } else {
                None
            }
        }
    }
    
    impl<T: Clone> Clone for Vec<T> {
        fn clone(&self) -> Self {
            let mut v = Vec::new();
            for i in 0..self.len {
                unsafe { v.push((*self.ptr.add(i)).clone()); }
            }
            v
        }
    }
    
    impl<T> Drop for Vec<T> {
        fn drop(&mut self) {
            if !self.ptr.is_null() {
                unsafe {
                    for i in 0..self.len {
                        self.ptr.add(i).drop_in_place();
                    }
                    let layout = core::alloc::Layout::array::<T>(self.cap).unwrap();
                    core::alloc::dealloc(self.ptr as *mut u8, layout);
                }
            }
        }
    }
}

/// Simple Box implementation  
pub mod box_ {
    pub struct Box<T: ?Sized>(*mut T);
    
    impl<T> Box<T> {
        pub fn new(value: T) -> Self {
            let layout = core::alloc::Layout::new::<T>();
            let ptr = unsafe { core::alloc::alloc(layout) } as *mut T;
            if ptr.is_null() {
                panic!("Out of memory");
            }
            unsafe { ptr.write(value); }
            Box(ptr)
        }
        
        pub unsafe fn from_raw(ptr: *mut T) -> Self {
            Box(ptr)
        }
        
        pub fn into_raw(b: Box<T>) -> *mut T {
            let p = b.0;
            core::mem::forget(b);
            p
        }
        
        pub fn as_ref(&self) -> &T {
            unsafe { &*self.0 }
        }
        
        pub fn as_mut(&mut self) -> &mut T {
            unsafe { &mut *self.0 }
        }
    }
    
    impl<T: ?Sized> Drop for Box<T> {
        fn drop(&mut self) {
            unsafe { core::ptr::drop_in_place(self.0) }
        }
    }
}

/// Option type extensions
pub mod option {
    pub trait OptionExt<T> {
        fn expect_or(self, default: T) -> T;
    }
    
    impl<T> OptionExt<T> for Option<T> {
        fn expect_or(self, default: T) -> T {
            match self {
                Some(v) => v,
                None => default,
            }
        }
    }
}
