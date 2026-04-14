# Architecture (x86_64)

**Location:** `src/arch/`

## OVERVIEW

x86_64 architecture-specific code - boot, GDT, IDT, interrupts, paging, TSS.

## MODULES

| Module | Purpose |
|--------|---------|
| boot/entry.S | Assembly entry point, GDT, paging setup |
| gdt.rs | Global Descriptor Table |
| idt.rs | Interrupt Descriptor Table |
| isr.rs | Interrupt Service Routines |
| apic.rs | Advanced PIC |
| tss.rs | Task State Segment (user mode stack) |
| paging.rs | Page table management |
| vga.rs | VGA text mode output |
| keyboard.rs | PS/2 keyboard input |
| context.rs | User mode transition (enter_user_mode) |

## GDT SEGMENTS

| Selector | Segment | Purpose |
|---------|---------|---------|
| 0x08 | Kernel Code | Kernel code segment |
| 0x10 | Kernel Data | Kernel data segment |
| 0x1B | User Code | User mode code (DPL=3) |
| 0x23 | User Data | User mode data (DPL=3) |

## BOOT

- entry.S:_start sets up GDT, enables paging, switches to long mode
- Calls kernel_main() in Rust
- Serial output at COM1 (0x3F8) for debug

## GOTCHAS

- Kernel load address: 0x100000 (1MB)
- PVH ELF notes must be at offset 0x80
- TSS used for user mode stack switch on interrupt
