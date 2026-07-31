<p align="center">
  <img src="https://raw.githubusercontent.com/Unknown420-alt/ankh-rust-kernel/main/assets/ankh-banner.png" alt="ANKH Kernel" width="720"/>
</p>

<p align="center">
  <b><a href="#-what-is-ankh">What is ANKH?</a></b> •
  <b><a href="#-architecture-overview">Architecture</a></b> •
  <b><a href="#-security-model">Security Model</a></b> •
  <b><a href="#-quick-start">Quick Start</a></b> •
  <b><a href="#-what-youll-see">What You'll See</a></b> •
  <b><a href="#-shell-commands">Shell</a></b> •
  <b><a href="#-project-layout">Layout</a></b> •
  <b><a href="#-testing--ci">Testing</a></b> •
  <b><a href="#-roadmap">Roadmap</a></b> •
  <b><a href="#-contributing">Contributing</a></b>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge&logo=rust" alt="Rust"/>
  <img src="https://img.shields.io/badge/no_std-✔-brightgreen?style=for-the-badge" alt="no_std"/>
  <img src="https://img.shields.io/badge/arch-x86__64-blue?style=for-the-badge" alt="x86_64"/>
  <img src="https://img.shields.io/badge/boot-PVH%2FGRUB%2FLimine-success?style=for-the-badge" alt="Boot"/>
  <img src="https://img.shields.io/badge/release-v1.0.0-brightgreen?style=for-the-badge" alt="v1.0"/>
  <img src="https://img.shields.io/badge/license-MIT%2FApache--2.0-blue?style=for-the-badge" alt="License"/>
</p>

<p align="center">
  <img src="https://img.shields.io/github/actions/workflow/status/Unknown420-alt/ankh-rust-kernel/build.yml?style=flat-square&logo=github" alt="CI"/>
  <img src="https://img.shields.io/github/v/release/Unknown420-alt/ankh-rust-kernel?style=flat-square&label=latest" alt="Release"/>
  <img src="https://img.shields.io/github/last-commit/Unknown420-alt/ankh-rust-kernel?style=flat-square" alt="Last Commit"/>
  <img src="https://img.shields.io/github/stars/Unknown420-alt/ankh-rust-kernel?style=flat-square" alt="Stars"/>
  <img src="https://img.shields.io/github/forks/Unknown420-alt/ankh-rust-kernel?style=flat-square" alt="Forks"/>
  <img src="https://img.shields.io/github/issues/Unknown420-alt/ankh-rust-kernel?style=flat-square" alt="Issues"/>
</p>

---

## ⚱️ What is ANKH?

> **"Bare-metal. From scratch. No stdlib. No mercy."**

**ANKH** is a capability-based operating system kernel for x86_64 written entirely in Rust (`#![no_std]`). It boots on bare metal, runs under QEMU, spawns a fully interactive kernel shell, drops into **ring-3 user mode**, and renders a **graphical desktop UI** — every single instruction crafted from nothing: interrupts, paging, scheduling, syscalls, filesystems, networking, and graphics. No Linux underneath. No existing kernel code. Just silicon, registers, and willpower.

This is not a toy. This is a **real kernel** that:
- Boots via **PVH (Xen)**, **GRUB multiboot2**, or **Limine**
- Transitions from **real mode → 32-bit protected → 64-bit long mode** in hand-written assembly
- Implements **93 syscalls** with full capability enforcement
- Runs a **cooperative scheduler** with `fxsave`/`fxrstor` context switching
- Manages memory with a **recursive page table** and custom slab allocator
- Renders a **dark-glass themed desktop** with composited windows, terminal, and taskbar
- Exposes a **30+ command shell** with process, memory, network, and filesystem introspection

---

## 🏗️ Architecture Overview

ANKH is organized as a **layered capability kernel** — each layer exposes strictly-typed capabilities to the layer above, never raw pointers or privileges.

