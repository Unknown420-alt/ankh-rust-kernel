# ANKH Kernel Security Vulnerabilities - Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Fix all 17+ security and correctness vulnerabilities in the ANKH Kernel to achieve production-ready security posture for a capability-based x86_64 microkernel.

**Architecture:** This plan implements defense-in-depth across multiple security boundaries: user/kernel isolation, capability delegation, memory safety, and CPU hardware security features. Each phase builds on the previous to establish secure foundations before adding complex features.

**Tech Stack:** Rust (no_std), x86_64 assembly, ELF64 parsing, capability-based security model

---

## Vulnerability Summary

| Severity | Count | Category |
|----------|-------|----------|
| Critical | 4+ | User pointer validation, ELF loader, capability bypass, process isolation |
| High | 4+ | Page table sharing, scheduler races, unbounded ELF parsing, heap issues |
| Medium | 3+ | Static mutex, SMEP/SMAP missing, page fault handler |

---

## Phase 1: Critical Security Fixes (Syscall Validation, ELF Loader, Capability System)

### Task 1.1: User Pointer Validation in Syscalls

**Files:**
- Modify: `src/kernel/syscall.rs:268-332` (do_read, do_write)
- Modify: `src/kernel/syscall.rs:373-386` (do_getcwd)
- Modify: `src/kernel/syscall.rs:412-437` (do_stat)
- Modify: `src/kernel/syscall.rs:439-456` (do_fstat)
- Modify: `src/kernel/syscall.rs:495-527` (do_sysinfo, do_times, do_clock_gettime)
- Modify: `src/kernel/syscall.rs:529-540` (do_nanosleep)

**Approach:**
Create a `validate_user_pointer<T>(ptr: *const T, size: usize) -> bool` function that verifies:
1. Pointer is not null
2. Pointer is in user space (0x400000 - 0x80000000 for user mode)
3. Pointer + size doesn't overflow
4. Pointer + size doesn't cross into kernel space

Add validation to all syscalls that accept user pointers. Return `-EFAULT` (-14) on validation failure.

**Step 1: Write validation helper**

```rust
/// Validates a user pointer for syscall use
/// Returns true if pointer is safe to use
pub fn validate_user_pointer(ptr: usize, size: usize) -> bool {
    // Null check
    if ptr == 0 {
        return false;
    }
    
    // Overflow check
    if ptr.checked_add(size).is_none() {
        return false;
    }
    
    // Must be in user space (0x400000 to 0x80000000)
    let end = ptr + size;
    !(ptr < 0x400000 || end > 0x80000000)
}

/// Validates a pointer is writable (user space)
pub fn validate_user_write(ptr: *mut u8, size: usize) -> bool {
    validate_user_pointer(ptr as usize, size)
}

/// Validates a pointer is readable (user space)  
pub fn validate_user_read(ptr: *const u8, size: usize) -> bool {
    validate_user_pointer(ptr as usize, size)
}
```

**Step 2: Add to do_read**

In `do_read`, after `if fd >= MAX_OPEN_FILES` check:
```rust
if !validate_user_write(buf, count) {
    return -14; // EFAULT
}
```

**Step 3: Add to do_write**

In `do_write`, after fd validation:
```rust
if !validate_user_read(buf, count) {
    return -14;
}
```

**Step 4: Add to other syscalls**

Apply similar validation to all functions accepting user pointers.

**Dependencies:** None
**Complexity:** Medium

---

### Task 1.2: Secure ELF Loader with Bounds Checking

**Files:**
- Modify: `src/kernel/syscall.rs:608-682` (do_execve)
- Modify: `src/kernel/elf.rs:75-95` (ElfHeader validation)

**Approach:**
The current ELF loader in do_execve has multiple critical flaws:
1. No validation that program headers are within file bounds
2. No validation that segment virtual addresses are in user space
3. Direct memory copy without proper alignment
4. No check for overlapping segments
5. Missing NX (no-execute) flag consideration

