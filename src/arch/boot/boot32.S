# 32-bit boot trampoline for ANKH kernel
# Sets up PAE page tables, enables long mode, jumps to 64-bit code
# Assembled as 32-bit code by GNU assembler (via WSL)

.code32

.section .boot32, "ax"
.globl _boot32
.type _boot32, @function
_boot32:
    # Debug: write "AK" to serial port 0x3F8
    movw $0x3F8, %dx
    movb $0x41, %al    # 'A'
    outb %al, %dx
    movb $0x4B, %al    # 'K'
    outb %al, %dx

    # === EXIT VM86 MODE via IRET ===
    movl $0x90000, %eax
    movl %eax, %esp
    pushl $0x00000010         # SS (data segment selector)
    pushl %eax                # ESP
    pushfl                    # EFLAGS (captures VM86 EFLAGS, VM=1)
    popl %eax                 # Get EFLAGS into EAX
    andl $0xFFFCFFFF, %eax   # Clear VM (bit 17) and RF (bit 16)
    pushl %eax                # Push modified EFLAGS (VM=0)
    pushl $0x00000010         # CS (GRUB's code segment is at 0x10, not 0x08)
    pushl $1f                 # EIP (return address after iretl)
    # Debug: write 'I' before iretl
    movw $0x3F8, %dx
    movb $0x49, %al
    outb %al, %dx
    .byte 0xCF               # IRET (force exact encoding)