```
┌─────────────────────────────────────────────────────────────────┐
│                        USERSPACE (Ring 3)                       │
│  ┌─────────────┐ ┌─────────────┐ ┌─────────────┐ ┌───────────┐  │
│  │   Shell     │ │  Forktest   │ │  Ring3 App  │ │  Your ELF │  │
│  └──────┬──────┘ └──────┬──────┘ └──────┬──────┘ └─────┬─────┘  │
└─────────┼────────────────┼────────────────┼────────────┼────────┘
          │                │                │            │
          ▼                ▼                ▼            ▼
┌─────────────────────────────────────────────────────────────────┐
│                    SYSCALL INTERFACE (93 calls)                 │
│  Process • File • IPC • Network • Time • Capability • Debug    │
└────────────────────────────┬────────────────────────────────────┘
                             │
                             ▼
┌─────────────────────────────────────────────────────────────────┐
│                         KERNEL CORE (Ring 0)                    │
│  ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌───────┐  │
│  │Scheduler │ │  VFS     │ │  Net     │ │   GPU    │ │Memory │  │
│  │          │ │          │ │          │ │          │ │       │  │
│  │Cooperative│ │RAMFS/ext2│ │Loopback/ │ │VESA/FB  │ │Frame  │  │
│  │Multitask │ │Pipes/PTY │ │Ethernet  │ │Compositor│ │Alloc  │  │
│  └──────────┘ └──────────┘ └──────────┘ └──────────┘ └───────┘  │
│  ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌──────────┐             │
│  │Capabilities│ │ Process  │ │  IPC     │ │  Time    │             │
│  │  System   │ │  Manager │ │  Channels│ │  Manager │             │
│  └──────────┘ └──────────┘ └──────────┘ └──────────┘             │
└────────────────────────────┬────────────────────────────────────┘
                             │
                             ▼
┌─────────────────────────────────────────────────────────────────┐
│                      ARCHITECTURE LAYER (x86_64)                │
│  GDT • IDT • TSS • APIC • Paging • Context Switch • MSRs       │
│  PVH Entry • Multiboot2 • Limine • 32→64 Transition            │
└─────────────────────────────────────────────────────────────────┘
```

### Layer Responsibilities

| Layer | File | What It Owns |
|-------|------|--------------|
| **Boot** | `src/arch/boot/entry.S` | Real mode entry, GDT load, paging enable, long mode jump |
| **Boot** | `src/arch/boot/boot32.S` | 32-bit protected mode stub, CPU detection, memory map |
| **Boot** | `src/arch/pvh_note.rs` | PVH ELF note injection at offset `0x80` |
| **CPU** | `src/arch/gdt.rs` | Global Descriptor Table — kernel/user code/data/TSS |
| **CPU** | `src/arch/idt.rs` | Interrupt Descriptor Table — 256 vectors, IST stacks |
| **CPU** | `src/arch/tss.rs` | Task State Segment — per-CPU IST, syscall entry |
| **CPU** | `src/arch/apic.rs` | Local/IO APIC, timer calibration, IPI |
| **CPU** | `src/arch/context.rs` | `Context`, `enter_user_mode`, `fxsave`/`fxrstor` |
| **Memory** | `src/arch/paging.rs` | Recursive PML4, kernel/user page tables, map/unmap |
| **Memory** | `src/kernel/heap.rs` | Slab allocator, `GlobalAlloc`, OOM handling |
| **Scheduler** | `src/kernel/scheduler.rs` | Task struct, run queues, `yield_now`, wakeup |
| **Syscalls** | `src/kernel/syscall.rs` | Dispatch table, arg decode, `validate_user_ptr` × 51 |
| **Process** | `src/kernel/process.rs` | `fork`, `execve`, ELF loader, `exit`, `waitpid` |
| **VFS** | `src/kernel/vfs.rs` | `File`, `Dir`, `Mount`, RAMFS, ext2 (RO), pipes, PTY |
| **Network** | `src/kernel/net.rs` | Loopback, Ethernet, ARP, ICMP, TCP/UDP checksums |
| **GPU** | `src/kernel/gpu/` | VESA framebuffer, compositor, windows, widgets, shell_app |
| **Input** | `src/arch/keyboard.rs` | PS/2 set 1 scancodes, mouse, key translation |

---

## 🔐 Security Model: Capabilities, Not Privileges

ANKH rejects the traditional "root vs user" model. Instead, **every operation requires a capability** — an unforgeable token authorizing a specific action on a specific object.

```
┌────────────────────────────────────────────────────────────────┐
│                    CAPABILITY GATES                            │
├────────────────────────────────────────────────────────────────┤
│                                                                │
│  Process A                    Kernel                   Process B│
│     │                          │                          │     │
│     ├─ cap:proc_fork ─────────►│                          │     │
│     │                          ├─ check: valid? ──────────┤     │
│     │                          │                          │     │
│     ├─ cap:file_write ────────►│                          │     │
│     │                          ├─ check: valid? ──────────┤     │
│     │                          │                          │     │
│     └─ cap:net_bind ──────────►│                          │     │
│                                │                          │     │
└────────────────────────────────────────────────────────────────┘
```

