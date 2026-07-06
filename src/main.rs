//! ANKH Kernel - Main entry point

#![no_std]
#![no_main]
#![allow(static_mut_refs, unused_unsafe, unused_imports, unused_variables, dead_code, unused_mut, unused_assignments, non_camel_case_types, unused_doc_comments)]

// entry.S is compiled separately by build.rs and linked in.
// Do NOT use global_asm! here — it causes section placement issues with LLVM.

// Multiboot2 header — GRUB needs this to load the kernel
#[link_section = ".multiboot2"]
#[used]
pub static MULTIBOOT2_HEADER: [u32; 7] = [
    0xe85250d6,   // magic
    0x00000000,   // arch: i386 protected mode
    0x0000001c,   // header length (28 bytes)
    0x17ADAF0E,   // checksum: -(magic + arch + length)
    0x00000000,   // type: end tag
    0x00000000,   // flags: 0
    0x00000008,   // size: 8 bytes
];

// Multiboot1 header — the SINGLE source of truth is boot32.S.
// Do NOT add a #[link_section = ".multiboot"] Rust static here — it
// duplicates the assembly header and creates wrong address values.

// NOTE: switch.S is intentionally excluded — Rust implementations of
// context_switch (context.rs) and syscall_entry (context.rs) are used
// instead. switch_to_user (declared extern in scheduler.rs) is never called.

pub mod arch;
pub mod boot_stub;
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
pub extern "C" fn kernel_main(_magic: u64, _info: u64, _mode: u64) -> ! {
    kernel::io::early_print("\nANKH Kernel v0.1.0\n");
    kernel::io::early_print("[BOOT] Starting...\n");
    arch::boot::init(core::ptr::null());
    // Enable FPU/SSE early so any floating-point code works
    unsafe { arch::cpu::enable_fpu_sse(); }

    kernel::io::early_print("[TIME] Init...\n");
    kernel::time::init();

    kernel::io::early_print("[KERNEL] Init...\n");
    kernel::init();

    kernel::io::early_print("[HEAP] Init...\n");
    kernel::heap::init(0x400000, 0x400000); // heap at 4MB, 4MB size (identity-mapped region)

    kernel::io::early_print("[MEMTIERS] Init...\n");
    kernel::memory_tiers::tier_init(0x800000, 0x2000000); // 32MB for AI tier pools (weights, kvcache, activation)
    kernel::neural_mem::neural_sched_init();
    kernel::vec_search::vec_store_init();
    kernel::ai_security::ai_sec_init();
    kernel::intent::intent_init();
    kernel::self_heal::self_heal_init();
    kernel::semantic_fs::semantic_fs_init();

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

    // Enable UART RX interrupt now that TSS and IDT are ready
    kernel::io::init();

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

    kernel::io::early_print("[PAGING] Setup...\n");
    let _vmm = kernel::paging::VirtualMemoryManager::new(0x100000);

    // Now that VMM maps the APIC page at 0xFEE00000, disable it before enabling interrupts.
    // The BIOS may leave the APIC enabled with pending vectors that cause a double fault.
    kernel::io::early_print("[APIC] Disable BIOS APIC...\n");
    unsafe {
        let svr = 0xFEE000F0u64 as *mut u32;
        let val = core::ptr::read_volatile(svr);
        core::ptr::write_volatile(svr, val & !0x100); // Clear SVR bit 8
        kernel::io::early_print("[APIC] SVR cleared\n");
    }

    kernel::io::early_print("[APIC] Init...\n");
    arch::apic::init();

    kernel::io::early_print("[VGA] Init...\n");
    arch::vga::init();

    kernel::io::early_print("[DISPLAY] Init...\n");
    kernel::gpu::display::init();
    kernel::gpu::display::draw_test_pattern();

    kernel::io::early_print("[KBD] Init...\n");
    arch::keyboard::keyboard::init();

    // Probe for VirtIO NIC (QEMU virtio-net-pci)
    kernel::io::early_print("[VIRTIO] Scanning PCI bus...\n");
    kernel::pci::pci_scan_all();

    // VGA graphics mode init — attempts VBE via PCI VGA device
    // Falls back to VGA text mode if no display or VBE fails
    kernel::gpu::vesa::try_init_graphics();
    kernel::io::early_print("[VIRTIO] Probe NIC...\n");
    if kernel::virtio_net::init() {
        kernel::io::early_print("[OK] VirtIO NIC ready\n");
    } else {
        kernel::io::early_print("[VIRTIO] No NIC found, using loopback\n");
    }

    kernel::io::early_print("[DISK] Init...\n");
    // ATA probe hangs without -drive flag
    // kernel::disk::init();

    // Now safe to enable interrupts: APIC is disabled, PIC IRQs unmasked selectively
    kernel::io::early_print("[IRQ] Mask PIC, sti, unmask timer+keyboard+serial...\n");
    unsafe {
        // Mask everything first
        core::ptr::write_volatile(0x21u16 as *mut u8, 0xFF);
        core::ptr::write_volatile(0xA1u16 as *mut u8, 0xFF);
    }
    // Enable interrupts
    unsafe { core::arch::asm!("sti"); }
    // Unmask IRQ0 (timer), IRQ1 (keyboard), IRQ4 (COM1), IRQ11 (VirtIO NIC)
    unsafe {
        arch::boot::pic::enable_irq(0);
        arch::boot::pic::enable_irq(1);
        arch::boot::pic::enable_irq(4);
        arch::boot::pic::enable_irq(11); // VirtIO NIC PCI IRQ
    }
    kernel::io::early_print("[OK] Interrupts enabled!\n");

    arch::vga::print("\nANKH OS v0.1.0 Ready!\n");
    arch::vga::print("Type 'help' for commands\n\n");

    kernel::io::early_print("\n[OK] Running!\n");

    // Register shell as task 0 so yield_now() can save/restore its context
    // Use a static stack to avoid heap dependency
    static SHELL_KSTACK: [u8; 0x4000] = [0u8; 0x4000];
    unsafe {
        let kstack_top = SHELL_KSTACK.as_ptr() as usize + 0x4000;
        let ctx = kernel::scheduler::TaskContext::new(0, kstack_top);
        let shell_task = kernel::scheduler::Task {
            id: 0,
            state: kernel::scheduler::TaskState::Running,
            context: ctx,
            kernel_stack: kstack_top,
            user_stack: 0,
            priority: 1,
            is_kernel: true,
            pid: 0,
            cr3: 0,
        };
        kernel::scheduler::SCHEDULER.spawn_with_id(0, shell_task);
        kernel::scheduler::SCHEDULER.current_task = 0;

        // Spawn background network poller as task 1
        let net_entry = kernel::net::netpoll_background_task as *const () as usize;
        kernel::scheduler::SCHEDULER.spawn_kernel(net_entry);
    }

    let mut shell = kernel::gpu::shell_app::ShellApp::new();
    shell.run();

    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}
