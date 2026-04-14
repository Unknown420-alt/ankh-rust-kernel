/*
 * ANKH Kernel - Minimal Multiboot2 Bootloader (C + Inline ASM)
 * Compiles with MinGW (32-bit) to produce a bootloader
 */

#include <stdint.h>

#define MB2_MAGIC 0xe85250d6
#define MB2_ARCH_X86 0

// Forward declarations
void setup_gdt(void);
void setup_paging(void);
void enable_long_mode(void);
void go64(void *kernel_entry);

// Multiboot2 header at fixed location
__attribute__((section(".mb2hdr"), aligned(8)))
struct __attribute__((packed)) {
    uint32_t magic;
    uint32_t arch;
    uint32_t len;
    uint32_t checksum;
} mb2hdr = {
    .magic = MB2_MAGIC,
    .arch = MB2_ARCH_X86,
    .len = 16,
    .checksum = 0
};

// Calculate checksum
__attribute__((constructor))
void init(void) {
    mb2hdr.checksum = -(mb2hdr.magic + mb2hdr.arch + mb2hdr.len);
}

// Entry point
__attribute__((naked))
void _start(void) {
    __asm__ __volatile__(
        // Disable interrupts
        "cli\n\t"
        
        // Load GDT
        "lgdt gdt_ptr\n\t"
        
        // Enable A20 line
        "in al, 0x92\n\t"
        "or al, 2\n\t"
        "out 0x92, al\n\t"
        
        // Enable PAE
        "mov eax, cr4\n\t"
        "or eax, 0x20\n\t"
        "mov cr4, eax\n\t"
        
        // Load page table
        "mov eax, 0x9000\n\t"
        "mov cr3, eax\n\t"
        
        // Enable long mode in EFER
        "mov ecx, 0xC0000080\n\t"
        "rdmsr\n\t"
        "or eax, 0x100\n\t"
        "wrmsr\n\t"
        
        // Enable paging (CR0.PG + CR0.WP)
        "mov eax, cr0\n\t"
        "or eax, 0x80010000\n\t"
        "mov cr0, eax\n\t"
        
        // Load 64-bit GDT
        "lgdt gdt64_ptr\n\t"
        
        // Jump to long mode
        "jmp 0x08, 1f\n\t"
        
        "1:\n\t"
        // Set up segments
        "mov ax, 0x10\n\t"
        "mov ds, ax\n\t"
        "mov es, ax\n\t"
        "mov fs, ax\n\t"
        "mov gs, ax\n\t"
        "mov ss, ax\n\t"
        
        // Set up stack
        "mov rsp, 0x20000\n\t"
        
        // Call kernel at 0x100000
        "call 0x100000\n\t"
        
        // Halt if kernel returns
        "halt_loop:\n\t"
        "hlt\n\t"
        "jmp halt_loop\n\t"
    );
}

// 32-bit GDT
__attribute__((section(".gdt"), aligned(8)))
uint8_t gdt[16] = {
    // Null descriptor
    0, 0, 0, 0, 0, 0, 0, 0,
    // Code segment (0x08)
    0xFF, 0xFF, 0, 0, 0, 0x9A, 0xCF, 0,
    // Data segment (0x10)
    0xFF, 0xFF, 0, 0, 0, 0x92, 0xCF, 0,
};

__attribute__((section(".gdt_ptr"), aligned(8)))
uint16_t gdt_ptr = 16 - 1;
uint32_t gdt_addr = (uint32_t)gdt;

// 64-bit GDT  
__attribute__((section(".gdt64"), aligned(8)))
uint8_t gdt64[32] = {
    // Null
    0, 0, 0, 0, 0, 0, 0, 0,
    // Code (0x08)
    0xFF, 0xFF, 0, 0, 0, 0x9A, 0xAF, 0,
    // Data (0x10)
    0xFF, 0xFF, 0, 0, 0, 0x92, 0xCF, 0,
};

__attribute__((section(".gdt64_ptr"), aligned(8)))
uint16_t gdt64_ptr = 32 - 1;
uint32_t gdt64_addr = (uint32_t)gdt64;

// Page tables for long mode (identity map first 2MB)
__attribute__((section(".pgtable"), aligned(4096)))
uint8_t pml4[4096] = {0};
__attribute__((section(".pgtable"), aligned(4096)))
uint8_t pdpt[4096] = {0};
__attribute__((section(".pgtable"), aligned(4096)))
uint8_t pdt[4096] = {0};

// Initialize page tables
__attribute__((constructor))
void init_paging(void) {
    // PML4[0] -> PDPT
    pml4[0] = 0x11;  // Present, RW
    *(uint32_t *)&pml4[8] = (uint32_t)pdpt;
    
    // PDPT[0] -> PDT
    pdpt[0] = 0x11;
    *(uint32_t *)&pdpt[8] = (uint32_t)pdt;
    
    // PDT[0] -> Identity map 2MB
    pdt[0] = 0x83;  // Present, RW, PS (1GB page or 2MB with PSE)
    *(uint32_t *)&pdt[8] = 0;  // Base 0
}
