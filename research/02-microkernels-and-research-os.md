# Comprehensive Survey: Microkernels & Research Operating Systems

**Generated:** 2026-06-30
**Scope:** All notable microkernel, research, Rust-based, capability-based, unikernel, and AI-native OS projects

---

## Table of Contents

1. [Microkernels](#1-microkernels)
2. [Research Operating Systems](#2-research-operating-systems)
3. [Rust Kernels](#3-rust-kernels)
4. [Capability-Based Systems](#4-capability-based-systems)
5. [Unikernels](#5-unikernels)
6. [AI/ML Native Operating Systems](#6-aiml-native-operating-systems)

---

## 1. Microkernels

### 1.1 seL4

- **Website:** https://sel4.systems
- **Status:** Active (maintained by seL4 Foundation, Data61/CSIRO)
- **Architecture:** Third-generation microkernel (L4 family). Pure microkernel — only IPC, scheduling, and capability management in kernel.
- **Unique Innovations:**
  - **First formally verified OS kernel** — machine-checked proof of functional correctness (C code matches abstract spec). Proofs in Isabelle/HOL.
  - **Information-flow security proofs** — full binary-level proof of integrity and confidentiality properties.
  - **Capability-based access control** — all resource access mediated through unforgeable capabilities.
  - **Worst-case execution time (WCET) analysis** — predictable real-time behavior with bounded interrupt latency.
  - **Binary-level verification** — proofs hold against the actual compiled binary, not just source.
- **Key Technical Decisions:**
  - Written in C (not Rust) for toolchain maturity at time of development.
  - ~10,000 lines of C code (kernel proper), one of the smallest verified codebases.
  - Static kernel memory allocation — no dynamic allocation in kernel, enabling proofs.
  - Two-level page table management (untyped memory objects allocated at capability level).
  - Synchronous IPC via endpoint objects with direct process switching.
- **Limitations:**
  - Requires significant adaptation to port existing software (POSIX not native).
  - Verification scope doesn't extend to device drivers (unverified device access is largest attack surface).
  - Performance overhead from capability checks on every operation.
  - Steep learning curve for system integration.
- **Current Status:** Commercially deployed (BMW, DARPA projects, seL4-based automotive/defense systems). Actively developed with CAmkES framework.

### 1.2 QNX

- **Website:** https://blackberry.qnx.com
- **Status:** Active (BlackBerry QNX division, commercially deployed)
- **Architecture:** Real-time microkernel (RTOS). Message-passing IPC between all components.
- **Unique Innovations:**
  - **Mature commercial microkernel** — deployed in billions of devices (automotive infotainment, ADAS, medical devices).
  - **Deterministic real-time scheduling** — O(1) priority-based preemptive scheduler.
  - **Process-level isolation** — every driver, file system, network stack runs in separate user-space processes.
  - **Transparent distributed processing** — IPC works transparently across network boundaries.
  - **Photon microGUI** — microkernel-native windowing system (QNX SDP now includes screen/wgtio).
- **Key Technical Decisions:**
  - POSIX-compliant API reduces porting effort.
  - QNX Neutrino RTOS (modern) uses binary message passing with scatter-gather lists.
  - Resource manager architecture — filesystems, device drivers, and protocol stacks are resource managers responding to POSIX messages.
  - Kernel is ~100KB; boots in milliseconds.
  - Licensed binary — not open source (QNX SDP requires license).
- **Limitations:**
  - Proprietary and commercial — no open-source kernel.
  - Single-address-space per process; less isolation than capability-based systems.
  - Not designed for general-purpose desktop use.
  - Limited hardware support outside embedded/automotive targets.
- **Current Status:** Dominant in automotive safety-critical systems (IVI, ADAS Level 2+). BlackBerry actively develops.

### 1.3 MINIX 3

- **Website:** https://www.minix3.org (now archived)
- **Status:** Effectively inactive (last significant release ~2014; creator Tanenbaum retired)
- **Architecture:** Third-generation microkernel. Microkernel itself runs in ring 0; all drivers, file systems, and network stack in ring 1 (user space).
- **Unique Innovations:**
  - **Self-healing kernel** — drivers can be restarted on failure without system reboot. Monitors driver behavior via IPC message tracing and can revoke capabilities.
  - **Reincarnation Server** — a privileged user-space server that monitors drivers and automatically restarts faulty ones.
  - **Driver-level fault tolerance** — unique among OS kernels. Failed NIC driver can be replaced on-the-fly.
  - **POSIX compatibility** — full POSIX layer runs as a user-space server (replib).
  - **Designed for high reliability** — Tanenbaum's thesis: most OS crashes come from buggy drivers, so isolate them.
- **Key Technical Decisions:**
  - Microkernel is ~6,000 lines of C — extremely small.
  - Every driver, including timer and interrupt handlers, runs in user space.
  - Inter-component communication via synchronous message passing.
  - End-to-end principle: mechanism in kernel, policy in user-space servers.
  - Built as a research OS for studying OS reliability.
- **Limitations:**
  - Performance overhead significant for driver-heavy workloads (context switch per driver call).
  - Never achieved mainstream adoption.
  - Development effectively stopped (~2014); not actively maintained.
  - Limited hardware support; never had strong community.
- **Current Status:** Archived. Historical significance as reliability-focused microkernel research.

### 1.4 Fuchsia (Zircon Kernel)

- **Website:** https://fuchsia.dev
- **Status:** Active (Google, but with reduced team as of 2024-2025)
- **Architecture:** Microkernel (Zircon) + user-space services (Flutter-based UI). Capability-based.
- **Unique Innovations:**
  - **Zircon kernel** — not Linux-derived; new kernel with capability-based security.
  - **FuchsiaIDL (FIDL)** — interface definition language for IPC between components. All inter-component communication is formally defined.
  - **Component Framework** — sandboxed execution environment where every component gets explicit capabilities.
  - **Flutter-based UI (Scenic)** — rendering pipeline runs as a user-space compositor, not in kernel.
  - **Software Update System (SWD)** — A/B partition updates with rollback support built into the OS.
  - **No Linux compatibility layer** — intentionally breaks from Linux to enforce clean design.
- **Key Technical Decisions:**
  - Zircon is a hybrid microkernel — some services (scheduler, IPC, memory management) in kernel; filesystem, networking, display in user space.
  - Written in C++ and Rust (Zircon kernel).
  - Uses handles and VMOs (Virtual Memory Objects) as primary capability types.
  - Designed for IoT/embedded but ambitious enough for mobile/desktop.
  - `fx` and `ffx` toolchain for development.
- **Limitations:**
  - Google reduced Fuchsia team (2023-2024 layoffs); uncertain long-term future.
  - No production devices shipped (Nest Hub experiments cancelled).
  - Small developer community compared to Linux/Android.
  - Incomplete API stability — many breaking changes during development.
  - No standard package manager or app ecosystem.
- **Current Status:** Active but with reduced investment. Zircon kernel development continues but Fuchsia product ambitions scaled back.

### 1.5 Redox OS

- **Website:** https://www.redox-os.org
- **Status:** Active (Jeremy Soller, community)
- **Architecture:** Microkernel written in Rust. Unix-like user space. Capability-based (partially).
- **Unique Innovations:**
  - **First Rust microkernel** (or among the first) designed for general-purpose use.
  - **Unix-like but not Unix** — familiar POSIX-like interface, but built on Rust safety guarantees.
  - **All drivers in user space** — file systems, network stack, display server, window manager all run as separate processes.
  - **pkg-config based package management** — packages built with Cargo; binary packages for Redox.
  - **Sodium editor** — built-in text editor demonstrating GUI capabilities.
  - **Orbital** — windowing system written in Rust.
- **Key Technical Decisions:**
  - Kernel written entirely in Rust with `#![no_std]` — no heap allocator in kernel.
  - Message-based IPC (similar to Plan 9's 9P protocol for file operations).
  - Uses POSIX-like syscall interface but implemented via IPC to user-space servers.
  - Memory safety guaranteed by Rust at compile time — no buffer overflows, use-after-free.
  - Redoxer — tool to cross-compile Rust programs for Redox.
- **Limitations:**
  - Very small team (essentially one core developer + contributors).
  - Limited hardware support — mainly runs in QEMU.
  - Incomplete POSIX compatibility — many Linux programs don't compile.
  - No production deployment.
  - Performance not yet competitive with mature kernels.
- **Current Status:** Active development. One of the most ambitious hobby/research OS projects.

### 1.6 GNU Hurd

- **Website:** https://www.gnu.org/software/hurd/
- **Status:** Stagnant (effectively inactive since ~2015)
- **Architecture:** Microkernel (GNU Mach or L4/Hurd) with user-space servers implementing POSIX, filesystem, networking.
- **Unique Innovations:**
  - **Translator concept** — filesystems are user-space programs that translate between on-disk format and GNU Hurd's namespace. Any file can be a virtual filesystem.
  - **Extensibility through translators** — mount a tar archive, a network resource, or a database as a filesystem by running a translator.
  - **Built on GNU Mach** (CMU Mach derivative) — originally designed for L4/Hurd (never completed).
  - **Transparent networking** — trans (transparent networking) allows remote filesystems to be accessed as local.
- **Key Technical Decisions:**
  - Uses GNU Mach (Mach 3.0 + BSD personality) as microkernel.
  - Written primarily in C.
  - Designed by GNU project (Richard Stallman) as the free software kernel.
  - Intended to be the GNU project's kernel, but Linux filled that role first.
  - Debian GNU/Hurd is the most complete distribution.
- **Limitations:**
  - Decades of development with minimal practical results.
  - GNU Mach has performance and scalability issues (Mach heritage).
  - No production use.
  - Very few developers; largely a historical artifact.
  - L4/Hurd port (needed for performance) was never completed.
- **Current Status:** Stagnant. Historical importance as the "intended" GNU kernel.

### 1.7 L4 Family

#### 1.7.1 Original L4 (Jochen Liedtke)

- **Status:** Historical (original implementation)
- **Architecture:** Second-generation microkernel. IPC-focused design.
- **Unique Innovations:**
  - **IPC performance as primary design goal** — Liedtke proved that microkernel overhead comes from IPC, so make IPC fast.
  - **Address space switching via direct process switch** — no memory copy on IPC; kernel maps target's address space directly.
  - **Minimal kernel** — only ~10,000 instructions for IPC, scheduling, address space management.
  - **Verified fast path** — IPC fast path optimized to avoid unnecessary saves/restores.
- **Key Technical Decisions:**
  - Written in assembly (original L4) for performance.
  - Synchronous IPC with no kernel buffering (end-to-end principle).
  - Fixed-size IPC message registers (avoid dynamic allocation).
  - Kernel entry via syscall interface, not exception handling.

#### 1.7.2 OKL4 (Open Kernel Labs)

- **Status:** Active (Qualcomm subsidiary, OK Labs acquired by General Dynamics)
- **Architecture:** L4 microkernel optimized for mobile/virtualization.
- **Unique Innovations:**
  - **L4 on ARM mobile processors** — first L4 port to ARM Cortex-A.
  - **OKL4 hypervisor** — runs Linux alongside real-time OS on same hardware (e.g., Qualcomm Snapdragon baseband).
  - **Trusted execution environments** — used in Qualcomm's TrustZone implementations.
  - **Used in ~1.5 billion devices** (Qualcomm baseband processors).
- **Key Technical Decisions:**
  - Written in C and ARM assembly.
  - Focused on virtualization and ARM platform support.
  - OKL4 Microvisor — hypervisor product based on L4.
  - Commercial licensing model.

#### 1.7.3 Codezero

- **Status:** Defunct (last activity ~2012)
- **Architecture:** L4 microkernel for ARM embedded systems.
- **Unique Innovations:**
  - **Open-source L4 for ARM** — one of the first open L4 implementations.
  - **Capability-based** — resource management through capabilities.
  - **Virtualization support** — ran Linux as guest OS on ARM.
- **Key Technical Decisions:**
  - Written in C targeting ARM.
  - Released under GPLv3.
  - Designed for embedded/mobile virtualization.
- **Limitations:** Project abandoned; superseded by OKL4 and other L4 implementations.

#### 1.7.4 NOVA

- **Website:** https://hypervisor.org
- **Status:** Active ( TU Dresden, Udo Steinberg)
- **Architecture:** Microkernel hypervisor. Capability-based, formally designed.
- **Unique Innovations:**
  - **Capability-based access control** — all resources (memory, IRQs, ports) accessed via capabilities.
  - **Virtualization-first design** — designed primarily as a hypervisor, not a general-purpose OS kernel.
  - **Formal specification** — has a formal specification in B method.
  - **Minimal trusted computing base** — ~6,000 lines of C++.
  - **Nested page table management** — hardware-assisted virtualization support.
- **Key Technical Decisions:**
  - Written in C++.
  - Uses AMD-V/Intel VT-x hardware virtualization.
  - Synchronous IPC with capability delegation.
  - Designed for security-critical and real-time virtualization.
- **Limitations:**
  - Academic/research focus — no commercial deployment.
  - Limited documentation.
  - Small development team.

#### 1.7.5 Fiasco.OC / L4Re

- **Website:** https://os.inf.tu-dresden.de/L4Re/
- **Status:** Active (TU Dresden)
- **Architecture:** L4 microkernel with L4Re microruntime.
- **Unique Innovations:**
  - **L4Re runtime environment** — comprehensive framework for building L4-based systems.
  - **Fiasco.OC** — object-capability L4 kernel with formally verified properties.
  - **sigma0** — initial task that manages bootstrap memory and capability delegation.
  - **Used in automotive** — BMW iDrive system uses L4Re-based stack.
- **Key Technical Decisions:**
  - Written in C and C++.
  - Open source (BSD license for kernel, some userspace components proprietary).
  - Integrated debugging and tracing infrastructure.

#### 1.7.6 seL4 (covered separately in 1.1)

### 1.8 Zephyr RTOS

- **Website:** https://zephyrproject.org
- **Status:** Active (Linux Foundation, 600+ member companies)
- **Architecture:** Real-time microkernel (or monolithic, configurable). Targets microcontrollers and embedded.
- **Unique Innovations:**
  - **Modular kernel architecture** — kernel can be configured as monolithic or microkernel-like at build time.
  - **Device tree integration** — hardware description via device tree for portable board support.
  - **Native Bluetooth stack** — one of the best embedded BLE stacks.
  - **Trusted Firmware-M integration** — ARM TrustZone support built-in.
  - **West meta-tool** — build system and dependency manager.
  - **Broadest hardware support** of any RTOS (x86, ARM, ARC, RISC-V, MIPS, Xtensa, etc.).
- **Key Technical Decisions:**
  - Written primarily in C with some C++.
  - Apache 2.0 license.
  - Cooperative and preemptive threading.
  - No memory protection on small MCUs (MPU-based on larger ones).
  - Designed for resource-constrained devices (2KB RAM minimum).
- **Limitations:**
  - No memory protection on smallest targets.
  - Complex configuration system (Kconfig).
  - Not designed for application-level computing (embedded/RTOS only).
  - Documentation can be overwhelming due to breadth of features.
- **Current Status:** Thriving — dominant embedded RTOS for new IoT projects. 1000+ boards supported.

### 1.9 Keyhac / KeyKOS / Nemesis

#### KeyKOS
- **Status:** Historical (1980s-1990s)
- **Architecture:** Capability-based persistent OS built on Multics heritage.
- **Unique Innovations:**
  - **Persistent objects** — all objects (including processes) survive system restarts.
  - **Capability-based security** — unforgeable tokens for all resource access.
  - **Key numbers** — capabilities implemented as 128-bit keys.
  - **Direct persistence** — system state stored on disk, booted into running state.
- **Key Technical Decisions:**
  - Built on Multics concepts (segments, capabilities, rings).
  - Written in assembly and PL/I on IBM mainframes.
  - Domain concept (like processes but persistent).
- **Limitations:** Never left IBM mainframe environment; limited adoption.

#### Nemesis
- **Status:** Historical (1990s, Cambridge/UW/DEC SRC)
- **Architecture:** Exokernel with capability-based access control.
- **Unique Innovations:**
  - **Exokernel design** — kernel only multiplexes hardware; all abstractions in user space.
  - **Application-level resource management** — applications directly manage page tables, scheduling.
  - **Scheduling and multiplexing (SAM)** — user-space scheduling with kernel-mediated hardware access.
- **Key Technical Decisions:**
  - Written in Modula-3.
  - Designed for quality-of-service (QoS) guarantees in multimedia systems.
  - No kernel-level abstractions — applications see raw hardware.

---

## 2. Research Operating Systems

### 2.1 Plan 9 from Bell Labs

- **Website:** https://9p.io/plan9
- **Status:** Legacy (open-sourced 2000; Inception contributes 9front fork)
- **Architecture:** Distributed OS. Everything is a file (including network, processes, graphics).
- **Unique Innovations:**
  - **Everything is a file** — processes, network connections, devices, users, namespaces all represented as files in a unified namespace.
  - **Per-process namespaces** — each process can have its own view of the filesystem namespace. Mount/unmount/rename at will.
  - **9P protocol** — network-transparent file protocol. Files can be served over the network with no special code.
  - **CPU servers** — computational resources served via 9P, allowing transparent remote execution.
  - **No shared memory** — all communication via 9P file protocol.
  - **Unicode (UTF-8)** — Plan 9 was first OS to use UTF-8 natively.
  - **Inferno** (Plan 9's successor) added virtual OS capability.
- **Key Technical Decisions:**
  - Written in C (kernel and user space).
  - Dis kernel — message-passing kernel with per-process namespaces.
  - Styx/9P2000 protocol for all IPC.
  - No POSIX compatibility (intentionally different from Unix).
  - No /dev, /proc, /sys etc. — namespaces are personal to each process.
- **Limitations:**
  - Never achieved mainstream adoption.
  - Small user/developer community.
  - Limited hardware support.
  - Documentation was historically poor (improved with open-source release).
  - 9P protocol has overhead for local operations.
- **Current Status:** Legacy. 9front (community fork) actively maintained. Influenced Linux's /proc, FUSE, and namespace features.

### 2.2 Inferno

- **Website:** https://github.com/inferno-os/inferno-3rd-edition
- **Status:** Legacy (last release ~2015; mostly inactive)
- **Architecture:** Distributed OS (Plan 9 successor). Virtual OS concept — runs as application on host OS or standalone.
- **Unique Innovations:**
  - **Virtual OS** — Inferno can run as a process on Linux/Windows/Unix OR as standalone OS.
  - **Dis VM** — bytecode virtual machine for portable execution (like Java VM but designed for OS).
  - **Limbo programming language** — type-safe language for writing Inferno applications (predecessor concepts to Go).
  - **Styx protocol** — evolved 9P for network-transparent file access.
  - **Same code runs everywhere** — kernel, libraries, and applications all compiled to Dis bytecode.
- **Key Technical Decisions:**
  - Written in C (kernel) and Limbo (applications).
  - Designed by same team as Plan 9 (Rob Pike, Phil Winterbottom, et al.).
  - Layered architecture: kernel → Dis VM → Limbo runtime → applications.
  - Acquired by Vita Nuova Holdings.
- **Limitations:**
  - Dis VM performance overhead.
  - Limbo never gained traction outside Inferno.
  - Small community; academic audience only.
- **Current Status:** Archived. Influenced Go language design (channels, interfaces, garbage collection concepts).

### 2.3 HelenOS

- **Website:** https://www.helenos.org
- **Status:** Active (Czech academic project, Charles University)
- **Architecture:** Microkernel. Multi-server, multi-platform.
- **Unique Innovations:**
  - **Fully server-based architecture** — all OS services (filesystem, networking, device drivers, IPC) as user-space servers.
  - **Platform-independent kernel** — same kernel runs on IA-32, AMD64, ARM, MIPS, RISC-V, SPARC, ia64.
  - **Asynchronous IPC** — message-passing with optional async completion notifications.
  - **Live update** — can replace running server components without system restart.
  - **Genode integration** — has experimented with Genode as component framework.
- **Key Technical Decisions:**
  - Written primarily in C with some C++.
  - BSD license.
  - Custom C runtime (no glibc dependency).
  - Designed as a teaching and research OS.
- **Limitations:**
  - Academic project — limited production use.
  - Incomplete POSIX compatibility.
  - Small developer team.
- **Current Status:** Active development. Regular releases. Used in university courses.

### 2.4 Managarm

- **Website:** https://github.com/managarm/managarm
- **Status:** Active (individual developer, Alexander van der Grinten)
- **Architecture:** Microkernel with async IPC. Unix-like.
- **Unique Innovations:**
  - **Fully asynchronous IPC** — all kernel-user and user-user communication is async, improving throughput.
  - **C++20 implementation** — modern C++ with coroutines for async patterns.
  - **Wayland compositor** — built-in graphical environment from early development.
  - **POSIX compatibility** — aims for broad POSIX compatibility to run real software.
  - **Fast boot** — targets sub-second boot with minimal init.
- **Key Technical Decisions:**
  - Written in C++20 with extensive use of coroutines (co_await).
  - Uses bragi — custom serialization library for IPC messages.
  - Runs on x86_64; experimental RISC-V support.
  - Custom libc port for POSIX compatibility.
  - libasync — async I/O library for user-space servers.
- **Limitations:**
  - Single developer for most of its life.
  - Not production-ready.
  - Limited hardware support (x86_64 primary).
- **Current Status:** Active. Regular commits. One of the most technically interesting modern microkernel projects.

### 2.5 Sortix

- **Website:** https://sortix.org
- **Status:** Active (Jonas 'Sortie' Termansen)
- **Architecture:** Self-hosting Unix-like OS with capability-based security.
- **Unique Innovations:**
  - **Recursive self-hosting toolchain** — builds itself from source, including its own compiler (Sortix compiler, based on GCC/LLVM).
  - **Capability-based** — unforgeable file descriptors for all resource access.
  - **Init script system** — custom init system designed for OS development.
  - **Nightly releases** — automated build and release pipeline.
  - **Self-hosting** — can compile itself entirely from source.
- **Key Technical Decisions:**
  - Written in C++ (kernel and userspace).
  - Custom C++ standard library implementation.
  - Custom ABI — not compatible with Linux.
  - Designed as a hobby OS with serious engineering.
- **Limitations:**
  - Single developer.
  - Very limited software ecosystem.
  - Not POSIX-compatible (intentionally different design).
- **Current Status:** Active. Impressive single-developer achievement.

### 2.6 SerenityOS / Ladybird

- **Website:** https://serenityos.org / https://ladybird.org
- **Status:** Active (Andreas Kling, community; Ladybird browser as separate project)
- **Architecture:** Monolithic Unix-like OS with custom everything — kernel, userspace, GUI, browser.
- **Unique Innovations:**
  - **Complete from scratch** — everything built from zero: kernel, C library, C++ standard library, window server (WindowServer), browser (Ladybird), games, apps.
  - **Haiku-inspired GUI** — retro-modern aesthetic with native look.
  - **Ladybird browser** — WebKit-based browser now spun off as independent project, gaining significant traction.
  - **No Linux/BSD code** — intentionally avoids inheriting Unix/Linux complexity.
  - **Rapid development** — driven by passionate community; many features added quickly.
- **Key Technical Decisions:**
  - Written in C++ (kernel and userspace).
  - Custom everything — no glibc, no X11, no Wayland.
  - Custom IPC protocol for client-server communication.
  - x86_64 primary platform; ARM64 support in progress.
  - AMD64 kernel with custom virtual memory manager.
  - LibJS — custom JavaScript engine for web compatibility.
- **Limitations:**
  - Not production-ready (hobby/research OS).
  - Limited hardware support.
  - Security not audited (not designed for security-critical use).
  - Very dependent on one person (Andreas Kling) though community growing.
- **Current Status:** Very active. Ladybird browser is a major success story — gaining browser engine independence. SerenityOS itself actively developed.

### 2.7 ToaruOS

- **Website:** https://toaruos.org
- **Status:** Active (Kevin Lange)
- **Architecture:** Unix-like monolithic kernel with modular user-space.
- **Unique Innovations:**
  - **Custom everything** — kernel, libc, compositor (kmscon), terminal emulator, display server all written from scratch.
  - **Compositor** — built-in Wayland-compatible compositor (ToaruWM).
  - **Graphics stack** — custom framebuffer-based graphics with compositing.
  - **Self-hosting** — can compile itself with its own toolchain.
- **Key Technical Decisions:**
  - Written in C.
  - Custom libc — not glibc or musl.
  - x86_64 only.
  - Custom ELF loader, custom filesystem (AyuFS).
  - Designed as an educational/hobby project.
- **Limitations:**
  - Single developer.
  - Limited hardware support.
  - Not POSIX-compatible.
- **Current Status:** Active. Impressive single-developer project.

### 2.8 xv6

- **Website:** https://pdos.csail.mit.edu/xv6/
- **Status:** Active (MIT educational)
- **Architecture:** Simplified Unix V6 for teaching. Monolithic.
- **Unique Innovations:**
  - **Teaching tool** — designed for MIT 6.S081 (formerly 6.828) OS course.
  - **Small and readable** — ~10,000 lines of C; designed to be understood in a semester.
  - **RISC-V version** — now primarily targets RISC-V (x86 version exists but deprecated).
  - **Lab exercises** — structured coursework with grading scripts.
- **Key Technical Decisions:**
  - Written in C (and assembly for entry point).
  - Based on Unix V6 but simplified.
  - x86 and RISC-V versions.
  - xv6-riscv is the modern version.
- **Limitations:**
  - Intentionally simplified — not a real OS.
  - No networking, no graphics, no users.
  - Educational only.
- **Current Status:** Active as MIT course material. Widely used globally for OS education.

### 2.9 JOS (MIT 6.828/6.824 Lab OS)

- **Website:** https://github.com/mit-pdos/6.828-jos
- **Status:** Active (MIT educational, used alongside xv6)
- **Architecture:** Teaching OS with Unix-like design.
- **Unique Innovations:**
  - **Environment model** — uses "environments" instead of processes (Unix processes simplified).
  - **User-level page fault handling** — demonstrates trap handling for memory management.
  - **Preemptive multitasking** — timer interrupts for context switching.
  - **Network stack** — includes E1000 NIC driver and network support.
- **Key Technical Decisions:**
  - Written in C and x86 assembly.
  - x86 target.
  - Boot loader → kernel → user environments.
  - ELF loading for user programs.
- **Limitations:**
  - Educational — not production-ready.
  - Older codebase (uses x86 32-bit in some versions).
- **Current Status:** Active as MIT teaching material.

### 2.10 OS/161

- **Website:** https://os161.csail.mit.edu
- **Status:** Active (MIT educational)
- **Architecture:** Simplified Unix-like teaching OS.
- **Unique Innovations:**
  - **System call interface** — students implement real system calls.
  - **Virtual file system** — layered VFS design for teaching.
  - **MIPS target** — runs on MIPS Simulator (sys161).
  - **Assignment-driven** — designed around specific implementation assignments.
- **Key Technical Decisions:**
  - Written in C.
  - MIPS architecture (simulated).
  - Based on aspects of NetBSD.
- **Limitations:**
  - Educational only.
  - MIPS-specific (less relevant to modern hardware).
- **Current Status:** Active as educational tool at multiple universities.

### 2.11 TempleOS

- **Website:** https://templeos.org
- **Status:** Legacy (Terry Davis passed 2018; community preserves)
- **Architecture:** 64-bit ring-0 only, flat memory, single-address-space.
- **Unique Innovations:**
  - **Written entirely in HolyC** — Terry Davis's custom C dialect with metaprogramming.
  - **No memory protection** — all code runs in ring 0, no user/kernel separation.
  - **No networking** — intentionally excluded.
  - **No unicode** — only ASCII.
  - **64-bit only** — no 32-bit support.
  - **J operating system** — uses J-like language concepts.
  - **TempleOS Adventure** — built-in game as OS demonstration.
- **Key Technical Decisions:**
  - Custom compiler (HolyC).
  - Custom filesystem (RedSea).
  - Custom graphics (800x600, 16-color).
  - No external dependencies — everything built from scratch.
  - 640KB kernel — entire OS is tiny.
- **Limitations:**
  - No memory protection — one bug crashes everything.
  - No networking.
  - No modern hardware support.
  - Intentionally minimal — not designed for practical use.
  - Created by a single developer (Terry Davis, who struggled with mental illness).
- **Current Status:** Legacy. Community preserves the project. Cult following as unique computing artifact.

---

## 3. Rust Kernels

### 3.1 Redox OS

*(Covered in detail in Section 1.5)*

Key Rust kernel innovations:
- First Rust microkernel for general-purpose use
- All drivers in user space
- Capability-based (partially)
- Orbital windowing system

### 3.2 Theseus OS

- **Website:** https://github.com/theseus-os/Theseus
- **Status:** Active (Rice University research project, Kevin Boos)
- **Architecture:** Intralingual OS — entire OS in a single language (Rust) with no hardware abstraction layers.
- **Unique Innovations:**
  - **Intralingual design** — eliminates hardware abstraction layers (HAL) by using Rust traits for hardware abstraction. No C code, no assembly (except minimal entry).
  - **No hardware abstraction layer** — all hardware access through Rust's type system and traits.
  - **Live evolution** — modules can be hot-swapped at runtime without reboot.
  - **Memory safety without OS overhead** — Rust's ownership model provides safety guarantees that other OSes need a kernel/userspace split to achieve.
  - **CPU-local memory** — efficient per-CPU data structures.
  - **Single address space** — no virtual memory translation overhead (with capability-like protection via Rust).
- **Key Technical Decisions:**
  - Written entirely in Rust (`#![no_std]`).
  - No assembly (except minimal `_start`).
  - Built on `libtheseus` library OS model.
  - `theseus_cargo` — custom Cargo integration.
  - Targets x86_64.
- **Limitations:**
  - Research project — not production-ready.
  - Single address space means no memory protection between components (Rust's borrow checker is the protection).
  - Limited hardware support.
  - Small academic team.
- **Current Status:** Active. Published at top systems conferences (OSDI, ASPLOS). Demonstrates feasibility of intralingual OS design.

### 3.3 rCore / rCore-T6

- **Website:** https://rcore-os.cn
- **Status:** Active (Tsinghua University)
- **Architecture:** Unix-like teaching OS with multiple architecture support.
- **Unique Innovations:**
  - **Teaching OS for RISC-V, MIPS, x86** — teaches OS concepts across architectures.
  - **rCore-T6** — thread-based implementation with formal verification elements.
  - **Based on uCore** — evolved from uCore teaching OS.
  - **Batch/os/lab** — comprehensive lab system for OS courses.
- **Key Technical Decisions:**
  - Written in Rust.
  - Targets RISC-V primarily.
  - Chapter-based learning (each chapter implements one OS concept).
  - Uses `rustsbi` for SBI calls.
- **Limitations:**
  - Educational focus — not production-ready.
  - Based on existing educational OS designs.
- **Current Status:** Active. Widely used in Chinese universities for OS education.

### 3.4 rcore-os (community)

*(Same project as 3.3 — rCore is the main rCore-os project)*

### 3.5 kernel/ustar

- **Website:** https://github.com/ustar-official/ustar-kernel
- **Status:** Early development
- **Architecture:** Microkernel written in Rust.
- **Unique Innovations:**
  - **Actor model IPC** — uses actor model for inter-component communication.
  - **Capability-based** — unforgeable capabilities for resource access.
- **Key Technical Decisions:**
  - Written in Rust.
  - Targets RISC-V.
  - Actor-based architecture.
- **Limitations:**
  - Very early stage.
  - Limited documentation.
- **Current Status:** Early development / experimental.

### 3.6 Ardaku

- **Website:** https://github.com/ardaku/ardaku
- **Status:** Early/Experimental
- **Architecture:** Monolithic kernel with driver framework.
- **Unique Innovations:**
  - **Rust driver framework** — designed for safe driver development.
  - **async/await** — async driver model using Rust's async traits.
- **Key Technical Decisions:**
  - Written in Rust.
  - Custom driver model.
- **Limitations:**
  - Very early stage.
- **Current Status:** Experimental.

### 3.7 Kotonaru

- **Status:** Experimental
- **Architecture:** Microkernel in Rust.
- **Unique Innovations:**
  - **Capability-based IPC** — designed around capability passing.
- **Key Technical Decisions:**
  - Written in Rust.
  - Targets x86_64.
- **Limitations:**
  - Very early stage.
- **Current Status:** Experimental/early.

### 3.8 Robigalia

- **Website:** https://github.com/robigalia
- **Status:** Inactive (last significant activity ~2020)
- **Architecture:** Component-based OS built on seL4.
- **Unique Innovations:**
  - **Rust components on seL4** — builds a user-space OS environment on the formally verified seL4 kernel.
  - **Capability-based** — leverages seL4's capability system.
  - **SEL4-sel4rs** — Rust bindings for seL4 system calls.
- **Key Technical Decisions:**
  - Uses seL4 as microkernel.
  - Written primarily in Rust.
  - Component framework (类似 Genode but with Rust).
  - Focused on IoT/embedded security.
- **Limitations:**
  - Project appears inactive.
  - Small team.
  - Tied to seL4's development pace.
- **Current Status:** Inactive. Historical interest as Rust+seL4 integration.

### 3.9 Karvi

- **Status:** Experimental
- **Architecture:** Rust microkernel.
- **Unique Innovations:**
  - **Formal verification focus** — aims for verified Rust kernel.
- **Limitations:**
  - Very early stage.
- **Current Status:** Experimental.

### 3.10 Rust-SYS (various)

Various Rust kernel experiments exist:
- **rlibc** — Rust C library implementation for `#![no_std]`
- **rust-os** — multiple projects under this name
- **Writing an OS in Rust** (Philipp Oppermann's blog) — most influential tutorial, inspired many projects

---

## 4. Capability-Based Systems

### 4.1 Capsicum

- **Website:** https://www.cl.cam.ac.uk/research/security/capsicum/
- **Status:** Active (University of Cambridge)
- **Architecture:** Capability-based security extensions for Unix (FreeBSD).
- **Unique Innovations:**
  - **Capability modes** — processes can enter a capability mode where they cannot access global namespaces.
  - **File descriptor capabilities** — all access mediated through file descriptors with reduced rights.
  - **Right-stripping** — capabilities can be downgraded (strip rights) without kernel involvement.
  - **Peer rights** — capabilities can be passed between processes with specific rights.
  - **Google Chrome** — uses Capsicum-inspired sandboxing.
- **Key Technical Decisions:**
  - Implemented as FreeBSD kernel extensions.
  - C API (capsicum.h).
  - Designed as a practical capability system that fits Unix programming model.
  - Uses file descriptors as the capability primitive.
- **Limitations:**
  - Only in FreeBSD (not Linux, not Windows).
  - Requires application modification to use capabilities.
  - Limited adoption outside FreeBSD.
- **Current Status:** Active in FreeBSD. Research continues at Cambridge. Chrome's sandboxing demonstrates practical viability.

### 4.2 CHERI (Capability Hardware Enhanced RISC Instructions)

- **Website:** https://www.cl.cam.ac.uk/research/security/cheri/
- **Status:** Active (University of Cambridge, SRI International; Arm developing Arm CHERI)
- **Architecture:** Hardware capability system — capabilities are first-class hardware objects.
- **Unique Innovations:**
  - **Hardware capabilities** — capabilities are pointers with bounds and permissions enforced by CPU.
  - **Capability registers** — CPU registers hold capabilities instead of plain pointers.
  - **PAC (Pointer Authentication)** — capabilities authenticated by hardware.
  - **Morello** — ARM processor prototype implementing CHERI.
  - **CHERIoT** — CHERI for IoT microcontrollers.
  - **Memory-safe C** — C programs can be made memory-safe with CHERI without rewriting.
  - **Compartmentalization** — hardware-enforced compartments without OS overhead.
- **Key Technical Decisions:**
  - Hardware ISA extensions (MIPS CHERI, ARM Morello, RISC-V CHERI).
  - Capability width: 128-bit or 256-bit.
  - Tag-based memory — every 128-bit word has a 1-bit tag indicating if it's a valid capability.
  - Temporal safety — capabilities can be revoked (monotonic counter checks).
  - Spatial safety — every pointer is a capability with bounds.
- **Limitations:**
  - Hardware changes required — not just software.
  - Morello is research hardware, not mass-produced.
  - Performance overhead (~5-10% from capability checks).
  - Requires recompilation of all software.
  - No production deployment yet.
- **Current Status:** Active research. Arm CHERI in development. CHERIoT for microcontrollers. Major EU and UK research funding.

### 4.3 EROS (Extremely Reliable Operating System)

- **Website:** https://www.eros-os.org
- **Status:** Historical (succeeded by CapROS and Coyotos)
- **Architecture:** Capability-based persistent OS.
- **Unique Innovations:**
  - **Persistent single-level store** — objects survive system restarts (no explicit save).
  - **Capability-only access** — no security holes possible through capability violations.
  - **Read-only data sharing** — memory pages can be shared read-only between processes efficiently.
  - **Deterministic** — no garbage collector, no dynamic allocation in kernel.
  - **Formal design** — designed with formal methods in mind.
- **Key Technical Decisions:**
  - Written in C.
  - 32-bit x86 target.
  - Page-based object storage.
  - Kernel objects: capabilities, pages, nodes.
  - Snapshot-based persistence (copy-on-write).
- **Limitations:**
  - Never completed as production OS.
  - 32-bit only.
  - Small team.
- **Current Status:** Historical. Led to CapROS (maintained fork) and Coyotos (successor, also inactive).

### 4.4 Genode

- **Website:** https://genode.org
- **Status:** Active (Genode Labs, community)
- **Architecture:** Component-based OS framework running on microkernels (NOVA, seL4, Linux, etc.).
- **Unique Innovations:**
  - **OS framework** — not a kernel, but a framework for building component-based OS systems.
  - **Multi-kernel support** — can use NOVA, seL4, Linux, or custom kernels as backend.
  - **Sculpt OS** — reference desktop OS built with Genode framework.
  - **Component model** — all OS services are components with explicit capabilities.
  - **Static component topology** — system configuration defines component graph at build time.
  - **GUI stack** — custom GPU-accelerated graphics stack with Nitpicker window manager.
  - **Secure multi-tenant** — multiple isolated applications with fine-grained access control.
- **Key Technical Decisions:**
  - Written in C++.
  - Custom RPC framework (not IPC — remote procedure calls).
  - Init component creates all other components (like PID 1).
  - Configuration via XML (run files).
  - Base-hw kernel option — minimal custom kernel for Genode.
- **Limitations:**
  - Complex configuration model.
  - Limited application ecosystem.
  - Niche — mainly used for research and specialized embedded systems.
  - Steep learning curve.
- **Current Status:** Active. Commercial products exist (e.g., Siemens industrial systems). Sculpt OS provides desktop experience.

---

## 5. Unikernels

### 5.1 Unikraft

- **Website:** https://unikraft.org
- **Status:** Active (NEC Labs Europe, community)
- **Architecture:** Library OS framework for building unikernels.
- **Unique Innovations:**
  - **Library OS composition** — build custom unikernels by selecting libraries (libc, lwIP, etc.).
  - **KraftKit** — tool for building and running unikernels.
  - **Performance** — sub-10ms boot times, minimal memory footprint.
  - **POSIX compatibility** — many POSIX applications run with no modification.
  - **Multiple hypervisor support** — KVM/QEMU, Xen, Firecracker, solo5.
  - **Linux binary compatibility** — can run unmodified Linux binaries.
  - **App-OS specialization** — remove unneeded OS components for minimal image.
- **Key Technical Decisions:**
  - Written in C with some Rust components.
  - Apache 2.0 license.
  - µKraft library — microkernel core.
  - Musl libc — lightweight C library.
  - lwIP — lightweight TCP/IP stack.
  - Custom memory allocators (mimalloc integration).
- **Limitations:**
  - Debugging unikernels is difficult (no /proc, no ssh).
  - Limited application support (many apps need adaptation).
  - Each application needs its own unikernel image.
  - No multi-process support (single address space).
- **Current Status:** Very active. Most promising unikernel project. Commercial backing (NEC, EU projects).

### 5.2 Nanos

- **Website:** https://nanos.io
- **Status:** Active (Nanos company)
- **Architecture:** Unikernel — runs existing Linux applications as unikernels.
- **Unique Innovations:**
  - **Run existing Linux binaries** — no recompilation needed. ELF binaries run directly.
  - **MirageFS** — custom filesystem optimized for unikernel use.
  - **OPX (Operating System Experience)** — framework for running unmodified ELF binaries.
  - **Cloud-first** — designed for cloud/container workloads.
- **Key Technical Decisions:**
  - Written in C.
  - Apache 2.0 license.
  - Uses KVM/QEMU, VMware, AWS, GCP, Azure.
  - Runs on existing cloud infrastructure.
  - Single address space, single process.
- **Limitations:**
  - Not all Linux syscalls supported.
  - Debugging harder than containers.
  - Limited networking (no iptables, no complex networking setups).
- **Current Status:** Active. Commercial deployment in cloud environments.

### 5.3 IncludeOS

- **Website:** https://includeos.org
- **Status:** Mature (IncludeOS was acquired by Unikraft; code available but development merged)
- **Architecture:** C++ unikernel framework.
- **Unique Innovations:**
  - **C++ unikernel** — write unikernels in modern C++.
  - **Service concept** — applications are "services" running in a single address space.
  - **Solo5** — uses solo5 tender for hypervisor interface.
  - **Static IP configuration** — networking configured at build time.
- **Key Technical Decisions:**
  - Written in C++.
  - BSD license.
  - Bare-metal and hypervisor modes.
  - Integration with platform services (AWS, GCP, OpenStack).
- **Limitations:**
  - Development merged into Unikraft.
  - C++ template-heavy design can be complex.
- **Current Status:** Merged into Unikraft. Historical importance as early unikernel framework.

### 5.4 MirageOS

- **Website:** https://mirage.io
- **Status:** Active (Research group at Cambridge/Edinburgh; independently maintained)
- **Architecture:** Unikernel written in OCaml. Everything compiled into single binary.
- **Unique Innovations:**
  - **OCaml-native** — all code (kernel, drivers, application) in OCaml.
  - **Type-safe OS** — OCaml's type system catches many OS bugs at compile time.
  - **Functor-based architecture** — OS components are OCaml functors that can be combined.
  - **Protocol libraries** — reusable TCP/IP, TLS, DNS libraries written in OCaml.
  - **Xen/KVM support** — runs as Xen guest or on KVM.
  - **Trusted infrastructure** — used for DNS servers (DNSSEC), TLS termination, VPNs.
- **Key Technical Decisions:**
  - Written entirely in OCaml.
  - Custom build system (mirage configure).
  - No C code (except minimal boot).
  - Solo5/Mirage-tcpip for networking.
  - Block devices as OCaml libraries.
- **Limitations:**
  - Requires OCaml knowledge.
  - Limited application ecosystem (no POSIX compatibility).
  - GC pauses can affect latency-critical workloads.
  - Small community.
- **Current Status:** Active. Production use for DNS, VPN, and TLS infrastructure.

### 5.5 OSv

- **Website:** https://osv.io
- **Status:** Mature (Cloudius Systems, now part of ScyllaDB)
- **Architecture:** Unikernel designed for Java/JVM and cloud workloads.
- **Unique Innovations:**
  - **JVM-native unikernel** — designed specifically for running JVM applications.
  - **Linux binary compatibility** — runs many Linux applications.
  - **Single address space** — no context switching overhead.
  - **OpenJDK optimizations** — patched OpenJDK for better performance on OSv.
- **Key Technical Decisions:**
  - Written in C++ with some C.
  - BSD license.
  - Uses KVM, Xen, VMware.
  - Custom C library (musl-based).
  - Custom JVM integration.
- **Limitations:**
  - Focused on JVM workloads (less useful for other languages).
  - Single address space (no process isolation).
  - Debugging challenges.
- **Current Status:** Maintained by ScyllaDB. Used in cloud environments for Java microservices.

### 5.6 Rumprun

- **Status:** Inactive (superseded by unikernel ecosystem)
- **Architecture:** Unikernel based on NetBSD Rump Kernels.
- **Unique Innovations:**
  - **Rump Kernels** — run NetBSD kernel components as libraries.
  - **Any language** — can embed rump kernel in any language runtime.
- **Key Technical Decisions:**
  - Based on NetBSD.
  - Uses rump kernel architecture.
- **Limitations:**
  - Inactive development.
- **Current Status:** Historical. Influenced unikernel thinking.

---

## 6. AI/ML Native Operating Systems

### 6.1 RT-Migrate / AI-OS Research

- **Status:** Academic research (various universities)
- **Architecture:** OS extensions for AI workload management.
- **Key Research Areas:**
  - **GPU scheduling** — ML-driven GPU time-sharing (NVIDIA MPS, MIG).
  - **Memory management** — AI-predicted memory access patterns for prefetching.
  - **Interrupt handling** — ML-predicted interrupt affinity.

### 6.2 Brainfuck OS / Neurokernel Concepts

- **Status:** Experimental/conceptual
- **Architecture:** Neuromorphic-inspired OS designs.
- **Key Research Directions:**
  - **Neuromorphic hardware support** — OS for Intel Loihi, IBM TrueNorth, SpiNNaker.
  - **Event-driven scheduling** — scheduling for spiking neural networks.
  - **In-memory computing** — OS support for processing-in-memory architectures.

### 6.3 Intel's Neuromorphic OS Efforts

- **Status:** Research (Intel Labs, Loihi chip)
- **Architecture:** OS for neuromorphic computing hardware.
- **Key Innovations:**
  - **Lava framework** — software framework for neuromorphic computing.
  - **Event-driven execution** — neural network execution model.
  - **Spiking neural networks** — hardware-accelerated SNN execution.

### 6.4 NVIDIA CUDA/OS Integration

- **Status:** Active (NVIDIA)
- **Architecture:** GPU-native OS extensions.
- **Key Innovations:**
  - **CUDA Unified Memory** — OS-level unified memory management between CPU and GPU.
  - **GPU scheduling** — time-sharing GPU across processes.
  - **MIG (Multi-Instance GPU)** — hardware partitioning.
  - **CUDA Graphs** — kernel launch optimization.
  - **GPUDirect** — GPU-to-GPU and GPU-to-storage direct access.

### 6.5 Cerebras / Graphcore OS Concepts

- **Status:** Commercial (Cerebras WSE, Graphcore IPU)
- **Architecture:** Wafer-scale / Intelligence Processing Unit OS.
- **Key Innovations:**
  - **Wafer-scale engine** — entire wafer as single chip (Cerebras).
  - **IPU OS** — Graphcore's software stack for intelligence processing.
  - **BSP (Bulk Synchronous Parallel)** — execution model for AI workloads.
  - **Memory hierarchy** — SRAM on-chip, HBM off-chip management.

### 6.6 Academic: Koala, Helios, Parrot

#### Koala
- **Status:** Research (various)
- **Architecture:** OS for accelerator-rich environments.
- **Key Ideas:**
  - **Unified programming model** — abstract away CPU/GPU/FPGA differences.
  - **Data-centric scheduling** — schedule based on data movement, not threads.

#### Helios
- **Status:** Research (Microsoft Research)
- **Architecture:** Heterogeneous OS for many-core systems.
- **Key Ideas:**
  - **HeliOS** — structured concurrency for heterogeneous cores.
  - **Task management** — OS manages tasks across CPU, GPU, DSP.
  - **Predictable performance** — latency-aware scheduling.

### 6.7 AI-Driven Resource Management

- **Status:** Active research area
- **Key Research:**
  - **DeepRM** — deep reinforcement learning for resource management (Microsoft Research).
  - **Optimus** — ML-based autoscaling for cloud services.
  - **Firm** — ML-based memory management (prefetching, eviction).
  - **COCO** — context-aware scheduling using ML.
  - **ALFS** — adaptive load balancing with ML.

### 6.8 Secure AI Execution: Confidential Computing OS

- **Status:** Active (Intel SGX, AMD SEV, ARM CCA)
- **Architecture:** Hardware-enforced confidential computing for AI workloads.
- **Key Innovations:**
  - **Intel SGX** — encrypted enclaves for AI model protection.
  - **AMD SEV** — encrypted VM memory for AI workloads.
  - **ARM CCA** — Realm management for confidential AI.
  - **Flamingo** — secure ML inference using TEEs.
  - **Iron** — verified execution of ML models.

### 6.9 Federated Learning OS Support

- **Status:** Active research
- **Architecture:** OS-level support for federated learning.
- **Key Research:**
  - **FedML** — framework for federated learning.
  - **FATE** — federated AI technology ecosystem (WeBank).
  - **OS-level aggregation** — kernel support for secure model aggregation.

---

## Cross-Cutting Analysis

### Architecture Philosophy Spectrum

```
Microkernel ←→ Monolithic ←→ Exokernel ←→ Library OS
    |              |              |              |
  seL4          Linux         Nemesis      Unikraft
  L4            FreeBSD       ExOS          MirageOS
  MINIX 3       SerenityOS    Nemesis       OSv
  QNX           ToaruOS
  Zircon        xv6
  Redox         TempleOS
```

### Capability-Based vs. DAC vs. MAC

| System | Capability | DAC | MAC | Notes |
|--------|-----------|-----|-----|-------|
| seL4 | ✓ | - | ✓ (info flow) | Formal verification |
| CHERI | ✓ (HW) | - | - | Hardware capabilities |
| Capsicum | ✓ | - | - | File descriptor caps |
| EROS | ✓ | - | - | Persistent caps |
| Genode | ✓ | - | - | Component caps |
| QNX | partial | ✓ | - | IPC-based access |
| Plan 9 | ✓ (file) | ✓ | - | Everything-is-file caps |

### Memory Safety Approaches

| System | Memory Safety | Approach |
|--------|--------------|----------|
| seL4 | ✓ (verified) | Formal proof (Isabelle/HOL) |
| Redox | ✓ | Rust borrow checker |
| Theseus | ✓ | Rust intralingual design |
| CHERI | ✓ (HW) | Hardware capability bounds |
| Capsicum | partial | Kernel enforcement |
| MINIX 3 | partial | Process isolation + restart |
| Genode | partial | Component isolation |

### Performance Characteristics

| System | Boot Time | Memory Footprint | IPC Latency |
|--------|-----------|-----------------|-------------|
| seL4 | ~10ms | ~50KB | ~1µs |
| QNX | <100ms | ~100KB | ~1µs |
| Zephyr | <1ms | ~2KB | N/A (embedded) |
| Unikraft | <10ms | ~2MB | N/A (single process) |
| xv6 | ~1s | ~1MB | ~10µs |
| MINIX 3 | ~1s | ~1MB | ~5µs |
| Managarm | ~500ms | ~500KB | <1µs (async) |

### Maturity vs. Innovation Matrix

| Level | Projects |
|-------|----------|
| Production (billions) | QNX, Zephyr |
| Production (millions) | OKL4 (via Qualcomm) |
| Production (niche) | seL4 (defense/automotive), Genode (industrial) |
| Research + community | Redox, HelenOS, Managarm, Sortix |
| Academic only | xv6, JOS, OS/161, Theseus, rCore |
| Legacy/Dead | Hurd, MINIX 3, EROS, Codezero, KeyKOS |
| Experimental | Ardaku, Kotonaru, Karvi |

### Language Distribution

| Language | Projects |
|----------|----------|
| C | seL4, QNX, MINIX 3, L4 family, EROS, Capsicum, xv6, OS/161, Hurd, Plan 9, Zephyr |
| C++ | NOVA, HelenOS, Managarm, Sortix, SerenityOS, ToaruOS, Genode, OSv |
| Rust | Redox, Theseus, rCore, Robigalia, Ardaku, Kotonaru |
| OCaml | MirageOS |
| Assembly | Original L4, early KeyKOS |
| Custom (HolyC) | TempleOS |
| Limbo | Inferno |

---

## Key Takeaways for OS Design

1. **Formal verification is practical** — seL4 proves it; CHERI extends it to hardware.
2. **Capability-based security is the future** — seL4, CHERI, Capsicum all converge on capabilities.
3. **Microkernel performance gap has closed** — modern L4-family microkernels match monolithic performance for most workloads.
4. **Rust is the right language for kernels** — memory safety without GC overhead; Theseus proves intralingual design.
5. **Unikernels solve cloud performance** — Unikraft and Nanos demonstrate sub-10ms boot and minimal footprint.
6. **Everything-is-file (Plan 9) was ahead of its time** — Linux namespaces, FUSE, and 9P in WSL2 prove it.
7. **Self-healing (MINIX 3) is underexplored** — driver restart without reboot is valuable for reliability.
8. **AI-native OS is still nascent** — no production AI-native OS exists; research focuses on scheduling and memory management.
9. **Hardware-software co-design wins** — CHERI (capabilities in hardware), ARM TrustZone, Intel SGX show hardware enables new OS abstractions.
10. **Teaching OSes matter** — xv6, OS/161, JOS, rCore train the next generation of OS developers.

---

*This survey covers 50+ projects across 6 categories. For project-specific deep dives, see individual research notes in the /research/ directory.*
