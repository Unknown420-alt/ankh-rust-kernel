/* Minimal 32-bit trampoline for ANKH kernel
 * Compiled separately by build.rs and linked into the kernel.
 * GRUB enters in 32-bit protected mode; this trampoline:
 *   1. Saves multiboot info pointer
 *   2. Sets up PAE + initial page tables
 *   3. Enables long mode
 *   4. Far-jumps to the 64-bit _start entry
 */

__attribute__((naked))
__attribute__((section(".text.boot32")))
void _start32(void) {
    __asm__ volatile(
        /* Save multiboot info pointer */
        "movl %%ebx, multiboot_info_ptr\n"
        "cli\n"

        /* Load a basic GDT (same as in entry.S) */
        "lgdt gdt_descriptor\n"
        "movw $0x10, %%ax\n"
        "movw %%ax, %%ds\n"
        "movw %%ax, %%es\n"
        "movw %%ax, %%fs\n"
        "movw %%ax, %%gs\n"
        "movw %%ax, %%ss\n"

        /* Set up stack */
        "movl $stack_top, %%esp\n"
        "movl %%esp, %%ebp\n"

        /* Enable PAE in CR4 */
        "movl %%cr4, %%eax\n"
        "orl $0x20, %%eax\n"
        "movl %%eax, %%cr4\n"

        /* Page tables: PML4[0]->PDPT[0]->PD[0..1] (2x 2MB huge pages) */
        "movl $pdpt_table, %%eax\n"
        "orl $0x03, %%eax\n"
        "movl %%eax, pml4_table\n"
        "movl $0x0, pml4_table+4\n"

        "movl $pd_table, %%eax\n"
        "orl $0x03, %%eax\n"
        "movl %%eax, pdpt_table\n"
        "movl $0x0, pdpt_table+4\n"

        "movl $0x00000083, pd_table\n"
        "movl $0x0, pd_table+4\n"
        "movl $0x00200083, pd_table+8\n"
        "movl $0x0, pd_table+12\n"

        /* Load PML4 into CR3 */
        "movl $pml4_table, %%eax\n"
        "movl %%eax, %%cr3\n"

        /* Enable long mode via EFER.LME */
        "movl $0xC0000080, %%ecx\n"
        "rdmsr\n"
        "orl $0x100, %%eax\n"
        "wrmsr\n"

        /* Enable paging (PG) — also activates long mode */
        "movl %%cr0, %%eax\n"
        "orl $0x80000000, %%eax\n"
        "movl %%eax, %%cr0\n"

        /* Load 64-bit GDT */
        "lgdt gdt64_descriptor\n"

        /* Far jump to 64-bit code */
        "pushl $0x08\n"
        "leal _start64, %%eax\n"
        "pushl %%eax\n"
        "lretl\n"

        ::: "memory"
    );
}