Implement a secure ELF loading pipeline with proper validation.

**Step 1: Enhance ElfHeader::get_program_headers with bounds checking**

```rust
pub fn get_program_headers(&self, data: &[u8]) -> Result<&[ProgramHeader], ElfError> {
    let phoff = self.e_phoff as usize;
    let phentsize = self.e_phentsize as usize;
    let phnum = self.e_phnum as usize;
    
    // Check for overflow
    let total_size = phoff.checked_add(phentsize.checked_mul(phnum).ok_or(ElfError::InvalidHeader)?);
    
    // Bounds check
    if total_size > data.len() {
        return Err(ElfError::ProgramHeadersOutOfBounds);
    }
    
    // e_phentsize must be at least size of ProgramHeader
    if phentsize < core::mem::size_of::<ProgramHeader>() {
        return Err(ElfError::InvalidPhentsize);
    }
    
    unsafe {
        Ok(core::slice::from_raw_parts(
            data.as_ptr().add(phoff) as *const ProgramHeader, 
            phnum
        ))
    }
}
```

**Step 2: Add ELF error types**

```rust
#[derive(Debug)]
pub enum ElfError {
    InvalidMagic,
    InvalidClass,
    InvalidEndian,
    InvalidHeader,
    ProgramHeadersOutOfBounds,
    InvalidPhentsize,
    InvalidSegment,
    SegmentOutOfUserSpace,
    SegmentOverlap,
    FileTooBig,
}
```

**Step 3: Add user space validation in execve**

In `do_execve`, before copying segments:
```rust
// Validate virtual address is in user space (0x400000 - 0x80000000)
if vaddr < 0x400000 || vaddr >= 0x80000000 {
    return -8; // EINVAL
}

// Validate offset is within file
if offset.checked_add(filesz).ok_or(-8)? > file_size as usize {
    return -8;
}
```

**Step 4: Check for segment overlaps**

Add validation that PT_LOAD segments don't overlap:
```rust
fn validate_no_overlap(segments: &[ProgramHeader]) -> Result<(), ElfError> {
    let mut ranges: Vec<(usize, usize)> = segments
        .iter()
        .filter(|s| s.p_type == PT_LOAD)
        .map(|s| (s.p_vaddr as usize, (s.p_vaddr + s.p_memsz) as usize))
        .collect();
    
    ranges.sort();
    for i in 1..ranges.len() {
        if ranges[i].0 < ranges[i-1].1 {
            return Err(ElfError::SegmentOverlap);
        }
    }
    Ok(())
}
```

**Dependencies:** Task 1.1 (user pointer validation builds on same concepts)
**Complexity:** High

---

### Task 1.3: Fix Capability Delegation Bypass

**Files:**
- Modify: `src/kernel/capability.rs:294-350` (delegate_capability)
- Create: `src/kernel/capability.rs` (add delegation audit logging)

**Approach:**
The current capability delegation has these flaws:
1. Uses CAP_READ as delegation right (should be CAP_DELEGATE)
2. Doesn't actually add to target namespace - adds to kernel table
3. No validation that target namespace exists
4. No checking if delegation creates cycles

**Step 1: Add CAP_DELEGATE right**

In `capability.rs`:
```rust
pub const CAP_DELEGATE: u8 = 0x20;
```

**Step 2: Fix delegate_capability function**

