// ANKH Kernel - Bootloader Stub
// This code runs first in 16-bit real mode, then switches to 32-bit protected mode

#[no_mangle]
#[link_section = ".boot"]
pub unsafe extern "C" fn boot_start() {
    #[cfg(target_arch = "x86")]
    {
        unsafe {
            core::arch::asm!(
                // Save boot drive
                "mov [boot_drive], dl",
                // Set up segments
                "xor ax, ax",
                "mov ds, ax",
                "mov es, ax",
                "mov ss, ax",
                "mov sp, 0x7C00",
                // Enable A20
                "in al, 0x92",
                "or al, 2",
                "out 0x92, al",
                // Disable interrupts
                "cli",
                // Load GDT
                "lgdt [gdt_ptr]",
                // Enable protected mode
                "mov eax, cr0",
                "or al, 1",
                "mov cr0, eax",
                // Far jump to 32-bit
                "jmp 0x08:boot_32",
                // Boot drive storage
                ".align 4",
                "boot_drive:",
                ".byte 0",
                // GDT
                "gdt_start:",
                ".quad 0",
                "gdt_code:",
                ".word 0xFFFF",
                ".word 0",
                ".byte 0",
                ".byte 0x9A",
                ".byte 0xCF",
                ".byte 0",
                "gdt_data:",
                ".word 0xFFFF",
                ".word 0",
                ".byte 0",
                ".byte 0x92",
                ".byte 0xCF",
                ".byte 0",
                "gdt_end:",
                "gdt_ptr:",
                ".word gdt_end - gdt_start - 1",
                ".long gdt_start",
                // 32-bit mode
                ".code32",
                "boot_32:",
                "mov ax, 0x10",
                "mov ds, ax",
                "mov es, ax",
                "mov fs, ax",
                "mov gs, ax",
                "mov ss, ax",
                "mov esp, 0x90000",
                // Jump to kernel main
                "mov eax, 0x100000",
                "jmp eax",
                options(nostack)
            );
        }
    }
}
