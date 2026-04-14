/*
 * ANKH Kernel - Minimal 32-bit Multiboot2 Bootloader
 * Compiles with MinGW (32-bit) to produce a bootloader that:
 * 1. Provides Multiboot2 header
 * 2. Switches to 64-bit long mode
 * 3. Jumps to the 64-bit kernel
 */

#include <stdint.h>

// Multiboot2 magic
#define MB2_MAGIC 0xe85250d6
#define MB2_ARCH_X86 0

// Multiboot2 tag types
#define TAG_END 0
#define TAG_CMDLINE 2
#define TAG_LOADER 3
#define TAG_MODULE_ALIGN 6
#define TAG_MEMINFO 4
#define TAG_FRAMEBUFFER 5

// Multiboot2 header structure
struct mb2_header {
    uint32_t magic;
    uint32_t architecture;
    uint32_t header_length;
    uint32_t checksum;
} __attribute__((packed));

// Multiboot2 tag structure  
struct mb2_tag {
    uint16_t type;
    uint16_t flags;
    uint32_t size;
};

// Assembly functions
extern void setup_gdt(void);
extern void setup_paging(void);
extern void enable_long_mode(void);
extern void jump_to_kernel(void *kernel_entry);

// Kernel entry point - will be filled in
void *kernel_entry = (void *)0x100000;  // Default: where kernel loads

// Boot info passed to kernel
struct boot_info {
    uint32_t magic;
    uint32_t flags;
    uint32_t memory_lower;
    uint32_t memory_upper;
    uint32_t boot_device;
    uint32_t cmdline;
    uint32_t mods_count;
    uint32_t mods_addr;
} __attribute__((packed));

// Multiboot2 header - must be aligned at 8-byte boundary
__attribute__((section(".multiboot_header"), aligned(8)))
struct mb2_header mb2_header = {
    .magic = MB2_MAGIC,
    .architecture = MB2_ARCH_X86,
    .header_length = sizeof(struct mb2_header),
    .checksum = 0  // Will be calculated
};

// Calculate checksum: -(magic + architecture + header_length)
__attribute__((constructor))
void calc_checksum(void) {
    uint32_t sum = MB2_MAGIC + MB2_ARCH_X86 + sizeof(struct mb2_header);
    mb2_header.checksum = -sum;
}

// 32-bit entry point
__attribute__((section(".text.startup"), naked))
void _start(void) {
    // Save multiboot info pointer
    __asm__ __volatile__(
        "mov %%ebx, %%edi\n\t"
        "mov %%eax, %%esi\n\t"
        : 
        : "a"(0), "b"(0)
        : "edi", "esi"
    );
    
    // Get kernel entry from command line or use default
    // For now, use hardcoded entry at 0x100000 (same as kernel load address)
    
    // Set up environment
    __asm__ __volatile__("cli");  // Disable interrupts
    
    // Zero BSS (if needed)
    extern uint8_t _bss_start, _bss_end;
    uint8_t *bss = &_bss_start;
    while (bss < &_bss_end) *bss++ = 0;
    
    // Set up GDT for 32-bit mode
    setup_gdt();
    
    // Set up paging for long mode
    setup_paging();
    
    // Enable long mode
    enable_long_mode();
    
    // Enable paging
    uint32_t cr0;
    __asm__ __volatile__("mov %%cr0, %0" : "=r"(cr0));
    cr0 |= 0x80000000;  // Enable paging
    __asm__ __volatile__("mov %0, %%cr0" : : "r"(cr0));
    
    // Jump to 64-bit mode
    jump_to_kernel((void *)0x100000);
    
    // Should never reach here
    for(;;) __asm__ __volatile__("hlt");
}

// BSS section
extern uint8_t _bss_start, _bss_end;