```rust
pub fn delegate_capability(
    source_cap: &Capability,
    target_pid: u32,
    reduced_rights: Option<u8>,
) -> Result<Capability, CapError> {
    // Must have delegate right
    if !source_cap.has_right(CAP_DELEGATE) {
        return Err(CapError::DelegationRightRequired);
    }
    
    // Cannot delegate to self
    if source_cap.namespace == target_pid {
        return Err(CapError::CannotDelegateToSelf);
    }
    
    // Get target process's capability table
    let target_table = process::get_process_mut(target_pid)
        .ok_or(CapError::TargetProcessNotFound)?;
    
    // Determine final rights (can only reduce)
    let final_rights = match reduced_rights {
        Some(reduced) => {
            if reduced & !source_cap.rights != 0 {
                return Err(CapError::CannotExpandRights);
            }
            reduced
        }
        None => source_cap.rights,
    };
    
    // Create new capability in target namespace
    let delegated = Capability::new(
        0, // ID assigned by target
        final_rights,
        source_cap.object,
        target_pid,
    );
    
    Ok(delegated)
}
```

**Step 3: Add proper capability lookups**

Replace the unsafe global KERNEL_CAP_TABLE access with process-specific capability tables:
```rust
pub fn check_capability(pid: u32, object: u64, required_right: u8) -> bool {
    if let Some(proc) = get_process(pid) {
        proc.capabilities.iter().any(|cap| {
            cap.object == object && cap.rights & required_right != 0
        })
    } else {
        false
    }
}
```

**Dependencies:** Task 1.1 (pointer validation for capability syscall args)
**Complexity:** High

---

### Task 1.4: Process Isolation (Per-Process Page Tables)

**Files:**
- Modify: `src/kernel/user.rs:112-135` (setup_user_page_tables)
- Modify: `src/kernel/process.rs` (add cr3 per process)
- Modify: `src/kernel/paging.rs` (create process-specific page tables)

**Approach:**
Currently all user processes share the same CR3 (page table). Each process must have its own isolated page table.

**Step 1: Add CR3 to Process struct**

In `process.rs`:
```rust
pub struct Process {
    // ... existing fields ...
    pub cr3: usize,           // Physical address of process's PML4
    pub page_table: Option<&'static mut PageTable>,  // Own page table
}
```

**Step 2: Create per-process page table setup**

In `user.rs`:
```rust
pub fn setup_user_page_tables(entry: usize, stack_top: usize) -> usize {
    // Allocate new page table
    let pt = PageTable::new();
    
    // Set up kernel mappings (identity map for kernel space)
    setup_kernel_mappings(pt);
    
    // Set up user space mappings
    setup_user_mappings(pt, entry, stack_top);
    
    // Get physical address for CR3
    let cr3 = pt as *const PageTable as usize;
    cr3
}

fn setup_kernel_mappings(pt: &mut PageTable) {
    // Map first 8MB for kernel (same as boot page tables)
    // Use existing VirtualMemoryManager pattern
}

fn setup_user_mappings(pt: &mut PageTable, entry: usize, stack_top: usize) {
    // Map user program at 0x400000+
    // Map user stack at 0x7FFF_xxxx
}
```

**Step 3: Update do_execve to use process-specific tables**

In `syscall.rs` do_execve:
```rust
// Get current process
let current = process::get_current_process_mut();

// Create new page table for process
let cr3 = setup_user_page_tables(entry, stack_top);
current.cr3 = cr3;

// Enter user mode with process's page tables
enter_user_mode(entry, stack_top, cr3);
```

**Step 4: Add process context switching**

In `scheduler.rs`, when switching to a user task:
```rust
pub fn switch_to_task(&mut self, task_id: usize) {
    // ... existing code ...
    
    // Switch to process's page tables
    if let Some(task) = self.tasks[task_id] {
        if !task.is_kernel {
            let cr3 = process::get_process(task.pid as u32)
                .map(|p| p.cr3)
                .unwrap_or(0);
            crate::arch::cpu::set_cr3(cr3 as u64);
        }
    }
}
```

**Dependencies:** Task 1.2 (secure ELF loading for proper memory setup)
**Complexity:** High

---

## Phase 2: Memory Safety and Isolation

### Task 2.1: Fix User/Kernel Page Table Separation

