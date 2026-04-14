# ANKH KERNEL - PROJECT KNOWLEDGE BASE

**Generated:** 2026-03-02
**Type:** Bare-metal OS kernel (Rust, no_std)

## OVERVIEW

ANKH is a capability-based x86_64 operating system kernel written in Rust. Targets bare-metal hardware with no stdlib - all OS primitives implemented from scratch.

## STRUCTURE

```
src/
├── main.rs              # Entry: kernel_main()
├── lib.rs               # no_std library
├── arch/                # x86_64 architecture
│   ├── boot/entry.S    # Assembly entry (_start)
│   ├── gdt.rs          # Global Descriptor Table
│   ├── idt.rs          # Interrupt Descriptor Table
│   ├── isr.rs          # Interrupt handlers
│   ├── tss.rs          # Task State Segment
│   └── paging.rs       # Page tables
├── kernel/              # Core OS subsystems
├── userspace/          # Shell
└── lib_no_std/         # Utility library
```

## KEY ENTRY POINTS

| Component | Location | Notes |
|-----------|----------|-------|
| Boot | `src/arch/boot/entry.S:_start` | Assembly, sets up GDT/paging |
| Rust Entry | `src/main.rs:kernel_main()` | Initializes all subsystems |
| Shell | `src/userspace/shell.rs` | Interactive CLI |

## CODE MAP

| Symbol | Type | Location |
|--------|------|----------|
| kernel_main | fn | src/main.rs:25 |
| enter_user_mode | fn | src/arch/context.rs:231 |
| do_execve | fn | src/kernel/syscall.rs:588 |
| spawn_user | fn | src/kernel/scheduler.rs |

## CONVENTIONS (THIS PROJECT)

- **Entry point**: `kernel_main()` not `main()`
- **No_std**: Entire codebase uses `#![no_std]`
- **Panic**: Halts CPU, no unwinding
- **Target**: `x86_64-unknown-none` (bare-metal)
- **Linker**: rust-lld with custom `linker.ld`
- **Build**: Uses `build.rs` to patch ELF for PVH boot

## ANTI-PATTERNS (THIS PROJECT)

- NO std:: imports allowed
- NO dynamic memory (except custom heap in kernel)
- NO thread-local storage (bare-metal limitation)
- DO NOT change kernel load address (0x100000)

## COMMANDS

```bash
# Build kernel
cargo build --release

# Create bootable ISO
./build_ankh.sh

# Test in QEMU (requires QEMU)
qemu-system-x86_64 -cdrom ankh.iso -m 128
```

## GOTCHAS

- PVH boot requires ELF notes at specific offset (0x80)
- User mode segments: CS=0x1B, SS=0x23
- Serial I/O: COM1 at 0x3F8
- Floppy boot via int 0x13, not EFI
