//! CPU identification and control

#![allow(unused)]

pub mod msr {
    pub const IA32_APIC_BASE: u32 = 0x1B;
    pub const IA32_EFER: u32 = 0xC0000080;
}

#[inline]
pub unsafe fn rdmsr(msr: u32) -> u64 {
    let (lo, hi): (u32, u32);
    core::arch::asm!(
        "rdmsr",
        in("cx") msr,
        out("eax") lo,
        out("edx") hi
    );
    ((hi as u64) << 32) | (lo as u64)
}

#[inline]
pub unsafe fn wrmsr(msr: u32, value: u64) {
    core::arch::asm!(
        "wrmsr",
        in("cx") msr,
        in("eax") (value & 0xFFFFFFFF) as u32,
        in("edx") (value >> 32) as u32
    );
}

#[inline]
pub unsafe fn cr0() -> u64 {
    let result: u64;
    core::arch::asm!("mov %cr0, %rax", out("rax") result);
    result
}

#[inline]
pub unsafe fn cr3() -> u64 {
    let result: u64;
    core::arch::asm!("mov cr3, rax", out("rax") result);
    result
}

#[inline]
pub unsafe fn set_cr3(value: u64) {
    core::arch::asm!("mov rax, cr3", in("rax") value);
}

pub struct CpuFeatures {
    pub has_tsc: bool,
    pub has_apic: bool,
    pub has_sse: bool,
    pub has_avx: bool,
    pub has_nx: bool,
}

#[inline]
pub unsafe fn reboot() -> ! {
    // Keyboard controller reboot
    core::ptr::write_volatile(0x64 as *mut u8, 0xFE);
    loop {
        core::arch::asm!("hlt");
    }
}

impl CpuFeatures {
    pub fn detect() -> Self {
        let cpuid = raw_cpuid::CpuId::new();

        if let Some(features) = cpuid.get_feature_info() {
            let has_tsc = features.has_tsc();
            let has_apic = features.has_apic();
            let has_sse = features.has_sse();
            let has_avx = features.has_avx();

            let has_nx = false;

            return CpuFeatures {
                has_tsc,
                has_apic,
                has_sse,
                has_avx,
                has_nx,
            };
        }

        CpuFeatures {
            has_tsc: false,
            has_apic: false,
            has_sse: false,
            has_avx: false,
            has_nx: false,
        }
    }
}

pub fn cpu_vendor() -> [u8; 12] {
    let cpuid = raw_cpuid::CpuId::new();
    if let Some(v) = cpuid.get_vendor_info() {
        let mut bytes = [0u8; 12];
        let vendor_str = v.as_str();
        bytes[..12].copy_from_slice(vendor_str.as_bytes());
        return bytes;
    }
    [0u8; 12]
}