**Files:**
- Modify: `src/kernel/paging.rs` (improve PML4 setup)
- Modify: `src/kernel/user.rs` (proper separate page tables)
- Modify: `src/arch/paging.rs` (add PTE flags for security)

**Approach:**
Ensure kernel and user page tables are properly separated with no kernel memory accessible from user mode.

**Step 1: Remove USER flag from kernel mappings**

In `kernel/paging.rs`, the kernel mappings should NOT have USER flag:
```rust
// PML4[0] -> PDPT[0] (kernel space - identity mapped)
// MUST NOT have USER flag!
pml4_ref.entry(0).write(PageTableEntry::new(
    pdpt,
    PteFlags::PRESENT | PteFlags::WRITABLE,  // No USER!
));
```

**Step 2: Add NO_EXECUTE flag for user pages**

In `kernel/paging.rs` when mapping user space:
```rust
pd_user_ref.entry(i).write(PageTableEntry::new(
    paddr,
    PteFlags::PRESENT | PteFlags::WRITABLE | 
    PteFlags::USER | PteFlags::NO_EXECUTE,  // User pages non-executable
));
```

**Step 3: Verify 1GB user space boundary**

User page tables should only cover 0x40000000 - 0x80000000 (512 entries × 2MB = 1GB):
```rust
// PML4[256] maps to user space (0x40000000 / 0x40000000000 = 256)
pml4_ref.entry(256).write(PageTableEntry::new(
    pd_user,
    PteFlags::PRESENT | PteFlags::WRITABLE | PteFlags::USER,
));
```

**Dependencies:** Task 1.4 (process isolation requires separate tables)
**Complexity:** Medium

---

### Task 2.2: Implement Process Capability Namespaces

**Files:**
- Modify: `src/kernel/process.rs` (add capability table per process)
- Modify: `src/kernel/capability.rs` (namespace management)

**Approach:**
Each process needs its own capability namespace to prevent cross-process capability access.

**Step 1: Add capability table to Process**

In `process.rs`:
```rust
pub struct Process {
    // ... existing fields ...
    pub capabilities: CapTable,
}

impl Process {
    pub fn new(pid: u32, ppid: u32, name: &str) -> Self {
        let mut p = Process {
            // ... existing initialization ...
            capabilities: CapTable::new(pid, pid, 32),  // 32 initial caps
        };
        // ... rest of initialization ...
        p
    }
}
```

**Step 2: Validate capabilities on syscall**

In `syscall.rs`, before file operations:
```rust
pub fn do_open(path: *const u8, flags: u32, mode: u32) -> isize {
    // Check if process has capability to open files
    let pid = get_current_pid();
    if !capability::check_capability(pid, CAP_OBJECT_FILE, CAP_READ) {
        return -1; // EPERM
    }
    // ... rest of function ...
}
```

**Dependencies:** Task 1.3 (capability system fixes)
**Complexity:** High

---

## Phase 3: Concurrency Fixes

### Task 3.1: Add Proper Locking to Scheduler

**Files:**
- Modify: `src/kernel/scheduler.rs` (add mutex protection)
- Modify: `src/kernel/process.rs` (atomic operations)

**Approach:**
The scheduler has race conditions on task list access. Add proper synchronization.

**Step 1: Add spinlock to scheduler**

```rust
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

pub struct Scheduler {
    tasks: [Option<Task>; MAX_TASKS],
    current_task: AtomicUsize,
    task_count: AtomicUsize,
    lock: Spinlock,
}

impl Scheduler {
    pub fn new() -> Self {
        Scheduler {
            tasks: [None; MAX_TASKS],
            current_task: AtomicUsize::new(0),
            task_count: AtomicUsize::new(0),
            lock: Spinlock::new(),
        }
    }
    
    pub fn spawn_user(&self, entry: usize, stack_top: usize) -> Option<usize> {
        let _guard = self.lock.lock();
        // ... existing spawn logic ...
    }
}
```

**Step 2: Implement simple spinlock**

