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
    core::arch::asm!("mov rax, cr3", out("rax") result);
    result
}

#[inline]
pub unsafe fn set_cr3(value: u64) {
    core::arch::asm!("mov cr3, rax", in("rax") value);
}

pub struct CpuFeatures {
    pub has_tsc: bool,
    pub has_apic: bool,
    pub has_sse: bool,
    pub has_avx: bool,
    pub has_nx: bool,
    /// SMEP (CR4 bit 20): prevents kernel from executing user-mode code
    pub has_smep: bool,
    /// SMAP (CR4 bit 21): prevents kernel from accessing user-mode data
    pub has_smap: bool,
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

            // NX (Execute Disable) — check CPUID leaf 0x80000001, EDX bit 11
            let has_nx = {
                let leaf: u32 = 0x80000001;
                let mut eax: u32 = 0;
                let mut ecx: u32 = 0;
                let mut edx: u32 = 0;
                unsafe {
                    core::arch::asm!(
                        "cpuid",
                        inout("eax") leaf => eax,
                        lateout("ecx") ecx,
                        lateout("edx") edx,
                    );
                }
                (edx & (1 << 11)) != 0
            };

            // SMEP support: CPUID leaf 7 (sub-leaf 0), EBX bit 7
            // EBX must be manually preserved since LLVM reserves RBX.
            let has_smep = {
                let leaf: u32 = 7;
                let mut eax: u32 = 0;
                let mut ebx: u32 = 0;
                let mut ecx: u32 = 0;
                unsafe {
                    core::arch::asm!(
                        "push rbx",
                        "cpuid",
                        "mov {0:e}, ebx",
                        "pop rbx",
                        out(reg) ebx,
                        inout("eax") leaf => eax,
                        lateout("ecx") ecx,
                    );
                }
                (ebx & (1 << 7)) != 0
            };

            // SMAP support: CPUID leaf 7 (sub-leaf 0), EBX bit 20
            // SMAP prevents supervisor-mode data access to user pages.
            // Requires SMEP to be enabled.
            let has_smap = {
                let leaf: u32 = 7;
                let mut eax: u32 = 0;
                let mut ebx: u32 = 0;
                let mut ecx: u32 = 0;
                unsafe {
                    core::arch::asm!(
                        "push rbx",
                        "cpuid",
                        "mov {0:e}, ebx",
                        "pop rbx",
                        out(reg) ebx,
                        inout("eax") leaf => eax,
                        lateout("ecx") ecx,
                    );
                }
                (ebx & (1 << 20)) != 0
            };

            return CpuFeatures {
                has_tsc,
                has_apic,
                has_sse,
                has_avx,
                has_nx,
                has_smep,
                has_smap,
            };
        }

        CpuFeatures {
            has_tsc: false,
            has_apic: false,
            has_sse: false,
            has_avx: false,
            has_nx: false,
            has_smep: false,
            has_smap: false,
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

/// Enable FPU and SSE in control registers.
/// Must be called before any floating-point operations.
pub unsafe fn enable_fpu_sse() {
    // CR0: clear EM (bit 2) and TS (bit 3), set NE (bit 1)
    let c0: u64;
    core::arch::asm!("mov rax, cr0", out("rax") c0);
    let c0 = c0 & !(1 << 2) & !(1 << 3) | (1 << 1);
    core::arch::asm!("mov cr0, rax", in("rax") c0);

    // CR4: set OSFXSR (bit 9), OSXMMEXCPT (bit 10)
    // Also enable SMEP (bit 20) if supported — prevents kernel from
    // executing user-mode code (critical CFI primitive).
    let c4: u64;
    core::arch::asm!("mov rax, cr4", out("rax") c4);
    let mut c4 = c4 | (1 << 9) | (1 << 10);
    let features = CpuFeatures::detect();
    if features.has_smep {
        c4 |= 1 << 20; // SMEP: Supervisor Mode Execution Prevention
        crate::kernel::io::early_print("[OK] SMEP enabled\n");
    }
    if features.has_smep && features.has_smap {
        c4 |= 1 << 21; // SMAP: Supervisor Mode Access Prevention
        crate::kernel::io::early_print("[OK] SMAP enabled\n");
    }
    core::arch::asm!("mov cr4, rax", in("rax") c4);

    // Init FPU/SSE state
    core::arch::asm!("fninit");

    crate::kernel::io::early_print("[OK] FPU/SSE enabled\n");
}