### Hardened by Default

| Mechanism | Status | Details |
|-----------|--------|---------|
| **NX Enforcement** | ✅ | `EFER.NXE = 1` at boot — no executable data pages |
| **SMAP** | ✅ | `CR4.SMAP = 1` — `STAC`/`CLAC` around every user access |
| **User Pointer Validation** | ✅ | 51 `validate_user_ptr` call sites — every pointer range-checked |
| **Kernel/User Page Tables** | ✅ | Separate PML4s — kernel mappings never in user space |
| **Per-Task Kernel Stacks** | ✅ | 16 KiB + sentinel guard page — underflow detection |
| **Capability Checks** | ✅ | `fork`/`exec`/`kill`/`signal` all gated |
| **Ring Isolation** | ✅ | `syscall`/`sysret` MSRs, `SYSCALL_MASK` filtering |
| **Stack Canaries** | ⏳ | Planned — per-task randomized canary |

> ⚠️ **The kernel debug shell runs in Ring 0.** It is a **debugging interface** with full system access — **not a security boundary**. A capability-gated Ring-3 production shell is on the roadmap.

---

## 🚀 Quick Start

### Prerequisites

```bash
# Rust toolchain (stable works, nightly preferred for asm! features)
rustup target add x86_64-unknown-none
rustup component add rust-src llvm-tools-preview

# Linker
# rust-lld ships with Rust — no extra install needed

# QEMU for testing
# Ubuntu/Debian: sudo apt install qemu-system-x86_64
# Arch: sudo pacman -S qemu-system-x86_64
# macOS: brew install qemu
# Windows: choco install qemu (or use WSL)

# 32-bit boot stub (optional — prebuilt ISOs skip this)
# Ubuntu: sudo apt install nasm gcc-multilib
# Arch: sudo pacman -S nasm gcc
```

### Build the Kernel

```bash
# Release build — ELF64 with PVH boot notes at 0x80
cargo build --release

# Kernel binary:
# target/x86_64-unknown-none/release/ankh  (~4.3 MB)
```

### Create a Bootable ISO

**Linux / WSL / macOS:**
```bash
./build_ankh.sh          # Uses grub-mkrescue + xorriso
# Output: ankh.iso (~9.1 MB)
```

**Windows (native):**
```cmd
.\build.bat              # Uses prebuilt grub modules
# Output: ankh.iso
```

**Via Makefile (two-stage: 32-bit stub → 64-bit kernel):**
```bash
make                     # Builds boot32.S + kernel + ISO
```

> 💡 **PVH Boot Protocol**: ANKH boots via PVH — the ELF **must** have a `PT_NOTE` segment at file offset `0x80`. The `build.rs` script patches this automatically. **Never change the kernel load address (`0x100000`).**

### Run in QEMU

```bash
# Full graphical boot (recommended)
qemu-system-x86_64 -cdrom ankh.iso -m 256 -vga std

# Headless with serial console (CI-friendly)
qemu-system-x86_64 -cdrom ankh.iso -m 256 -nographic -serial stdio

# With KVM acceleration (Linux host)
qemu-system-x86_64 -cdrom ankh.iso -m 256 -enable-kvm -cpu host

# Debug with GDB
qemu-system-x86_64 -cdrom ankh.iso -m 256 -s -S &
# Then: gdb -ex "target remote :1234" target/x86_64-unknown-none/release/ankh
```

---

## 🖥️ What You'll See

### 1. Boot Sequence — The Capability Gates

```
[ANKH] PVH entry @ 0x100000
[ANKH] Capability gates initializing...
[ANKH]  ├─ Memory: 128 MiB detected, 32768 frames
[ANKH]  ├─ Paging: Recursive PML4 @ 0xFFFFFFFFFFFFF000
[ANKH]  ├─ Heap: Slab allocator ready (8/16/32/64/128/256/512/1024/2048/4096)
[ANKH]  ├─ GDT/IDT/TSS: Loaded, IST stacks allocated
[ANKH]  ├─ APIC: Local APIC @ 0xFEE00000, timer calibrated
[ANKH]  ├─ Scheduler: Cooperative, 3 priority bands
[ANKH]  ├─ Syscalls: 93 entries registered
[ANKH]  ├─ VFS: RAMFS mounted at /, ext2 driver loaded
[ANKH]  ├─ Network: Loopback up, Ethernet driver probed
[ANKH]  ├─ GPU: VESA 1024x768x32 @ 0xFD000000
[ANKH]  ├─ Input: PS/2 keyboard + mouse initialized
[ANKH]  └─ Capabilities: System caps sealed
[ANKH] Kernel debug shell ready. Type 'help'.
ankh> _
```