1:
    # Debug: write 'O' to confirm IRET succeeded
    movw $0x3F8, %dx
    movb $0x4F, %al
    outb %al, %dx

    # Save multiboot info pointer (EBX) — 32-bit value in 64-bit variable
    movl %ebx, multiboot_info_ptr
    movl $0, multiboot_info_ptr + 4   # zero upper 32 bits
    movb $0x53, %al    # 'S' = saved
    outb %al, %dx

    # Zero page table area (16KB = 4096 dwords starting at pml4_table)
    xorl %eax, %eax
    movl $pml4_table, %edi
    movl $4096, %ecx
    rep stosl

    # PML4[0] = pdpt_table | 0x03 (present + writable)
    movl $pdpt_table, %eax
    orl $3, %eax
    movl %eax, pml4_table

    # PDPT[0] = pd_table | 0x03
    movl $pd_table, %eax
    orl $3, %eax
    movl %eax, pdpt_table

    # PD[0] = 0x83 (2MB page at physical 0)
    movl $0x83, %eax
    movl %eax, pd_table

    # PD[1] = 0x200083 (2MB page at physical 2MB)
    movl $0x200083, %eax
    movl %eax, pd_table + 4

    # === Map APIC MMIO page at 0xFEE00000 (2MB huge page) ===
    # 0xFEE00000 requires: PML4[0x7F] -> PDPT -> PD[0x1F7] -> 2MB page
    # Zero the new PDPT for APIC
    xorl %eax, %eax
    movl $apic_pdpt, %edi
    movl $1024, %ecx       # 4096 bytes = 1024 dwords
    rep stosl

    # Zero the new PD for APIC
    movl $apic_pd, %edi
    movl $1024, %ecx
    rep stosl

    # PML4[0x7F] = apic_pdpt | 0x03
    # PML4 index 0x7F = offset 0x7F * 8 = 0x3F8
    movl $apic_pdpt, %eax
    orl $3, %eax
    movl %eax, pml4_table + 0x3F8

    # PDPT[0x3F] = apic_pd | 0x03
    # PDPT index 0x3F = offset 0x3F * 8 = 0x1F8
    movl $apic_pd, %eax
    orl $3, %eax
    movl $apic_pdpt, %edi
    movl %eax, (%edi, 0x1F8)

    # PD[0x1F7] = 0xFEE00000 | 0x83 (2MB huge page, present+writable)
    # PD index 0x1F7 = offset 0x1F7 * 8 = 0xFB8
    movl $0xFEE00083, %eax
    movl $apic_pd, %edi
    movl %eax, (%edi, 0xFB8)

    # PD[0x1F6] = 0xFEC00000 | 0x83 (2MB huge page, present+writable)
    # IOAPIC at physical address 0xFEC00000
    # PD index 0x1F6 = offset 0x1F6 * 8 = 0xFB0
    movl $0xFEC00083, %eax
    movl $apic_pd, %edi
    movl %eax, (%edi, 0xFB0)

    # Load PML4 into CR3
    movl $pml4_table, %eax
    movl %eax, %cr3

    # Enable PAE (CR4 bit 5)
    movl %cr4, %eax
    orl $0x20, %eax
    movl %eax, %cr4

    # Enable long mode (IA32_EFER.LME, MSR 0xC0000080 bit 8)
    movl $0xC0000080, %ecx
    rdmsr
    orl $0x100, %eax    # Set LME (bit 8), NOT SCE (bit 0)
    wrmsr
    movw $0x3F8, %dx
    movb $0x4D, %al    # 'M' = MSR done
    outb %al, %dx

    # Enable paging (CR0.PG bit 31) - activates long mode
    movl %cr0, %eax
    orl $0x80000000, %eax
    movl %eax, %cr0

    # Load 64-bit GDT
    lgdt my_gdt_desc

    # Reload data segment registers with 64-bit data segment (0x10)
    movl $0x10, %eax
    movl %eax, %ds
    movl %eax, %es
    movl %eax, %fs
    movl %eax, %gs
    movl %eax, %ss

    # Far jump to 64-bit code segment (selector 0x08) -> enters 64-bit long mode
    ljmp $0x08, $_start64
    movb $0x4B, %al    # 'K' 
    outb %al, %dx

    # Save multiboot info pointer (EBX)
    movl %ebx, multiboot_info_ptr

    # Zero page table area (16KB = 4096 dwords starting at pml4_table)
    xorl %eax, %eax
    movl $pml4_table, %edi
    movl $4096, %ecx
    rep stosl
    movb $0x5A, %al    # 'Z' = zeroed
    outb %al, %dx

    # PML4[0] = pdpt_table | 0x03 (present + writable)
    movl $pdpt_table, %eax
    orl $3, %eax
    movl %eax, pml4_table

    # PDPT[0] = pd_table | 0x03
    movl $pd_table, %eax
    orl $3, %eax
    movl %eax, pdpt_table

    # PD[0] = 0x83 (2MB page at physical 0)
    movl $0x83, %eax
    movl %eax, pd_table

    # PD[1] = 0x200083 (2MB page at physical 2MB)
    movl $0x200083, %eax
    movl %eax, pd_table + 4
    movb $0x50, %al    # 'P' = page tables done
    outb %al, %dx

    # Load PML4 into CR3
    movl $pml4_table, %eax
    movl %eax, %cr3
    movb $0x43, %al    # 'C' = CR3 loaded
    outb %al, %dx

    # Enable PAE (CR4 bit 5)
    movl %cr4, %eax
    orl $0x20, %eax
    movl %eax, %cr4
    movb $0x41, %al    # 'A' = PAE enabled
    outb %al, %dx

    # Enable long mode (IA32_EFER.LME, MSR 0xC0000080 bit 8)
    movl $0xC0000080, %ecx
    movb $0x52, %al    # 'R' = about to rdmsr
    outb %al, %dx
    movb $0x31, %al    # '1' = calling rdmsr
    outb %al, %dx
    rdmsr
    movb $0x32, %al    # '2' = rdmsr returned
    outb %al, %dx
    orl $1, %eax
    movb $0x57, %al    # 'W' = about to wrmsr
    outb %al, %dx
    movb $0x33, %al    # '3' = calling wrmsr
    outb %al, %dx
    wrmsr
    movb $0x34, %al    # '4' = wrmsr returned
    outb %al, %dx
    movb $0x57, %al    # 'W' = wrmsr done
    outb %al, %dx
    movb $0x4C, %al    # 'L' = long mode
    outb %al, %dx

    # Enable paging (CR0.PG bit 31) - activates long mode
    movl %cr0, %eax
    orl $0x80000000, %eax
    movl %eax, %cr0
    movb $0x47, %al    # 'G' = paging on
    outb %al, %dx

    # Load 64-bit GDT
    lgdt my_gdt_desc
    movb $0x44, %al    # 'D' = GDT loaded
    outb %al, %dx

    # Reload data segment registers with 64-bit data segment (0x10)
    movl $0x10, %eax
    movl %eax, %ds
    movl %eax, %es
    movl %eax, %fs
    movl %eax, %gs
    movl %eax, %ss

    # Far jump to 64-bit code segment (selector 0x08) -> enters 64-bit long mode
    ljmp $0x08, $_start64

# GDT for long mode
.section .boot32_data, "aw"
.align 4
my_gdt:
    .quad 0                    # null descriptor
    .quad 0x00AF9A000000FFFF   # 64-bit code (selector 0x08)
    .quad 0x00CF92000000FFFF   # data (selector 0x10)
my_gdt_end:
.globl my_gdt_desc
my_gdt_desc:
    .word my_gdt_end - my_gdt - 1
    .long my_gdt

# BSS: page tables for APIC MMIO mapping
.section .bss, "aw", @nobits
.align 4096
apic_pdpt:
    .space 4096
.align 4096
apic_pd:
    .space 4096
