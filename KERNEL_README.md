# ANKH Kernel Build

## Building

```bash
# Build debug kernel
cargo build --target x86_64-unknown-none

# Build release kernel (smaller)
cargo build --target x86_64-unknown-none --release

# Copy binary
cp target/x86_64-unknown-none/release/ankh kernel.bin
```

## Running in QEMU

```bash
# With QEMU using -kernel option
qemu-system-x86_64 -kernel kernel.bin -m 256M -display vnc=:0

# Or with GRUB (requires creating ISO)
# Or with direct boot
```

## Kernel Features

- x86_64 bare-metal kernel
- no_std Rust implementation
- RAM filesystem
- ELF loader
- Network stack (loopback)
- IPC (pipes, signals)
- Process management
- User mode context switching support

## Binary

- Release: ~600KB
- Debug: ~2MB