### 2. Kernel Debug Shell — Ring 0 Power

```
ankh> help
Available commands:
  help      cat       ls        cd        echo      touch     mkdir
  rm        ps        mem       cpu       date      version   uname
  hostname  whoami    uptime    df        clear     halt      exit
  ifconfig  ifdown    kbtest    forktest  ring3     debug     help
  ...
ankh> ps
PID  PPID  STATE      CAPS                    NAME
1    0     RUNNING    CAP_ALL                 init
2    1     READY      CAP_FILE|CAP_NET        shell
3    1     SLEEPING   CAP_FILE                logger
ankh> mem
Total: 134217728  Used: 12582912  Free: 121634816  Kernel: 8388608
ankh> cpu
CPU 0: APIC ID 0, TSC 2394000000 Hz, 1 tasks
ankh> forktest
[forktest] Parent PID 4, Child PID 5
[forktest] Child exited with status 0
ankh> ring3
[ring3] Entering user mode... (CS=0x1B, SS=0x23)
user> whoami
user
user> exit
[ring3] Returned to kernel shell
```

### 3. Desktop UI — Dark Glass, Live Compositing

<p align="center">
  <img src="https://raw.githubusercontent.com/Unknown420-alt/ankh-rust-kernel/main/assets/desktop-demo.gif" alt="ANKH Desktop" width="720"/>
</p>

- **Window manager** — floating, resizable, minimizable, closeable
- **Compositor** — dirty-rect redraw, double-buffered, 60 FPS target
- **Terminal widget** — VT100 emulator, scrollback, true color
- **Taskbar** — clock, CPU/mem meters, window list, start menu
- **Widgets** — buttons, inputs, dropdowns, tooltips, command palette
- **Themes** — dark glass (default), high contrast, retro green

### 4. Ring-3 User Mode — Real Isolation

```rust
// User program (compiled separately, loaded via execve)
#![no_std]
#![no_main]

use ankh_user::{print, syscall, exit};

#[no_mangle]
fn _start() -> ! {
    print!("Hello from Ring 3!\n");
    let pid = syscall::getpid();
    print!("My PID: {}\n", pid);
    exit(0);
}
```

```
ankh> ring3
[ring3] Entering user mode...
user> ./hello_user
Hello from Ring 3!
My PID: 7
user> exit
[ring3] Returned to kernel shell
```

---

## 📋 Shell Commands (30+)

| Category | Commands |
|----------|----------|
| **Help & Info** | `help`, `version`, `uname`, `uptime`, `date`, `whoami`, `hostname` |
| **Filesystem** | `ls`, `cd`, `pwd`, `cat`, `touch`, `mkdir`, `rm`, `df`, `mount` |
| **Process** | `ps`, `kill`, `forktest`, `ring3`, `exec`, `bg`, `fg`, `jobs` |
| **Memory** | `mem`, `pmap`, `heap`, `frames`, `slabs` |
| **CPU** | `cpu`, `apic`, `msr`, `idt`, `gdt` |
| **Network** | `ifconfig`, `ifup`, `ifdown`, `ping`, `arp`, `netstat` |
| **Debug** | `debug`, `trace`, `bt`, `disasm`, `regs`, `klog` |
| **System** | `clear`, `halt`, `reboot`, `exit` |

> Run `help <command>` for usage. Tab completion works.

---

## 🏗️ Project Layout