In `lib_no_std/src/sync.rs`:
```rust
pub struct Spinlock {
    locked: AtomicU32,
}

impl Spinlock {
    pub const fn new() -> Self {
        Spinlock { locked: AtomicU32::new(0) }
    }
    
    pub fn lock(&self) -> SpinlockGuard {
        while self.locked.swap(1, Ordering::Acquire) != 0 {
            core::hint::spin_loop();
        }
        SpinlockGuard { lock: self }
    }
}

pub struct SpinlockGuard<'a> {
    lock: &'a Spinlock,
}

impl<'a> Drop for SpinlockGuard<'a> {
    fn drop(&mut self) {
        self.lock.locked.store(0, Ordering::Release);
    }
}
```

**Step 3: Protect task state transitions**

In `scheduler.rs`:
```rust
pub fn wake_task(&self, task_id: usize) {
    let _guard = self.lock.lock();
    if let Some(ref mut task) = self.tasks[task_id] {
        if task.state == TaskState::Blocked {
            task.state = TaskState::Ready;
        }
    }
}
```

**Dependencies:** None
**Complexity:** Medium

---

### Task 3.2: Fix Heap Allocator Issues

**Files:**
- Modify: `src/kernel/heap.rs` (add safety checks, coalescing, double-free prevention)

**Approach:**
Current heap allocator has potential for:
1. No double-free detection
2. No block coalescing (fragmentation)
3. No boundary validation

**Step 1: Add metadata to each block**

```rust
#[repr(C)]
struct BlockHeader {
    size: usize,
    used: bool,
    checksum: u32,  // Detect corruption
}

impl BlockHeader {
    fn checksum(&self) -> u32 {
        // Simple checksum for corruption detection
        (self.size as u32).wrapping_add(self.used as u32).wrapping_add(0xDEADBEEF)
    }
    
    fn validate(&self) -> bool {
        self.checksum == self.checksum()
    }
}
```

**Step 2: Add boundary validation in kmalloc**

```rust
pub fn kmalloc(size: usize) -> *mut u8 {
    // ... existing size alignment ...
    
    unsafe {
        let mut cur = HEAP_START;
        while cur < HEAP_END {
            let h = &mut *(cur as *mut BlockHeader);
            
            // Validate block integrity
            if !h.validate() {
                panic!("Heap corruption detected!");
            }
            
            let block = cur + core::mem::size_of::<BlockHeader>();
            if !h.used && h.size >= align_size {
                // Check next block exists and is valid
                let next = block + h.size;
                if next < HEAP_END {
                    let next_h = &*(next as *const BlockHeader);
                    if !next_h.validate() {
                        panic!("Heap corruption in next block!");
                    }
                }
                
                h.used = true;
                return block as *mut u8;
            }
            cur = block + h.size;
        }
    }
    // ... OOM handling ...
}
```

**Step 3: Add double-free prevention**

```rust
pub fn kfree(ptr: *mut u8) {
    if ptr.is_null() {
        return;
    }
    
    unsafe {
        let h = &mut *((ptr as usize - core::mem::size_of::<BlockHeader>()) as *mut BlockHeader);
        
        // Validate before freeing
        if !h.validate() {
            panic!("Freeing corrupted block!");
        }
        
        if !h.used {
            panic!("Double-free detected!");
        }
        
        h.used = false;
    }
}
```

**Step 4: Add coalescing**

```rust
fn coalesce_free_blocks() {
    unsafe {
        let mut cur = HEAP_START;
        while cur < HEAP_END {
            let h = &mut *(cur as *mut BlockHeader);
            if !h.used {
                let block = cur + core::mem::size_of::<BlockHeader>();
                let next = block + h.size;
                
                if next < HEAP_END {
                    let next_h = &*(next as *const BlockHeader);
                    if !next_h.used {
                        // Coalesce
                        h.size += core::mem::size_of::<BlockHeader>() + next_h.size;
                    }
                }
            }
            cur += core::mem::size_of::<BlockHeader>() + h.size;
        }
    }
}
```

