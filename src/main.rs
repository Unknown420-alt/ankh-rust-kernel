//! ANKH Kernel - Main entry point

#![no_std]
#![no_main]

pub mod arch;
pub mod kernel;
pub mod multiboot;
pub mod userspace;

// PVH ELF Note for QEMU boot (must survive LTO — #[used] forces inclusion)
#[used]
#[no_mangle]
#[link_section = ".pvh_note"]
pub static PVH_NOTE: [u8; 36] = [
    // namesz(4) + descsz(4) + type(4) = 12 bytes header
    5, 0, 0, 0,                 // namesz = 5 ("Linux")
    16, 0, 0, 0,                // descsz = 16 (8 entry + 8 flags)
    0x00, 0x02, 0, 0,          // type = 0x200 (XEN_ELFNOTE_PHYS32_ENTRY)
    // name = "Linux\0\0\0" (padded to 8 bytes)
    b'L', b'i', b'n', b'u', b'x', 0, 0, 0,
    // descriptor: entry (8 bytes, patched post-link) + flags (8 bytes)
    0x00, 0x00, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, // entry placeholder
    0, 0, 0, 0, 0, 0, 0, 0, // flags = 0
];

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    use kernel::io::early_print;
    early_print("\n=== PANIC ===\n");
    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}

#[no_mangle]
pub extern "C" fn kernel_main() -> ! {
    kernel::io::early_print("\nANKH Kernel v0.1.0\n");
    kernel::io::early_print("[BOOT] Starting...\n");
    arch::boot::init(core::ptr::null());

    kernel::io::early_print("[TIME] Init...\n");
    kernel::time::init();

    kernel::io::early_print("[KERNEL] Init...\n");
    kernel::init();

    kernel::io::early_print("[HEAP] Init...\n");
    kernel::heap::init(0x400000, 0x400000); // heap at 4MB, safely past kernel binary at 1MB

    kernel::io::early_print("[CAP] Init...\n");
    unsafe {
        kernel::capability::init_cap_table();
    }

    kernel::io::early_print("[VFS] Init...\n");
    kernel::vfs::init();

    kernel::io::early_print("[RAMFS] Init...\n");
    kernel::ramfs::init();

    kernel::io::early_print("[ELF] Init...\n");
    kernel::elf::init();

    kernel::io::early_print("[NET] Init...\n");
    kernel::net::init();

    kernel::io::early_print("[IPC] Init...\n");
    kernel::ipc::init();

    kernel::io::early_print("[PROC] Init...\n");
    kernel::process::init();

    kernel::io::early_print("[TSS] Init...\n");
    arch::tss::init();

    kernel::io::early_print("[SYSCALL] Init...\n");
    arch::context::init_syscall();

    let f = arch::cpu::CpuFeatures::detect();
    kernel::io::early_print("[CPU]");
    if f.has_tsc {
        kernel::io::early_print(" TSC");
    }
    if f.has_apic {
        kernel::io::early_print(" APIC");
    }
    if f.has_sse {
        kernel::io::early_print(" SSE");
    }
    if f.has_avx {
        kernel::io::early_print(" AVX");
    }
    kernel::io::early_print("\n");

    kernel::io::early_print("[APIC] Init...\n");
    arch::apic::init();

    kernel::io::early_print("[SCHED] Init...\n");
    kernel::sched::scheduler_init();

    kernel::io::early_print("[GPU] Init...\n");
    kernel::gpu_cmd::gpu_init();

    // GPU stub self-test (runs during boot, non-fatal)
    if kernel::gpu_cmd::test_gpu_stub() {
        kernel::io::early_print("[GPU] Self-test OK\n");
    } else {
        kernel::io::early_print("[GPU] Self-test FAILED\n");
    }

    kernel::io::early_print("[PAGING] Setup...\n");
    let _vmm = kernel::paging::VirtualMemoryManager::new(0x100000);

    kernel::io::early_print("[VGA] Init...\n");
    arch::vga::init();

    kernel::io::early_print("[KBD] Init...\n");
    arch::keyboard::keyboard::init();

    kernel::io::early_print("[DISK] Init...\n");
    kernel::disk::init();

    arch::vga::print("\nANKH OS v0.1.0 Ready!\n");
    arch::vga::print("Type 'help' for commands\n\n");

    kernel::io::early_print("\n[OK] Running!\n");

    let mut shell = userspace::shell::shell::Shell::new();
    shell.run();

    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}