```
ankh-rust-kernel/
├── .github/
│   └── workflows/build.yml       # CI: build + QEMU boot + security audit
├── .cargo/
│   └── config.toml               # rust-lld linker, target spec
├── src/
│   ├── main.rs                   # kernel_main() — subsystem bring-up
│   ├── lib.rs                    # #![no_std] library root
│   ├── arch/                     # x86_64 architecture layer
│   │   ├── boot/
│   │   │   ├── entry.S           # Real mode → long mode entry
│   │   │   ├── boot32.S          # 32-bit protected stub
│   │   │   ├── smp_entry.S       # AP startup (WIP)
│   │   │   └── user_shell.S      # Ring-3 entry trampoline
│   │   ├── gdt.rs                # Global Descriptor Table
│   │   ├── idt.rs                # Interrupt Descriptor Table
│   │   ├── tss.rs                # Task State Segment
│   │   ├── paging.rs             # Recursive PML4, map/unmap
│   │   ├── context.rs            # Context switch, enter_user_mode
│   │   ├── apic.rs               # Local/IO APIC, timer
│   │   ├── keyboard.rs           # PS/2 keyboard + mouse
│   │   ├── vga.rs                # VGA text mode driver
│   │   ├── pvh_note.rs           # PVH ELF note injection
│   │   └── mod.rs
│   ├── kernel/                   # Core subsystems
│   │   ├── scheduler.rs          # Cooperative multitasking
│   │   ├── syscall.rs            # 93 syscall dispatch table
│   │   ├── process.rs            # fork/exec/exit/wait, ELF loader
│   │   ├── capability.rs         # Capability system, gates
│   │   ├── vfs.rs                # Virtual FS, RAMFS, ext2, pipes, PTY
│   │   ├── pty.rs                # Pseudo-terminals
│   │   ├── net.rs                # Loopback, Ethernet, ARP/ICMP/TCP/UDP
│   │   ├── heap.rs               # Slab allocator, GlobalAlloc
│   │   ├── memory.rs             # Physical frame allocator
│   │   ├── ipc.rs                # Channels, endpoints, notifications
│   │   ├── time.rs               # TSC, HPET, pit, timers
│   │   ├── gpu/                  # Graphics subsystem
│   │   │   ├── mod.rs            # GPU abstraction
│   │   │   ├── framebuffer.rs    # VESA linear framebuffer
│   │   │   ├── compositor.rs     # Dirty-rect, double-buffer
│   │   │   ├── window.rs         # Window management
│   │   │   ├── widgets/          # Button, input, dropdown, etc.
│   │   │   ├── shell_app.rs      # Desktop shell
│   │   │   └── ...
│   │   └── mod.rs
│   ├── userspace/                # Shell & user programs
│   │   ├── shell.rs              # Kernel debug shell (30+ cmds)
│   │   ├── user_shell.rs         # Ring-3 shell (WIP)
│   │   ├── ring3.rs              # User mode entry/exit
│   │   ├── syscall_shim.rs       # User→kernel syscall stubs
│   │   ├── syscall_blob.rs       # Embedded user ELFs
│   │   ├── user_test_elf.rs      # Test programs
│   │   └── mod.rs
│   ├── lib_no_std/               # Utility library (no_std)
│   │   ├── src/
│   │   │   ├── collections.rs    # Vec, String, BTreeMap
│   │   │   ├── sync.rs           # Spinlock, Mutex, Once
│   │   │   ├── io.rs             # Read/Write traits
│   │   │   ├── primitives.rs     # Atomic, ordering
│   │   │   └── syscall_user.rs   # User syscall wrappers
│   │   └── Cargo.toml
│   ├── boot_stub.rs              # Boot info parsing
│   ├── multiboot.rs              # Multiboot2 parsing
│   ├── tests.rs                  # Unit tests (run in QEMU)
│   └── mb2_header.S              # Multiboot2 header
├── build.rs                      # ELF patching (PVH note @ 0x80)
├── Cargo.toml                    # Workspace root
├── Cargo.lock
├── Makefile                      # Two-stage build
├── linker.ld                     # Kernel link script (0x100000)
├── ankh.ld                       # Alternate link script
├── boot32.S                      # 32-bit boot assembly
├── entry64.S                     # 64-bit entry assembly
├── pvh_note.S                    # PVH note assembly
├── x86_64-ankh.json              # Rust target specification
├── build_ankh.sh                 # ISO builder (Linux/WSL)
├── build_iso.sh                  # ISO builder (grub-mkrescue)
├── build.bat                     # Windows build helper
├── .gitignore                    # Comprehensive ignore rules
├── README.md                     # This file
└── LICENSE                       # MIT OR Apache-2.0
```

---

## 🧪 Testing & CI

### Local Test Suite

```bash
# QEMU-backed integration tests
python tests/run_test.py

# Or Windows:
.\tests\run_tests.ps1
```

