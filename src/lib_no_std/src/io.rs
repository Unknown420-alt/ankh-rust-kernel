//! I/O operations for kernel

/// Port-mapped I/O (x86)
pub mod port {
    use core::ptr;
    
    /// Read from 8-bit port
    #[inline]
    pub unsafe fn inb(port: u16) -> u8 {
        let result: u8;
        asm!("inb %dx, %al" : "={al}"(result) : "{dx}"(port));
        result
    }
    
    /// Read from 16-bit port
    #[inline]
    pub unsafe fn inw(port: u16) -> u16 {
        let result: u16;
        asm!("inw %dx, %ax" : "={ax}"(result) : "{dx}"(port));
        result
    }
    
    /// Read from 32-bit port
    #[inline]
    pub unsafe fn inl(port: u16) -> u32 {
        let result: u32;
        asm!("inl %dx, %eax" : "={eax}"(result) : "{dx}"(port));
        result
    }
    
    /// Write to 8-bit port
    #[inline]
    pub unsafe fn outb(port: u16, value: u8) {
        asm!("outb %al, %dx" : : "{dx}"(port), "{al}"(value));
    }
    
    /// Write to 16-bit port
    #[inline]
    pub unsafe fn outw(port: u16, value: u16) {
        asm!("outw %ax, %dx" : : "{dx}"(port), "{ax}"(value));
    }
    
    /// Write to 32-bit port
    #[inline]
    pub unsafe fn outl(port: u16, value: u32) {
        asm!("outl %eax, %dx" : : "{dx}"(port), "{eax}"(value));
    }
}

/// Memory-mapped I/O
pub mod mmio {
    /// Read from memory-mapped address
    #[inline]
    pub unsafe fn read<T>(addr: *const T) -> T {
        ptr::read_volatile(addr)
    }
    
    /// Write to memory-mapped address
    #[inline]
    pub unsafe fn write<T>(addr: *mut T, value: T) {
        ptr::write_volatile(addr, value);
    }
    
    /// Read 8-bit value
    #[inline]
    pub unsafe fn read8(addr: *const u8) -> u8 {
        ptr::read_volatile(addr)
    }
    
    /// Read 16-bit value
    #[inline]
    pub unsafe fn read16(addr: *const u16) -> u16 {
        ptr::read_volatile(addr)
    }
    
    /// Read 32-bit value
    #[inline]
    pub unsafe fn read32(addr: *const u32) -> u32 {
        ptr::read_volatile(addr)
    }
    
    /// Read 64-bit value
    #[inline]
    pub unsafe fn read64(addr: *const u64) -> u64 {
        ptr::read_volatile(addr)
    }
    
    /// Write 8-bit value
    #[inline]
    pub unsafe fn write8(addr: *mut u8, value: u8) {
        ptr::write_volatile(addr, value)
    }
    
    /// Write 16-bit value
    #[inline]
    pub unsafe fn write16(addr: *mut u16, value: u16) {
        ptr::write_volatile(addr, value)
    }
    
    /// Write 32-bit value
    #[inline]
    pub unsafe fn write32(addr: *mut u32, value: u32) {
        ptr::write_volatile(addr, value)
    }
    
    /// Write 64-bit value
    #[inline]
    pub unsafe fn write64(addr: *mut u64, value: u64) {
        ptr::write_volatile(addr, value)
    }
}

/// CPU I/O instructions
pub mod cpu {
    /// Enable interrupts
    #[inline]
    pub unsafe fn sti() {
        asm!("sti");
    }
    
    /// Disable interrupts
    #[inline]
    pub unsafe fn cli() {
        asm!("cli");
    }
    
    /// Halt the CPU
    #[inline]
    pub unsafe fn hlt() {
        asm!("hlt");
    }
    
    /// No-operation
    #[inline]
    pub unsafe fn nop() {
        asm!("nop");
    }
    
    /// Wait instruction
    #[inline]
    pub unsafe fn wait() {
        asm!("wait");
    }
    
    /// Read CR0
    #[inline]
    pub unsafe fn cr0() -> u64 {
        let result: u64;
        asm!("mov %cr0, %rax" : "={rax}"(result));
        result
    }
    
    /// Write CR0
    #[inline]
    pub unsafe fn set_cr0(value: u64) {
        asm!("mov %rax, %cr0" : : "{rax}"(value));
    }
    
