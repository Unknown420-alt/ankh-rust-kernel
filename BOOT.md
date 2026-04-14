# ANKH Kernel - Build and Boot Guide

## Current Status

The ANKH Kernel builds successfully (~733KB) but requires a 64-bit cross-compiler to complete the boot process.

## What's Done

✅ Kernel compiles with Rust (`cargo build --release`)
✅ Full kernel source code (42 Rust files)
✅ Assembly entry point (`src/arch/boot/entry.S`) with PVH note + Multiboot2
✅ Boot stub in Rust (`src/boot_stub.rs`)
✅ Linker script (`linker.ld`)
✅ QEMU v10.2.0 installed

## The Blocker

The kernel won't boot in QEMU because:
```
Error loading uncompressed kernel without PVH ELF Note
```

**Root Cause**: The assembly entry point (`entry.S`) can't be compiled without a 64-bit cross-compiler (x86_64-elf-gcc or clang). This assembly contains the PVH ELF note that QEMU requires for direct kernel boot.

## Solution - Install Cross-Compiler

### Option 1: Install LLVM/Clang (Recommended)

```powershell
# Download and install LLVM
# https://llvm.org/download/

# Or use winget
winget install LLVM.LLVM

# After install, add to PATH:
$env:PATH += ";C:\Program Files\LLVM\bin"

# Verify
clang --version
```

### Option 2: Install x86_64-w64-mingw32

```powershell
# Try chocolatey (may need admin)
choco install mingw-w64

# Or download from:
# https://www.msys2.org/
```

## After Installing Cross-Compiler

1. **Rebuild with assembly:**
   ```bash
   cargo build --target x86_64-unknown-none --release
   ```

2. **Boot in QEMU:**
   ```bash
   qemu-system-x86_64 -kernel target/x86_64-unknown-none/release/ankh -m 256
   ```

3. **Expected output:**
   ```
   ╔═══════════════════════════════════════════╗
   ║         ANKH Kernel v0.1.0               ║
   ╚═══════════════════════════════════════════╝
   
   [BOOT] Starting...
   [TIME] Init...
   [KERNEL] Initializing...
   ...
   ```

## Alternative: Use Pre-built Bootloader

If you can't install a cross-compiler, you can use Limine bootloader:

1. Download Limine from: https://github.com/limine-bootloader/limine/releases
2. Create bootable ISO with kernel
3. Boot with: `qemu-system-x86_64 -cdrom your_iso.iso`

## Files

- **Kernel Binary**: `target/x86_64-unknown-none/release/ankh` (~733KB)
- **Entry Point**: `src/arch/boot/entry.S` (has PVH note at offset 0)
- **Main**: `src/main.rs`

## Kernel Features (Implemented)

- x86_64 no_std kernel
- Multiboot2 support
- PVH ELF boot support
- GDT/IDT/PIC initialization
- PIT timer
- Keyboard support
- VGA text mode
- Memory management
- Page tables (4-level)
- VFS with RAMFS
- User mode support
- Shell application
- Capability-based security primitives
- System calls
- Process management
- ELF loader