**Dependencies:** Task 3.1 (scheduler locking first)
**Complexity:** Medium

---

## Phase 4: Hardening

### Task 4.1: Enable SMEP and SMAP CPU Features

**Files:**
- Modify: `src/main.rs` (enable CPU security features)
- Modify: `src/arch/cpu.rs` (add SMEP/SMAP detection)
- Modify: `src/arch/boot.rs` (enable in early boot)

**Approach:**
SMEP (Supervisor Mode Execution Prevention) and SMAP (Supervisor Mode Access Prevention) prevent kernel from executing or accessing user memory.

**Step 1: Add SMEP/SMAP to CpuFeatures**

In `arch/cpu.rs`:
```rust
pub struct CpuFeatures {
    // ... existing fields ...
    pub has_smep: bool,
    pub has_smap: bool,
}

impl CpuFeatures {
    pub fn detect() -> Self {
        let cpuid = raw_cpuid::CpuId::new();
        
        // Check for SMEP (CPUID.07H.EBX[7])
        let has_smep = cpuid.get_feature_info()
            .map(|f| f.has_smep())
            .unwrap_or(false);
            
        // Check for SMAP (CPUID.07H.EBX[20])  
        let has_smap = cpuid.get_feature_info()
            .map(|f| f.has_smap())
            .unwrap_or(false);
            
        CpuFeatures { /* ... */ has_smep, has_smap }
    }
}
```

**Step 2: Enable in boot sequence**

In `arch/boot.rs`:
```rust
pub fn init(boot_info: *const u8) {
    // ... existing init ...
    
    // Enable SMEP and SMAP after paging is set up
    enable_smep_smap();
}

fn enable_smep_smap() {
    unsafe {
        // Read CR4
        let cr4: u64;
        core::arch::asm!("mov %cr4, %rax", out("rax") cr4);
        
        // Set SMEP bit (bit 20)
        cr4 |= 1 << 20;
        
        // Set SMAP bit (bit 21)  
        cr4 |= 1 << 21;
        
        // Write CR4
        core::arch::asm!("mov %rax, %cr4", in("rax") cr4);
    }
}
```

**Step 3: Update main.rs to report features**

In `main.rs`:
```rust
let f = arch::cpu::CpuFeatures::detect();
// ... existing feature printing ...
if f.has_smep {
    kernel::io::early_print(" SMEP");
}
if f.has_smap {
    kernel::io::early_print(" SMAP");
}
```

**Dependencies:** None (can be done early)
**Complexity:** Low

---

### Task 4.2: Fix Page Fault Handler with Proper Error Handling

**Files:**
- Modify: `src/arch/isr.rs:248-254` (isr_page_fault)
- Create: `src/kernel/fault.rs` (page fault handling)

**Approach:**
The current page fault handler just loops - it should properly handle faults, distinguish user/kernel faults, and provide debugging info.

**Step 1: Add fault information capture**

```rust
#[repr(C)]
pub struct PageFaultInfo {
    pub address: usize,
    pub error_code: u64,
}

impl PageFaultInfo {
    pub fn was_write(&self) -> bool {
        self.error_code & 0x02 != 0
    }
    
    pub fn was_user_mode(&self) -> bool {
        self.error_code & 0x04 != 0
    }
    
    pub fn was_reserved_bit(&self) -> bool {
        self.error_code & 0x08 != 0
    }
    
    pub fn was_instruction_fetch(&self) -> bool {
        self.error_code & 0x10 != 0
    }
}
```

**Step 2: Implement proper page fault handler**