    /// Read CR3
    #[inline]
    pub unsafe fn cr3() -> u64 {
        let result: u64;
        asm!("mov %cr3, %rax" : "={rax}"(result));
        result
    }
    
    /// Write CR3
    #[inline]
    pub unsafe fn set_cr3(value: u64) {
        asm!("mov %rax, %cr3" : : "{rax}"(value));
    }
    
    /// Read CR4
    #[inline]
    pub unsafe fn cr4() -> u64 {
        let result: u64;
        asm!("mov %cr4, %rax" : "={rax}"(result));
        result
    }
    
    /// Write CR4
    #[inline]
    pub unsafe fn set_cr4(value: u64) {
        asm!("mov %rax, %cr4" : : "{rax}"(value));
    }
    
    /// Read model-specific register
    #[inline]
    pub unsafe fn rdmsr(msr: u32) -> u64 {
        let lo: u32;
        let hi: u32;
        core::arch::asm!("rdmsr", in("ecx") msr, out("eax") lo, out("edx") hi);
        ((hi as u64) << 32) | (lo as u64)
    }
    
    /// Write model-specific register
    #[inline]
    pub unsafe fn wrmsr(msr: u32, value: u64) {
        asm!("wrmsr" : : "{cx}"(msr), "{rax}"(value & 0xFFFFFFFF), "{rdx}"(value >> 32));
    }
    
    /// Invalidate TLB entry
    #[inline]
    pub unsafe fn invlpg(addr: *const ()) {
        asm!("invlpg (%rax)" : : "{rax}"(addr));
    }
    
    /// Load IDTR
    #[inline]
    pub unsafe fn lidt(addr: *const ()) {
        asm!("lidt (%rax)" : : "{rax}"(addr));
    }
    
    /// Load GDTR
    #[inline]
    pub unsafe fn lgdt(addr: *const ()) {
        asm!("lgdt (%rax)" : : "{rax}"(addr));
    }
    
    /// Store IDTR
    #[inline]
    pub unsafe fn sidt(addr: *mut ()) {
        asm!("sidt (%rax)" : : "{rax}"(addr));
    }
    
    /// Read RFLAGS
    #[inline]
    pub fn rflags() -> u64 {
        let result: u64;
        unsafe { asm!("pushfq; pop %rax" : "={rax}"(result)) };
        result
    }
    
    /// Set RFLAGS
    #[inline]
    pub fn set_rflags(value: u64) {
        unsafe { asm!("push %rax; popfq" : : "{rax}"(value)); }
    }

    /// STAC (Set AC Flag) — allow supervisor-mode access to user pages
    #[cfg(target_arch = "x86_64")]
    #[inline]
    pub unsafe fn stac() {
        asm!("stac");
    }

    /// CLAC (Clear AC Flag) — disallow supervisor-mode access to user pages
    #[cfg(target_arch = "x86_64")]
    #[inline]
    pub unsafe fn clac() {
        asm!("clac");
    }
}

/// Guard type that re-enables SMAP on drop when access to user memory is no longer needed.
#[cfg(target_arch = "x86_64")]
pub struct AccessGuard;

#[cfg(target_arch = "x86_64")]
impl Drop for AccessGuard {
    fn drop(&mut self) {
        // Safety: runs in kernel mode; AC flag is set from allow_user_access()
        unsafe { cpu::clac() };
    }
}

#[cfg(target_arch = "x86_64")]
impl AccessGuard {
    /// Temporarily disable SMAP to access user memory.
    /// SMAP prevents the kernel from accessing user-space pages;
    /// this function disables that protection via the STAC instruction.
    /// The protection is automatically re-enabled when the returned guard is dropped.
    #[inline]
    pub fn allow() -> Self {
        // Safety: SMAP was previously enabled by the kernel, CPU supports it
        unsafe { cpu::stac() };
        AccessGuard
    }
}

/// Temporarily disable SMAP to access user memory. Returns an `AccessGuard`
/// that re-enables SMAP on drop.
#[cfg(target_arch = "x86_64")]
#[inline]
pub fn allow_user_access() -> AccessGuard {
    AccessGuard::allow()
}

/// Run a closure with SMAP disabled. SMAP is re-enabled after the closure returns.
#[cfg(target_arch = "x86_64")]
#[inline]
pub fn with_user_access<T>(f: impl FnOnce() -> T) -> T {
    let _guard = allow_user_access();
    f()
}
