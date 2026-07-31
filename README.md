# ⚱️ ANKH — A Capability-Based x86_64 Kernel in Rust

> *"Bare-metal. From scratch. No stdlib. No mercy."*

**ANKH** is a capability-based operating system kernel for x86_64 written entirely in Rust (`#![no_std]`). It boots on bare metal and under QEMU, runs a fully interactive kernel shell, enters ring-3 user mode, and ships with a graphical desktop UI — all built from scratch: interrupts, paging, scheduling, syscalls, filesystems, networking, and graphics. No Linux underneath. No existing kernel code. Just silicon and willpower.

![Rust](https://img.shields.io/badge/language-Rust-orange.svg) ![no_std](https://img.shields.io/badge/no__std-✔-brightgreen.svg) ![x86_64](https://img.shields.io/badge/arch-x86__64-blue.svg) ![Boot](https://img.shields.io/badge/boot-PVH%2FGRUB%2FLimine-success.svg) ![v1.0](https://img.shields.io/badge/release-v1.0.0-brightgreen.svg)

---

## ✨ What is ANKH?

ANKH is a from-scratch operating system kernel targeting the x86_64 architecture. Everything you see — from the very first boot message to the desktop UI and interactive shell — is running on code this project wrote itself:

| Layer | Implemented From Scratch |
|-------|--------------------------|
| **Boot** | PVH (Xen) boot protocol, GRUB multiboot, Limine, two-stage 32→64-bit transition |
| **CPU** | GDT, IDT, TSS, APIC, syscall/sysret MSRs, SMAP (STAC/CLAC), NX |
| **Memory** | Physical frame allocator, recursive paging, user/kernel page tables, heap |
| **Scheduler** | Cooperative multitasking, context switching with `fxsave/fxrstor`, kernel stacks per task |
| **Syscalls** | 90+ syscalls — process, file, IPC, network, time, capability enforcement |
| **Process** | `fork`, `exec`, `exit`, `wait`, ELF loader, ring-3 user mode |
| **VFS** | Virtual filesystem, RAMFS, ext2 read support, pipes, PTY |
| **Network** | Loopback, Ethernet/driver scaffolding, TCP/UDP checksums, ARP/ICMP primitives |
| **Graphics** | VGA text mode, VESA linear framebuffer, GPU abstraction, desktop UI |
| **Input** | PS/2 keyboard driver, PS/2 mouse driver (PS/2 set 1 scancodes) |

---

## 🚀 Quick Start

### Requirements

- **Rust** toolchain with `x86_64-unknown-none` target and `rust-src` component
- **rust-lld** linker (ships with the Rust toolchain)
- **QEMU** (`qemu-system-x86_64`) for testing
- `nasm`/`gcc` for the 32-bit boot stub (or use the pre-built ISO path)

### Build

```bash
# Release kernel (ELF64, PVH boot notes)
cargo build --release

# Create a bootable ISO
./build_ankh.sh          # Linux / WSL
.\build.bat              # Windows

# Or via the Makefile (two-stage: 32-bit stub + 64-bit kernel)
make
```

### Run in QEMU

```bash
# From ISO (recommended)
qemu-system-x86_64 -cdrom ankh.iso -m 128

# With VGA graphics + keyboard
.\run_ankh.bat           # Windows helper

# Headless with serial console
qemu-system-x86_64 -cdrom ankh.iso -m 128 -nographic -serial stdio
```

> 💡 ANKH boots via the **PVH boot protocol** — ELF notes must be at a specific offset (`0x80`). The `build.rs` patches the ELF automatically. **Do not change the kernel load address (`0x100000`).**

---

## 🖥️ What You'll See

1. **Boot sequence** — capability gates, memory init, scheduler bring-up, all logged over serial + VGA
2. **Kernel Debug Shell** — a full interactive shell running in ring 0 (it's a *kernel* shell, after all)
3. **Desktop UI** — dark-glass themed desktop with a taskbar, windows, and a terminal
4. **Ring-3 user mode** — `forktest` / `ring3` commands drop into protected user space

### Shell Commands (30+)

```
help      cat       ls        cd        echo      touch     mkdir
rm        ps        mem       cpu       date      version   uname
hostname  whoami    uptime    df        clear     halt      exit
ifconfig  ifdown    kbtest    forktest  ring3     debug     help
...and more
```

---

## 🏗️ Project Layout

```
src/
├── main.rs              # kernel_main() — subsystem bring-up
├── lib.rs               # #![no_std] library root
├── arch/                # x86_64 architecture layer
│   ├── boot/           # entry.S, boot32.S, boot64.S, user_shell.S
│   ├── gdt.rs         # Global Descriptor Table
│   ├── idt.rs         # Interrupt Descriptor Table
│   ├── tss.rs         # Task State Segment
│   ├── paging.rs      # Page tables
│   ├── context.rs     # Context switching, enter_user_mode
│   ├── apic.rs        # Advanced Programmable Interrupt Controller
│   ├── keyboard.rs    # PS/2 keyboard + mouse drivers
│   └── ...
├── kernel/              # Core subsystems
│   ├── scheduler.rs   # Cooperative multitasking
│   ├── syscall.rs     # 90+ syscall dispatch
│   ├── vfs/           # Virtual filesystem, RAMFS, ext2
│   ├── pty.rs         # Pseudo-terminals
│   ├── net/           # Network stack
│   └── gpu/           # VGA/VESA graphics, shell_app UI
├── userspace/           # Shell and user programs
└── lib_no_std/          # Utility library
```

```
tests/          # QEMU-backed automated test harness (Python)
scripts/        # ISO/FAT32/patch helper scripts
docs/           # Architecture & design documents
.github/        # CI: build + QEMU boot test + security audit
```

---

## 🔐 Security Model

ANKH is built around **capabilities**, not raw privileges:

- **NX enforcement** — non-executable pages (EFER.NXE) enabled at boot
- **SMAP** — supervisor access prevention (STAC/CLAC around user memory access)
- **`validate_user_ptr`** — every user pointer is range-checked before kernel dereference (51 call sites)
- **Kernel/user separation** — distinct page tables, ring 0 vs ring 3
- **Per-task kernel stacks** with sentinel guard against stack underflow
- **Capability checks** on process operations (fork/exec/kill)

> ⚠️ The kernel debug shell intentionally runs in **ring 0**. It is a debugging interface with full system access — **not a security boundary**. A ring-3 production shell is on the roadmap.

---

## 🧪 Testing & CI

```bash
# Run the QEMU-backed test suite
python tests/run_test.py          # or .\tests\run_tests.ps1
```

The GitHub Actions workflow (`.github/workflows/build.yml`) runs on every push:

| Job | What it does |
|-----|--------------|
| **build** | `cargo build --release` + `test_mode` feature + clippy |
| **qemu-test** | Builds `ankh.iso`, boots it in QEMU, greps the serial log for `ANKH` |
| **security-audit** | `cargo audit` for dependency CVEs + SBOM verification |

---

## 📜 Roadmap

- [x] **v1.0** — boot, shell, user mode, VFS, syscalls, security hardening (68 audit findings resolved)
- [ ] AI subsystem audit & integration
- [ ] Ring-3 user-space shell (real security boundary)
- [ ] Working ext2 write support
- [ ] Full TCP/IP networking
- [ ] ATA/disk driver integration

---

## 🤝 Contributing

ANKH is a learning-oriented kernel. PRs welcome for drivers, subsystems, docs, and tests.

**Golden rules:**
- `#![no_std]` — **no `std` imports, ever**
- No dynamic memory outside the custom kernel heap
- No thread-local storage (bare-metal limitation)
- Keep the kernel load address at `0x100000`

---

## 📄 License

See `LICENSE` for details. (Dual-licensed MIT / Apache-2.0 by default for Rust projects — add the file you prefer.)

---

*Built from nothing, byte by byte — the ANKH kernel team.*
