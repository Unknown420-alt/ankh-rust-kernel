//! Capability-based Security for ANKH Kernel

pub const CAP_READ: u8 = 0x01;
pub const CAP_WRITE: u8 = 0x02;
pub const CAP_EXEC: u8 = 0x04;
pub const CAP_CREATE: u8 = 0x08;
pub const CAP_DELETE: u8 = 0x10;

pub const CAP_NONE: u8 = 0;
pub const CAP_ALL: u8 = 0x1F;

#[derive(Debug, Clone, Copy)]
pub struct Capability {
    pub id: u64,
    pub rights: u8,
    pub object: u64,
    pub namespace: u32,
}

impl Capability {
    pub const fn new(id: u64, rights: u8, object: u64, namespace: u32) -> Self {
        Capability {
            id,
            rights,
            object,
            namespace,
        }
    }

    pub fn has_right(&self, right: u8) -> bool {
        (self.rights & right) != 0
    }

    pub fn grant(&mut self, right: u8) {
        self.rights |= right;
    }

    pub fn revoke(&mut self, right: u8) {
        self.rights &= !right;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CapNamespace {
    pub id: u32,
    pub next_cap: u64,
    pub parent: u32,
}

impl CapNamespace {
    pub const fn new(id: u32, parent: u32) -> Self {
        CapNamespace {
            id,
            next_cap: 1,
            parent,
        }
    }
}

/// Dynamic capability array using kernel heap allocator
pub struct DynamicCapArray {
    ptr: *mut Option<Capability>,
    capacity: usize,
    len: usize,
}

impl DynamicCapArray {
    pub fn new(capacity: usize) -> Self {
        let ptr = if capacity > 0 {
            crate::kernel::heap::kmalloc(capacity * core::mem::size_of::<Option<Capability>>())
                as *mut Option<Capability>
        } else {
            core::ptr::null_mut()
        };

        // Initialize all slots to None
        if !ptr.is_null() {
            unsafe {
                for i in 0..capacity {
                    ptr.add(i).write(None);
                }
            }
        }

        DynamicCapArray {
            ptr,
            capacity,
            len: 0,
        }
    }

    /// Create a const-compatible empty array for static initialization
    pub const fn const_new() -> Self {
        DynamicCapArray {
            ptr: core::ptr::null_mut(),
            capacity: 0,
            len: 0,
        }
    }

    fn grow(&mut self) {
        let new_capacity = if self.capacity == 0 {
            8
        } else {
            self.capacity * 2
        };
        let new_ptr =
            crate::kernel::heap::kmalloc(new_capacity * core::mem::size_of::<Option<Capability>>())
                as *mut Option<Capability>;

        if new_ptr.is_null() {
            return; // Allocation failed
        }

        unsafe {
            // Copy existing data
            for i in 0..self.len {
                new_ptr.add(i).write(self.ptr.add(i).read());
            }
            // Initialize remaining slots
            for i in self.len..new_capacity {
                new_ptr.add(i).write(None);
            }
            // Free old memory
            if !self.ptr.is_null() {
                crate::kernel::heap::kfree(self.ptr as *mut u8);
            }
        }

        self.ptr = new_ptr;
        self.capacity = new_capacity;
    }

    pub fn push(&mut self, value: Option<Capability>) -> Option<Capability> {
        if self.len >= self.capacity {
            self.grow();
            if self.len >= self.capacity {
                return None; // Still can't grow
            }
        }

        unsafe {
            self.ptr.add(self.len).write(value);
            self.len += 1;
        }
        value // Return the value we just inserted
    }

    pub fn get(&self, index: usize) -> Option<Capability> {
        if index >= self.len {
            return None;
        }
        unsafe { self.ptr.add(index).read() }
    }

    pub fn set(&mut self, index: usize, value: Option<Capability>) {
        if index < self.capacity {
            unsafe {
                self.ptr.add(index).write(value);
            }
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }
}

impl Drop for DynamicCapArray {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                crate::kernel::heap::kfree(self.ptr as *mut u8);
            }
        }
    }
}

pub struct CapTable {
    pub namespace: CapNamespace,
    pub capabilities: DynamicCapArray,
    pub cap_count: usize,
}

impl CapTable {
    /// Create a new CapTable with default initial capacity of 64
    pub fn new(ns_id: u32, parent: u32) -> Self {
        CapTable {
            namespace: CapNamespace::new(ns_id, parent),
            capabilities: DynamicCapArray::new(64),
            cap_count: 0,
        }
    }

    /// Create a const-compatible CapTable for static initialization
    pub const fn const_new() -> Self {
        CapTable {
            namespace: CapNamespace::new(0, 0),
            capabilities: DynamicCapArray::const_new(),
            cap_count: 0,
        }
    }

    /// Initialize the CapTable with dynamic capacity - call this before first use
    pub fn init(&mut self, ns_id: u32, parent: u32, initial_capacity: usize) {
        self.namespace = CapNamespace::new(ns_id, parent);
        self.capabilities = DynamicCapArray::new(initial_capacity);
        self.cap_count = 0;
    }