```rust
#[no_mangle]
pub extern "C" fn isr_page_fault(error_code: u64) {
    // Get faulting address from CR2
    let fault_addr: usize;
    unsafe {
        core::arch::asm!("mov %cr2, %rax", out("rax") fault_addr);
    }
    
    let info = PageFaultInfo {
        address: fault_addr,
        error_code,
    };
    
    handle_page_fault(info);
}

fn handle_page_fault(info: PageFaultInfo) {
    use crate::kernel::io::early_print;
    
    early_print("Page Fault at address: 0x");
    early_print_hex(info.address as u64);
    early_print("\n");
    
    if info.was_user_mode() {
        early_print("  [User Mode Fault]\n");
        // Send SIGSEGV to user process
        // For now, kill the process
        unsafe {
            early_print("  Killing user process due to page fault\n");
        }
        crate::kernel::syscall::do_exit(11); // SIGSEGV
    } else {
        early_print("  [Kernel Fault - BUG!]\n");
        early_print("  Write: ");
        early_print(if info.was_write() { "yes" } else { "no" });
        early_print("\n");
        
        // In kernel, this is a bug
        panic!("Kernel page fault!");
    }
}
```

**Step 3: Add CR2 reading function to cpu.rs**

In `arch/cpu.rs`:
```rust
#[inline]
pub unsafe fn cr2() -> usize {
    let result: usize;
    core::arch::asm!("mov %cr2, %rax", out("rax") result);
    result
}
```

**Dependencies:** Task 4.1 (SMEP will cause faults on user exec)
**Complexity:** Low

---

### Task 4.3: Add Static Mutex Safety

**Files:**
- Modify: `src/kernel/syscall.rs` (OPEN_FILES usage)
- Modify: `src/kernel/capability.rs` (KERNEL_CAP_TABLE usage)
- Modify: `src/kernel/process.rs` (PROCESSES usage)

**Approach:**
Replace unsafe static mut usage with properly locked equivalents.

**Step 1: Create thread-safe file descriptor table**

```rust
use lib_no_std::sync::Spinlock;

pub struct FileDescriptorTable {
    entries: [Option<FileDescriptor>; MAX_OPEN_FILES],
    lock: Spinlock,
}

impl FileDescriptorTable {
    pub const fn new() -> Self {
        FileDescriptorTable {
            entries: [None; MAX_OPEN_FILES],
            lock: Spinlock::new(),
        }
    }
    
    pub fn alloc_fd(&self) -> Option<usize> {
        let _guard = self.lock.lock();
        for i in 0..MAX_OPEN_FILES {
            if self.entries[i].is_none() {
                return Some(i);
            }
        }
        None
    }
    
    pub fn get(&self, fd: usize) -> Option<FileDescriptor> {
        let _guard = self.lock.lock();
        if fd < MAX_OPEN_FILES {
            self.entries[fd]
        } else {
            None
        }
    }
    
    pub fn set(&self, fd: usize, file: FileDescriptor) {
        let _guard = self.lock.lock();
        if fd < MAX_OPEN_FILES {
            self.entries[fd] = Some(file);
        }
    }
}
```

**Step 2: Replace OPEN_FILES with FileDescriptorTable**

In `syscall.rs`:
```rust
pub static FD_TABLE: FileDescriptorTable = FileDescriptorTable::new();

pub fn do_read(fd: usize, buf: *mut u8, count: usize) -> isize {
    // Get file - locking handled internally
    let file = match FD_TABLE.get(fd) {
        Some(f) => f,
        None => return -9,
    };
    // ... rest of function ...
}
```

**Dependencies:** Task 3.1 (spinlock implementation)
**Complexity:** Medium

---

## Phase 5: Testing and Verification

### Task 5.1: Create Security Tests

**Files:**
- Create: `tests/security_test.rs`

**Approach:**
Create tests that verify security boundaries.

**Step 1: Test user pointer validation**