Tests cover:
- Boot → shell prompt
- Syscall dispatch (all 93)
- `fork`/`exec`/`exit`/`wait`
- VFS operations (RAMFS, pipes)
- Network loopback ping
- Ring-3 entry/exit
- GPU compositor render

### GitHub Actions CI

```yaml
# .github/workflows/build.yml
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - cargo build --release
      - cargo clippy -- -D warnings
      - cargo test --features test_mode

  qemu-test:
    needs: build
    runs-on: ubuntu-latest
    steps:
      - ./build_ankh.sh
      - qemu-system-x86_64 -cdrom ankh.iso -m 128 -nographic -serial stdio
      - grep -q "ANKH.*Kernel debug shell ready"

  security-audit:
    runs-on: ubuntu-latest
    steps:
      - cargo audit
      - cargo deny check
```

**Badge:** ![CI](https://img.shields.io/github/actions/workflow/status/Unknown420-alt/ankh-rust-kernel/build.yml?style=flat-square&logo=github)

---

## 📜 Roadmap

| Milestone | Target | Status |
|-----------|--------|--------|
| **v1.0** — Boot, shell, user mode, VFS, syscalls, security hardening (68 audit findings resolved) | ✅ | **DONE** |
| AI subsystem audit & integration | v1.1 | 🔄 In progress |
| Ring-3 capability-gated production shell | v1.2 | 📋 Planned |
| Working ext2 write support | v1.2 | 📋 Planned |
| Full TCP/IP stack (TCP state machine, retransmit) | v1.3 | 📋 Planned |
| ATA/AHCI disk driver integration | v1.3 | 📋 Planned |
| SMP bring-up (AP startup, per-CPU schedulers) | v2.0 | 📋 Planned |
| VirtIO drivers (net, block, GPU) | v2.0 | 📋 Planned |
| Dynamic linking (ELF `.so` support) | v2.0 | 📋 Planned |

---

## 🤝 Contributing

ANKH is a **learning-oriented kernel**. PRs welcome for:
- **Drivers** — network, block, GPU, input, audio
- **Subsystems** — filesystems, networking, scheduling
- **User programs** — shells, editors, games, tools
- **Documentation** — architecture guides, syscall reference
- **Tests** — QEMU scenarios, unit tests, fuzzing

### Golden Rules

```rust
// 1. NO stdlib — ever
#![no_std]
// use core::*, not std::*

// 2. No dynamic memory outside custom heap
// Alloc via kernel::heap::allocate(), not Box::new()

// 3. No thread-local storage
// Bare metal has no TLS — use per-CPU or explicit context

// 4. Kernel load address is immutable
// 0x100000 — hardcoded in linker.ld, entry.S, build.rs

// 5. Every user pointer validated
// validate_user_ptr(ptr, len)? — 51 call sites, no exceptions

// 6. Capabilities for everything
// No ambient authority — cap:proc_fork, cap:file_write, etc.
```

### Code Style

- `rustfmt` (enforced in CI)
- `clippy -D warnings` (enforced in CI)
- `cargo deny` for license/security checks
- Max 250 lines per file — split modules aggressively
- Exhaustive `match` — no `_ => unreachable!()`

---

## 📄 License

**Dual-licensed** under your choice of:
- **MIT License** — `LICENSE-MIT`
- **Apache License 2.0** — `LICENSE-APACHE`

See `LICENSE` for the combined text.

---

## 🙏 Acknowledgments

Built on the shoulders of:
- **Phil Oppermann** — *Writing an OS in Rust* (blog series that started it all)
- **OSDev Wiki** — The bible of bare-metal development
- **Rust Language Team** — For making systems programming safe *and* expressive
- **QEMU Developers** — The only way to test kernels at 2 AM
- **Every kernel hacker** who ever stared at a triple fault and didn't quit

---

<p align="center">
  <b>Built from nothing, byte by byte — the ANKH kernel team.</b><br/>
  <sub>Star ⭐ the repo if this made you want to write a kernel.</sub>
</p>

<p align="center">
  <a href="https://github.com/Unknown420-alt/ankh-rust-kernel/releases/latest">
    <img src="https://img.shields.io/badge/Download-v1.0.0%20(ankh.elf%20%7C%20ankh.iso)-brightgreen?style=for-the-badge" alt="Download"/>
  </a>
</p>