    /// Create a new CapTable with specified initial capacity
    pub fn with_capacity(ns_id: u32, parent: u32, initial_capacity: usize) -> Self {
        CapTable {
            namespace: CapNamespace::new(ns_id, parent),
            capabilities: DynamicCapArray::new(initial_capacity),
            cap_count: 0,
        }
    }

    pub fn allocate(&mut self, rights: u8, object: u64) -> Option<Capability> {
        let id = self.namespace.next_cap;
        self.namespace.next_cap += 1;

        let cap = Capability::new(id, rights, object, self.namespace.id);
        if self.capabilities.push(Some(cap)).is_some() {
            self.cap_count += 1;
            Some(cap)
        } else {
            None
        }
    }

    pub fn lookup(&self, id: u64) -> Option<Capability> {
        for i in 0..self.cap_count {
            if let Some(cap) = self.capabilities.get(i) {
                if cap.id == id {
                    return Some(cap);
                }
            }
        }
        None
    }

    pub fn revoke(&mut self, id: u64) -> bool {
        for i in 0..self.cap_count {
            if let Some(cap) = self.capabilities.get(i) {
                if cap.id == id {
                    self.capabilities.set(i, None);
                    // L21: Decrement count so slots can be reused
                    if self.cap_count > 0 { self.cap_count -= 1; }
                    return true;
                }
            }
        }
        false
    }
}

// Use const initialization for static - must call capability::init_cap_table() before first use
pub static mut KERNEL_CAP_TABLE: CapTable = CapTable::const_new();

/// Initialize the kernel capability table - called from kernel init
pub unsafe fn init_cap_table() {
    use crate::kernel::io::early_print;
    KERNEL_CAP_TABLE.init(0, 0, 64);
    early_print("[OK] Capability system initialized\n");
}

/// Legacy alias for cap_init compatibility
pub unsafe fn cap_init() {
    init_cap_table();
}

/// Result of a capability delegation operation
#[derive(Debug, Clone, Copy)]
pub struct DelegationResult {
    pub success: bool,
    pub delegated_cap_id: u64,
    pub error: &'static str,
}

/// Delegate a capability to another process's namespace
/// This creates a new capability in the target namespace with the same or reduced rights
///
/// # Arguments
/// * `source_cap` - The capability to delegate
/// * `target_namespace` - The target process's capability namespace ID
/// * `reduced_rights` - Optional rights reduction (if None, keeps original rights)
///
/// # Returns
/// * `DelegationResult` with the new capability ID or error
pub fn delegate_capability(
    source_cap: Capability,
    target_namespace: u32,
    reduced_rights: Option<u8>,
) -> DelegationResult {
    // Validate the source capability has delegate right
    if !source_cap.has_right(CAP_READ) {
        return DelegationResult {
            success: false,
            delegated_cap_id: 0,
            error: "Capability lacks READ right for delegation",
        };
    }

    // Determine final rights (can only reduce, not expand)
    let final_rights = match reduced_rights {
        Some(reduced) => {
            // Ensure we can only reduce rights, not expand
            if (reduced & !source_cap.rights) != 0 {
                return DelegationResult {
                    success: false,
                    delegated_cap_id: 0,
                    error: "Cannot expand rights during delegation",
                };
            }
            reduced
        }
        None => source_cap.rights,
    };

    // Create delegated capability in target namespace
    // The capability points to the same object but in a different namespace
    let cap_id = unsafe { KERNEL_CAP_TABLE.namespace.next_cap };
    let delegated_cap = Capability::new(
        cap_id,
        final_rights,
        source_cap.object,
        target_namespace,
    );

    // Try to add to kernel cap table (in practice, would add to target process's table)
    unsafe {
        KERNEL_CAP_TABLE.namespace.next_cap += 1;
        if KERNEL_CAP_TABLE.capabilities.push(Some(delegated_cap)).is_some() {
            KERNEL_CAP_TABLE.cap_count += 1;
            DelegationResult {
                success: true,
                delegated_cap_id: cap_id,
                error: "",
            }
        } else {
            DelegationResult {
                success: false,
                delegated_cap_id: 0,
                error: "Failed to allocate capability in target namespace",
            }
        }
    }
}

/// Check if a capability can be delegated from source to target namespace
pub fn can_delegate(source_cap: &Capability, target_namespace: u32) -> bool {
    // Must have READ right to delegate
    source_cap.has_right(CAP_READ) && source_cap.namespace != target_namespace
}

/// Revoke a delegated capability from a target namespace
pub fn revoke_delegated_capability(cap_id: u64, target_namespace: u32) -> bool {
    unsafe { KERNEL_CAP_TABLE.revoke(cap_id) }
}

/// Validate that the given process has at least one capability entry
/// in the kernel CapTable with the required right.
///
/// Called from `check_cap()` as secondary validation to ensure the
/// bitmask and the CapTable are consistent.
pub fn validate_cap_for_process(pid: u32, right: u8) -> bool {
    unsafe {
        let table = &KERNEL_CAP_TABLE;
        for i in 0..table.cap_count {
            if let Some(cap) = table.capabilities.get(i) {
                if cap.namespace == pid && cap.has_right(right) {
                    return true;
                }
            }
        }
    }
    false
}