```rust
#[test]
fn test_user_pointer_validation() {
    // Valid user pointers should pass
    assert!(validate_user_pointer(0x400000, 100));
    assert!(validate_user_pointer(0x7FFF_0000, 4096));
    
    // Kernel pointers should fail
    assert!(!validate_user_pointer(0x100000, 100));
    assert!(!validate_user_pointer(0xFFFF_8000_0000_0000, 100));
    
    // Null should fail
    assert!(!validate_user_pointer(0, 100));
    
    // Overflow should fail
    assert!(!validate_user_pointer(0x7FFF_0000, 0x10000));
}
```

**Step 2: Test ELF validation**

```rust
#[test]
fn test_elf_bounds_checking() {
    // Valid ELF should pass
    let valid_elf = create_valid_elf_header();
    assert!(valid_elf.is_valid());
    
    // Invalid bounds should fail
    let mut overflow = create_valid_elf_header();
    overflow.e_phoff = 0xFFFF_FFFF;
    assert!(overflow.get_program_headers(&[0u8; 10]).is_err());
}
```

**Dependencies:** All previous tasks
**Complexity:** Low

---

### Task 5.2: Integration Testing with QEMU

**Files:**
- Modify: `build_ankh.sh` (add testing targets)

**Step 1: Create test script**

```bash
#!/bin/bash
# test_security.sh

# Build
cargo build --release

# Create ISO
./build_ankh.sh

# Test in QEMU with network
qemu-system-x86_64 \
    -cdrom ankh.iso \
    -m 128 \
    -net nic \
    -net user,hostfwd=tcp::5555-:22 \
    -serial stdio \
    -d int \
    -D qemu.log

# Check for panics in log
grep -i "panic\|fault\|error" qemu.log
```

**Step 2: Test user mode execution**

```bash
# In QEMU, test user program
# From shell:
# cat /bin/hello
# Should load and execute ELF securely
```

**Dependencies:** All implementation tasks
**Complexity:** Low

---

## Implementation Order Summary

```
Phase 1 (Critical)
├── Task 1.1: User Pointer Validation (Week 1)
├── Task 1.2: ELF Loader Security (Week 1-2)
├── Task 1.3: Capability Delegation Fix (Week 2)
└── Task 1.4: Process Isolation (Week 2-3)

Phase 2 (Memory Safety)
├── Task 2.1: Page Table Separation (Week 3)
└── Task 2.2: Process Capability Namespaces (Week 3-4)

Phase 3 (Concurrency)
├── Task 3.1: Scheduler Locking (Week 4)
└── Task 3.2: Heap Safety (Week 4-5)

Phase 4 (Hardening)
├── Task 4.1: SMEP/SMAP (Week 5)
├── Task 4.2: Page Fault Handler (Week 5)
└── Task 4.3: Static Mutex Safety (Week 5-6)

Phase 5 (Testing)
├── Task 5.1: Security Tests (Week 6)
└── Task 5.2: Integration Testing (Week 6)
```

## Risk Assessment

| Task | Risk Level | Mitigation |
|------|-------------|------------|
| 1.1 Pointer Validation | Medium | Thorough testing, defensive programming |
| 1.2 ELF Loader | High | Comprehensive bounds checking, test malformed ELFs |
| 1.3 Capabilities | High | Audit delegation logic, no cycles |
| 1.4 Process Isolation | High | Test with multiple processes |
| 2.1 Page Tables | Medium | Verify kernel not accessible from user |
| 3.1 Scheduler | Medium | Stress test with many processes |
| 4.1 SMEP/SMAP | Low | Enable last, verify works on target CPU |

## Success Criteria

- [ ] All syscalls validate user pointers
- [ ] ELF loader rejects malformed/hostile binaries  
- [ ] Each process has isolated page tables
- [ ] Capability delegation requires proper rights
- [ ] Scheduler operations are atomic
- [ ] Heap has corruption/double-free detection
- [ ] SMEP/SMAP enabled on capable CPUs
- [ ] Page faults handled correctly
- [ ] Basic tests pass in QEMU
