# ANKH Kernel Completion Plan

## TL;DR

> **Quick Summary**: Complete ANKH Kernel boot functionality by fixing the bootloader/entry issue, then verify kernel runs in QEMU with full syscall and user mode execution.
> 
> **Deliverables**:
> - Bootable kernel that runs in QEMU (WORKING via manual rebuild)
> - Fixed source code with correct PVH entry
> - Automated build script
> - Verified shell boot
> 
> **Estimated Effort**: Short
> **Parallel Execution**: NO - sequential (simple fixes)
> **Critical Path**: Fix source → Build script → Verify

---

## Current Status (UPDATED)

### What's Working
- QEMU installed and functional: `C:/Program Files/QEMU/qemu-system-x86_64.exe`
- Kernel compiles: `target/x86_64-unknown-none/release/ankh` (~729KB)
- PVH boot works: `ankh_rebuilt.bin` loads in QEMU without errors
- Shell implemented with commands: help, echo, mem, ps, ls, cat, cd, mkdir, etc.

### Blocker Remaining
1. **PVH entry hardcoded**: `src/main.rs` has entry=0x100000 but actual is 0x10162c
2. **No automated build**: Need script to create bootable kernel automatically

---

## Work Objectives

### Core Objective
Fix the PVH boot issue at build level and verify user mode execution works in QEMU.

### Concrete Deliverables
- [x] Bootable kernel in QEMU (manual rebuild works)
- [ ] Fixed PVH note in source code
- [ ] Automated build script
- [ ] Verified shell boot
- [ ] User mode execution verified

### Must Have
- Kernel boots to shell prompt in QEMU
- Shell commands functional
- Clean build process (one command → bootable kernel)


### Must NOT Have
- Manual kernel reconstruction required after each build
- Kernel panics on boot

---

## Verification Strategy

### Test Infrastructure
- **QEMU**: `C:/Program Files/QEMU/qemu-system-x86_64.exe`
- **Test command**: `qemu-system-x86_64 -kernel ankh.bin -nographic -serial stdio`
- **Expected**: Boot messages, shell prompt, commands work

### QA Scenarios
1. **Clean Build Boot**: Build kernel → Run script → Boot in QEMU → Shell appears
2. **Shell Commands**: After boot, type `help` → Command list displayed
3. **Memory Info**: Type `mem` → Memory statistics displayed

---

## TODOs


- [ ] 1. Fix PVH note entry in source code

  **What to do**:
  - Update `src/main.rs` PVH_NOTE to use correct entry point
  - Solution: Use linker script or post-build script
  - Rebuild and verify kernel compiles

  **References**:
  - `src/main.rs:17` - Current hardcoded entry (0x100000)
  - Current actual entry: 0x10162c

  **QA Scenarios**:
  - [ ] Build kernel → Check PVH entry matches ELF entry

- [ ] 2. Create automated build script

  **What to do**:
  - Create `build.sh` / `build.bat` that:
    1. Runs `cargo build --release`
    2. Extracts entry point from ELF
    3. Creates proper PVH kernel
    4. Outputs `ankh.bin`

  **References**:
  - `target/x86_64-unknown-none/release/ankh` - Kernel binary
  - `rebuild_ankh_elf.py` - Current manual process

  **QA Scenarios**:
  - [ ] Run build script → `ankh.bin` exists and boots in QEMU

- [ ] 3. Test QEMU boot

  **What to do**:
  - Run QEMU with bootable kernel
  - Verify boot messages appear
  - Verify shell prompt appears

  **QA Scenarios**:
  - [ ] QEMU starts without PVH error
  - [ ] Boot messages appear
  - [ ] Shell prompt visible

- [ ] 4. Verify shell functional

  **What to do**:
  - Test commands: help, mem, ps, ls, echo, cat
  - Verify output is correct

  **QA Scenarios**:
  - [ ] `help` → Command list displayed
  - [ ] `mem` → Memory info displayed
  - [ ] `ls` → File listing works

- [ ] 5. Verify user mode execution

  **What to do**:
  - Test syscalls work (via shell commands)
  - Verify userspace programs can run

---

## Technical Details

### The Problem
```rust
// src/main.rs line 17
// This is WRONG - actual entry is 0x10162c
0x00, 0x00, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, // entry = 0x100000
```

### Solution Options
1. **Linker script**: Place correct entry in PVH note at link time
2. **Post-build script**: Modify note after build (current manual workaround)
3. **Build.rs**: Modify ELF in build script


Recommended: Option 2 (post-build script) as it's simplest and already proven to work.

---

## Success Criteria

- [x] QEMU installed and accessible
- [x] Kernel compiles successfully
- [x] Manual PVH rebuild works (ankh_rebuilt.bin)
- [ ] Source code has correct PVH entry
- [ ] Build script produces bootable kernel automatically
- [ ] Shell boots and commands work in QEMU
- [ ] User mode verified working

## TL;DR

> **Quick Summary**: Complete ANKH Kernel boot functionality by fixing the bootloader/entry issue, then verify kernel runs in QEMU with full syscall and user mode execution working.
> 
> **Deliverables**:
> - Bootable kernel ISO/image that runs in QEMU
> - Working syscall interface (fork, execve, read, write, etc.)
> - Verified user mode execution
> - Shell prompt in QEMU
> 
> **Estimated Effort**: Medium
> **Parallel Execution**: YES - 3 waves
> **Critical Path**: Wave 1 (boot fixes) → Wave 2 (QEMU testing) → Wave 3 (verification)

---

## Context

### Original Request
Build a production-grade, AI-native, capability-secure, deterministic microkernel written in Rust no_std for x86_64 with full OS features including working user mode execution.

### Current State (From Exploration)
- **Kernel compiles**: ~730KB binary at `target/x86_64-unknown-none/release/ankh`
- **Entry point**: `kernel_main` at `0x101657`
- **Architecture**: Complete x86_64 microkernel with 17 subsystems
  - Process management (256 max processes)
  - Round-robin scheduler
  - Virtual memory (PML4[256] for user space)
  - VFS with RAMFS
  - ELF64 loader
  - Capability-based security
  - ~50+ syscalls (Linux-compatible numbers)
  - User mode via iretq/sysretq

### Blocker Identified
- **Windows limitation**: MinGW is 32-bit only - cannot compile 64-bit assembly
- **QEMU not installed**: Need to install QEMU to test kernel boot
- **No ISO tools**: Need tools to create bootable images on Windows
- **Note**: entry.S exists at `src/arch/boot/entry.S` with PVH ELF + Multiboot2 code
- **Windows limitation**: MinGW is 32-bit only - cannot compile 64-bit assembly
- **QEMU -kernel limitation**: Starts in 32-bit protected mode, not 64-bit long mode
- **No ISO tools**: Missing tools to create bootable images on Windows
- **No assembly entry stub**: `src/arch/boot/entry.S` not compiled

### Research Findings
- **Limine bootloader**: Best modern solution - handles long mode automatically
- **PVH ELF**: Requires specific .note section at low file offset
- **Solution**: Use Limine or create proper multiboot2 ISO with Linux boot protocol

---

## Work Objectives

### Core Objective
Create a bootable ANKH kernel that runs in QEMU with working syscalls and user mode execution.

### Concrete Deliverables
- [ ] Bootable kernel image (ISO or floppy) that loads in QEMU
- [ ] Kernel boots to shell prompt in QEMU
- [ ] Syscalls functional (test via shell commands)
- [ ] User mode execution works (exec command in shell)
- [ ] All subsystems initialize without panic

### Definition of Done
- [ ] `qemu-system-x86_64 -cdrom ankh.iso -m 256M` boots to shell
- [ ] Shell responds to basic commands
- [ ] `exec` command loads and runs user program
- [ ] No kernel panics during boot

### Must Have
- Working bootloader integration
- Kernel entry point in long mode (64-bit)
- All kernel subsystems initialize
- Basic I/O (VGA/keyboard) functional

### Must NOT Have
- Linux emulation or POSIX clone
- Dependency on 64-bit assembler on Windows
- Broken boot chain

---

## Verification Strategy

### Test Decision
- **Infrastructure exists**: NO (bare-metal kernel)
- **Automated tests**: None (manual QEMU testing)
- **Framework**: N/A

### QA Policy
Every task includes QEMU-based verification. The executing agent will:
- Launch QEMU with appropriate flags
- Verify kernel boots (or capture boot failure logs)
- Test shell functionality
- Verify syscall execution

---

## Execution Strategy

### Parallel Execution Waves

```
Wave 0 (Prerequisites):
└── Task 0: Install QEMU for Windows

Wave 1 (Foundation - Boot Fixes):
Wave 1 (Foundation - Boot Fixes):
├── Task 1: Research and select best bootloader solution
├── Task 2: Create assembly entry stub (or use Limine)
├── Task 3: Fix kernel build for proper boot
├── Task 4: Create bootable ISO image
└── Task 5: Test boot in QEMU

Wave 2 (Kernel Verification):
├── Task 6: Verify all subsystems initialize
├── Task 7: Test basic I/O (VGA display)
├── Task 8: Test keyboard input
├── Task 9: Verify syscall handler works
└── Task 10: Test shell functionality

Wave 3 (User Mode & Polish):
├── Task 11: Test user mode execution
├── Task 12: Test execve/ELF loading
├── Task 13: Verify fork functionality
├── Task 14: Test file operations (VFS/RAMFS)
└── Task 15: Final integration testing
```

### Dependency Matrix
- **1-5**: — (all can start)
- **6-10**: 5 (depend on boot working)
- **11-15**: 10 (depend on basic functionality)

### Agent Dispatch Summary
- **Wave 1**: 5 tasks → `unspecified-high` (boot expertise needed)
- **Wave 2**: 5 tasks → `unspecified-high` (kernel debugging)
- **Wave 3**: 5 tasks → `unspecified-high` (full verification)

---

- [ ] 0. Install QEMU for Windows

  **What to do**:
  - Install QEMU on Windows system
  - Verify qemu-system-x86_64 is accessible
  - This is a prerequisite for all verification tasks (Tasks 5-15)

  **Must NOT do**:
  - Skip this step and try to proceed without QEMU

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
    - Reason: System setup prerequisite
  - **Skills**: [`system`, `devops`]
    - `system`: Environment setup
    - `devops`: Tool installation

  **Parallelization**:
  - **Can Run In Parallel**: YES (with Task 1)
  - **Parallel Group**: Wave 0 (Prerequisites)
  - **Blocks**: Tasks 5-15 (all QEMU testing)
  - **Blocked By**: None

  **References**:
  - QEMU Windows download: https://www.qemu.org/download/#windows
  - Winget: `winget install QEMU.QEMU`

  **Acceptance Criteria**:
  - [ ] qemu-system-x86_64 --version works
  - [ ] QEMU launches without errors

  **QA Scenarios**:
  ```
  Scenario: Verify QEMU installed
    Tool: Bash
    Preconditions: None
    Steps:
      1. Install QEMU via winget or download
      2. Run qemu-system-x86_64 --version
      3. Verify output shows version
    Expected Result: QEMU version displayed
    Evidence: .sisyphus/evidence/qemu-install.log
  ```

- [ ] 1. Research and Select Best Bootloader Solution

  **What to do**:
  - **IMPORTANT**: entry.S EXISTS at `src/arch/boot/entry.S` with PVH ELF + Multiboot2 code
  - Evaluate if existing entry.S works vs needs fixes
  - Evaluate Limine vs multiboot2 vs custom assembly approaches
  - Check compatibility with Windows build environment
  - Document recommended approach with rationale
  - Create implementation plan for selected solution

  **Must NOT do**:
  - Modify kernel source code unnecessarily
  - Add external dependencies without justification

  **Recommended Agent Profile**:

- [ ] 1. Research and Select Best Bootloader Solution

  **What to do**:
  - **IMPORTANT**: entry.S EXISTS at `src/arch/boot/entry.S` with PVH ELF + Multiboot2 code
  - Evaluate if existing entry.S works vs needs fixes
  - Evaluate Limine vs multiboot2 vs custom assembly approaches
  - Check compatibility with Windows build environment
  - Document recommended approach with rationale
  - Create implementation plan for selected solution

  **Must NOT do**:
  - Modify kernel source code unnecessarily
  - Add external dependencies without justification

- [ ] 1. Research and Select Best Bootloader Solution

> Implementation + Test = ONE Task. Every task MUST have: Recommended Agent Profile + Parallelization info + QA Scenarios.

- [ ] 1. Research and Select Best Bootloader Solution

  **What to do**:
  - **IMPORTANT**: entry.S EXISTS at `src/arch/boot/entry.S` with PVH ELF + Multiboot2 code
  - Evaluate if existing entry.S works vs needs fixes
  - Evaluate Limine vs multiboot2 vs custom assembly approaches

  **What to do**:
  - Evaluate Limine vs multiboot2 vs custom assembly approaches
  - Check compatibility with Windows build environment
  - Document recommended approach with rationale
  - Create implementation plan for selected solution

  **Must NOT do**:
  - Modify kernel source code unnecessarily
  - Add external dependencies without justification

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
    - Reason: Research task requiring evaluation of multiple approaches
  - **Skills**: [`research`, `architecture`]
    - `research`: Need to evaluate multiple bootloader options
    - `architecture`: Need to understand boot chain implications

  **Parallelization**:
  - **Can Run In Parallel**: YES
  - **Parallel Group**: Wave 1 (with Tasks 0, 2-5)
  - **Blocks**: Tasks 2-5
  - **Blocked By**: Task 0 (QEMU needed)
  - **Can Run In Parallel**: YES
  - **Parallel Group**: Wave 1 (with Tasks 2-5)
  - **Blocks**: Tasks 2-5
  - **Blocked By**: None

  **References**:
  - `linker.ld` - Current linker script with PVH note section
  - `src/main.rs` - Kernel entry point
  - QEMU documentation for -cdrom vs -kernel

  **Acceptance Criteria**:
  - [ ] Document with 2-3 viable bootloader options
  - [ ] Recommendation with pros/cons of each
  - [ ] Implementation plan for selected approach

  **QA Scenarios**:
  ```
  Scenario: Document bootloader options
    Tool: Bash (research via websearch/codesearch)
    Steps:
      1. Search for "Limine bootloader QEMU" - latest status
      2. Search for "multiboot2 QEMU x86_64 long mode"
      3. Search for "x86_64 bare metal kernel entry point"
    Expected Result: Clear recommendation document
    Evidence: .sisyphus/evidence/bootloader-research.md
  ```

- [ ] 2. Create Assembly Entry Stub or Integrate Limine

  **What to do**:
  - Based on Task 1 decision:
    - Option A: Create minimal 64-bit assembly entry.S (needs cross-compiler)
    - Option B: Integrate Limine bootloader files
    - Option C: Use existing multiboot infrastructure
  - Ensure kernel enters in proper CPU mode (long mode / IA-32e)
  - Set up minimal page tables if needed
  - Jump to kernel_main

  **Must NOT do**:
  - Break existing kernel code
  - Remove working subsystems

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
    - Reason: Low-level boot code requiring x86_64 knowledge
  - **Skills**: [`architecture`, `low-level`]
    - `architecture`: Understand boot flow
    - `low-level`: Assembly/boot code experience

  **Parallelization**:
  - **Can Run In Parallel**: YES
  - **Parallel Group**: Wave 1 (with Tasks 1, 3-5)
  - **Blocks**: Task 5
  - **Blocked By**: Task 1

  **References**:
  - `src/main.rs` - kernel_main entry
  - `linker.ld` - Kernel layout
  - `src/arch/boot.rs` - Existing boot code

  **Acceptance Criteria**:
  - [ ] Entry mechanism in place
  - [ ] Can be compiled (or alternative bootloader integrated)
  - [ ] Documentation of boot flow

  **QA Scenarios**:
  ```
  Scenario: Verify entry stub compiles or bootloader integrated
    Tool: Bash
    Preconditions: Task 1 complete with decision
    Steps:
      1. If assembly: Try to compile with available tools
      2. If Limine: Copy limine.sys to build directory
    Expected Result: Build succeeds or clear error
    Evidence: .sisyphus/evidence/entry-stub-build.log
  ```

- [ ] 3. Fix Kernel Build for Proper Boot

  **What to do**:
  - Ensure linker.ld produces correct layout
  - Verify .note section at proper offset
  - Check entry point address matches kernel_main
  - Ensure no relocations needed at runtime
  - Set correct base addresses

  **Must NOT do**:
  - Break existing functionality
  - Change syscall interfaces

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
    - Reason: Linker and build system configuration
  - **Skills**: [`build`, `low-level`]
    - `build`: Cargo/build system expertise
    - `low-level`: Linker scripts, memory layout

  **Parallelization**:
  - **Can Run In Parallel**: YES
  - **Parallel Group**: Wave 1 (with Tasks 1-2, 4-5)
  - **Blocks**: Task 5
  - **Blocked By**: None

  **References**:
  - `linker.ld` - Current linker script
  - `Cargo.toml` - Build configuration
  - `build.rs` - Build script

  **Acceptance Criteria**:
  - [ ] `cargo build --target x86_64-unknown-none --release` succeeds
  - [ ] Binary has correct entry point
  - [ ] .note section at low offset

  **QA Scenarios**:
  ```
  Scenario: Verify kernel builds correctly
    Tool: Bash
    Preconditions: None
    Steps:
      1. cd E:\kerneltest1
      2. cargo build --target x86_64-unknown-none --release 2>&1
      3. Check binary size and entry point
    Expected Result: Build succeeds, binary ~700KB
    Evidence: .sisyphus/evidence/kernel-build.log
  ```

- [ ] 4. Create Bootable ISO Image

  **What to do**:
  - Create bootable image (ISO or floppy) containing:
    - Bootloader (from Task 2)
    - Kernel binary
    - Any required config files
  - Ensure proper boot sector/boot protocol
  - Make image bootable in QEMU

  **Must NOT do**:
  - Include unnecessary files
  - Create invalid ISO structure

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
    - Reason: Boot image creation requiring system knowledge
  - **Skills**: [`build`, `system`]
    - `build`: Build and packaging
    - `system`: OS/boot internals

  **Parallelization**:
  - **Can Run In Parallel**: YES
  - **Parallel Group**: Wave 1 (with Tasks 1-3, 5)
  - **Blocks**: Task 5
  - **Blocked By**: Tasks 2-3

  **References**:
  - `limine.cfg` - Existing Limine config
  - `make_floppy.py` - Existing floppy creator
  - QEMU boot documentation

  **Acceptance Criteria**:
  - [ ] Bootable image file exists
  - [ ] Valid ISO9660 or FAT filesystem
  - [ ] Contains kernel and bootloader

  **QA Scenarios**:
  ```
  Scenario: Verify ISO created
    Tool: Bash
    Preconditions: Tasks 2-3 complete
    Steps:
      1. Create ISO with appropriate tools
      2. Verify file exists and has content
      3. Check ISO header if possible
    Expected Result: Valid bootable image
    Evidence: .sisyphus/evidence/ankh.iso
  ```

- [ ] 5. Test Boot in QEMU

  **What to do**:
  - Launch QEMU with bootable image
  - Capture boot output
  - Verify kernel starts (sees kernel_main called)
  - Identify any boot failures
  - Debug and iterate if needed

  **Must NOT do**:
  - Leave QEMU hanging indefinitely
  - Ignore boot errors

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
    - Reason: Testing and debugging boot issues
  - **Skills**: [`debugging`, `system`]
    - `debugging`: Kernel boot debugging
    - `system`: QEMU and VM testing

  **Parallelization**:
  - **Can Run In Parallel**: NO
  - **Parallel Group**: Wave 1 (last task)
  - **Blocks**: Tasks 6-15
  - **Blocked By**: Tasks 1-4

  **References**:
  - QEMU documentation
  - Kernel boot output format

  **Acceptance Criteria**:
  - [ ] QEMU starts with image
  - [ ] Kernel begins execution
  - [ ] Can see boot output (serial or VGA)
  - [ ] No immediate kernel panic

  **QA Scenarios**:
  ```
  Scenario: Boot kernel in QEMU
    Tool: interactive_bash (QEMU with serial output)
    Preconditions: Task 4 complete with bootable image
    Steps:
      1. qemu-system-x86_64 -cdrom ankh.iso -m 256M -nographic -serial stdio
      2. Wait 10 seconds for boot
      3. Capture output
      4. Check for kernel panics or errors
    Expected Result: Kernel boots (may not reach shell yet)
    Failure Indicators: "Kernel panic", "Triple fault", hang
    Evidence: .sisyphus/evidence/qemu-boot.log
  ```

- [ ] 6. Verify All Subsystems Initialize

  **What to do**:
  - Boot kernel and verify each subsystem initializes:
    - GDT, IDT
    - Memory manager
    - Paging
    - VFS/RAMFS
    - Process manager
    - Scheduler
    - Syscall handler
    - APIC/PIT
    - VGA
    - Keyboard
  - Check for initialization failures

  **Must NOT do**:
  - Skip any major subsystem

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
    - Reason: Kernel debugging and verification
  - **Skills**: [`debugging`, `low-level`]
    - `debugging`: Trace initialization issues
    - `low-level`: Kernel internals

  **Parallelization**:
  - **Can Run In Parallel**: NO
  - **Parallel Group**: Wave 2
  - **Blocks**: Tasks 7-10
  - **Blocked By**: Task 5

  **References**:
  - `src/main.rs` - Initialization order
  - `src/kernel/mod.rs` - Subsystem list
  - Boot logs from Task 5

  **Acceptance Criteria**:
  - [ ] All major subsystems report initialization
  - [ ] No failed init messages
  - [ ] Kernel heap available

  **QA Scenarios**:
  ```
  Scenario: Verify subsystem initialization
    Tool: interactive_bash (QEMU)
    Preconditions: Task 5 boot works
    Steps:
      1. Boot kernel with serial output
      2. Look for init messages from each subsystem
      3. Check for errors
    Expected Result: All subsystems initialize
    Evidence: .sisyphus/evidence/subsystem-init.log
  ```

- [ ] 7. Test Basic I/O (VGA Display)

  **What to do**:
  - Verify VGA text mode works
  - Check can write to screen
  - Test character display
  - Verify text mode configuration (80x25)

  **Must NOT do**:
  - Break VGA state

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
    - Reason: Hardware I/O testing
  - **Skills**: [`low-level`, `testing`]
    - `low-level`: VGA hardware
    - `testing`: Verify output

  **Parallelization**:
  - **Can Run In Parallel**: YES
  - **Parallel Group**: Wave 2 (with Tasks 6, 8-10)
  - **Blocks**: None yet
  - **Blocked By**: Task 6

  **References**:
  - `src/arch/vga.rs` - VGA implementation

  **Acceptance Criteria**:
  - [ ] Can write characters to VGA
  - [ ] Display shows expected output
  - [ ] Correct text mode (80x25)

  **QA Scenarios**:
  ```
  Scenario: Test VGA output
    Tool: interactive_bash (QEMU with VGA)
    Preconditions: Task 5-6 complete
    Steps:
      1. Boot kernel
      2. Take screenshot or observe VGA
      3. Verify text visible
    Expected Result: VGA shows boot messages
    Evidence: .sisyphus/evidence/vga-output.png
  ```

- [ ] 8. Test Keyboard Input

  **What to do**:
  - Verify PS/2 keyboard works
  - Test key press detection
  - Test keyboard interrupt handler
  - Verify keyboard input reaches shell

  **Must NOT do**:
  - Break interrupt handling

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
    - Reason: Hardware I/O testing
  - **Skills**: [`low-level`, `testing`]
    - `low-level`: Keyboard hardware
    - `testing`: Input verification

  **Parallelization**:
  - **Can Run In Parallel**: YES
  - **Parallel Group**: Wave 2 (with Tasks 6-7, 9-10)
  - **Blocks**: Task 10 (shell needs keyboard)
  - **Blocked By**: Task 6

  **References**:
  - `src/arch/keyboard.rs` - Keyboard driver
  - `src/arch/isr.rs` - Interrupt handlers

  **Acceptance Criteria**:
  - [ ] Keyboard interrupts enabled
  - [ ] Key presses detected
  - [ ] Input reaches application

  **QA Scenarios**:
  ```
  Scenario: Test keyboard input
    Tool: interactive_bash (QEMU with keyboard)
    Preconditions: Task 6 complete
    Steps:
      1. Boot to shell
      2. Type characters
      3. Verify echo works
    Expected Result: Keyboard input works
    Evidence: .sisyphus/evidence/keyboard-test.log
  ```

- [ ] 9. Verify Syscall Handler Works

  **What to do**:
  - Test syscall instruction works
  - Verify syscall numbers dispatch correctly
  - Test simple syscall (getpid)
  - Test read/write syscalls

  **Must NOT do**:
  - Break user mode transition

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
    - Reason: Kernel syscall verification
  - **Skills**: [`low-level`, `testing`]
    - `low-level`: MSR and syscall mechanics
    - `testing`: Verify syscalls

  **Parallelization**:
  - **Can Run In Parallel**: YES
  - **Parallel Group**: Wave 2 (with Tasks 6-8, 10)
  - **Blocks**: Task 10 (shell needs syscalls)
  - **Blocked By**: Task 6

  **References**:
  - `src/kernel/syscall.rs` - Syscall implementation
  - `src/arch/context.rs` - Syscall entry

  **Acceptance Criteria**:
  - [ ] Syscall instruction works
  - [ ] Handler dispatches correctly
  - [ ] Return values correct

  **QA Scenarios**:
  ```
  Scenario: Test syscall functionality
    Tool: interactive_bash (via shell)
    Preconditions: Task 6 complete
    Steps:
      1. In shell, run commands that use syscalls
      2. Check getpid returns valid PID
      3. Check write to stdout works
    Expected Result: Syscalls work correctly
    Evidence: .sisyphus/evidence/syscall-test.log
  ```

- [ ] 10. Test Shell Functionality

  **What to do**:
  - Verify shell starts after boot
  - Test basic shell commands
  - Test command parsing
  - Test output display
  - Test shell prompt

  **Must NOT do**:
  - Break existing shell code

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
    - Reason: Integration testing
  - **Skills**: [`testing`, `integration`]
    - `testing`: Shell verification
    - `integration`: Full system test

  **Parallelization**:
  - **Can Run In Parallel**: NO
  - **Parallel Group**: Wave 2 (last task)
  - **Blocks**: Tasks 11-15
  - **Blocked By**: Tasks 6-9

  **References**:
  - `src/userspace/shell.rs` - Shell implementation

  **Acceptance Criteria**:
  - [ ] Shell prompt appears
  - [ ] Basic commands work
  - [ ] Can run programs

  **QA Scenarios**:
  ```
  Scenario: Test shell
    Tool: interactive_bash (QEMU shell session)
    Preconditions: Tasks 6-9 complete
    Steps:
      1. Boot kernel to shell
      2. Type 'help' or list commands
      3. Run simple command
    Expected Result: Shell works
    Failure Indicators: Shell crash, hang, no prompt
    Evidence: .sisyphus/evidence/shell-test.log
  ```

- [ ] 11. Test User Mode Execution

  **What to do**:
  - Verify user space exists
  - Test user mode transition works
  - Verify user page tables active
  - Test user stack works

  **Must NOT do**:
  - Break kernel mode security

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
    - Reason: User/kernel mode verification
  - **Skills**: [`low-level`, `testing`]
    - `low-level`: Mode transitions
    - `testing`: Verify user mode

  **Parallelization**:
  - **Can Run In Parallel**: NO
  - **Parallel Group**: Wave 3
  - **Blocks**: Tasks 12-15
  - **Blocked By**: Task 10

  **References**:
  - `src/arch/context.rs` - User mode entry
  - `src/kernel/user.rs` - User process setup

  **Acceptance Criteria**:
  - [ ] User mode code executes
  - [ ] User page tables active
  - [ ] Can return from user mode

  **QA Scenarios**:
  ```
  Scenario: Test user mode execution
    Tool: interactive_bash (QEMU)
    Preconditions: Task 10 complete
    Steps:
      1. Run exec command in shell
      2. Observe user program runs
      3. Check return to kernel works
    Expected Result: User mode executes correctly
    Evidence: .sisyphus/evidence/usermode-test.log
  ```

- [ ] 12. Test Execve/ELF Loading

  **What to do**:
  - Test ELF file loading
  - Verify program headers parsed
  - Test segment loading to user space
  - Test entry point execution

  **Must NOT do**:
  - Break ELF parser

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
    - Reason: ELF loading verification
  - **Skills**: [`low-level`, `testing`]
    - `low-level`: ELF format
    - `testing`: Verify loading

  **Parallelization**:
  - **Can Run In Parallel**: YES
  - **Parallel Group**: Wave 3 (with Tasks 11, 13-15)
  - **Blocks**: None yet
  - **Blocked By**: Task 11

  **References**:
  - `src/kernel/elf.rs` - ELF loader
  - `src/kernel/syscall.rs` - execve syscall

  **Acceptance Criteria**:
  - [ ] ELF files load from RAMFS
  - [ ] Program segments copied correctly
  - [ ] Execution starts at entry point

  **QA Scenarios**:
  ```
  Scenario: Test ELF loading
    Tool: interactive_bash (QEMU shell)
    Preconditions: Task 11 complete
    Steps:
      1. Run 'exec / programa' in shell
      2. Verify program runs
      3. Check output
    Expected Result: ELF loads and executes
    Evidence: .sisyphus/evidence/elf-test.log
  ```

- [ ] 13. Verify Fork Functionality

  **What to do**:
  - Test fork syscall
  - Verify child process created
  - Test process separation
  - Test parent/child execution

  **Must NOT do**:
  - Break process isolation

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
    - Reason: Process management verification
  - **Skills**: [`low-level`, `testing`]
    - `low-level`: Process mechanics
    - `testing`: Fork verification

  **Parallelization**:
  - **Can Run In Parallel**: YES
  - **Parallel Group**: Wave 3 (with Tasks 11-12, 14-15)
  - **Blocks**: None yet
  - **Blocked By**: Task 11

  **References**:
  - `src/kernel/process.rs` - Process management
  - `src/kernel/syscall.rs` - fork syscall

  **Acceptance Criteria**:
  - [ ] Fork creates child process
  - [ ] Parent continues execution
  - [ ] Child has separate address space

  **QA Scenarios**:
  ```
  Scenario: Test fork
    Tool: interactive_bash (QEMU shell)
    Preconditions: Task 11 complete
    Steps:
      1. Run command that forks
      2. Verify parent/child both run
    Expected Result: Fork works correctly
    Evidence: .sisyphus/evidence/fork-test.log
  ```

- [ ] 14. Test File Operations (VFS/RAMFS)

  **What to do**:
  - Test file open/read/write/close
  - Verify VFS abstraction works
  - Test RAMFS implementation
  - Test file descriptors

  **Must NOT do**:
  - Break file abstraction

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
    - Reason: Filesystem verification
  - **Skills**: [`low-level`, `testing`]
    - `low-level`: File I/O mechanics
    - `testing`: Filesystem testing

  **Parallelization**:
  - **Can Run In Parallel**: YES
  - **Parallel Group**: Wave 3 (with Tasks 11-13, 15)
  - **Blocks**: None yet
  - **Blocked By**: Task 11

  **References**:
  - `src/kernel/vfs.rs` - Virtual File System
  - `src/kernel/ramfs.rs` - RAM filesystem

  **Acceptance Criteria**:
  - [ ] Can open files
  - [ ] Can read/write files
  - [ ] File descriptors work

  **QA Scenarios**:
  ```
  Scenario: Test file operations
    Tool: interactive_bash (QEMU shell)
    Preconditions: Task 11 complete
    Steps:
      1. Run file operations in shell
      2. Check file read/write works
    Expected Result: File ops work
    Evidence: .sisyphus/evidence/file-test.log
  ```

- [ ] 15. Final Integration Testing

  **What to do**:
  - Run complete kernel test suite
  - Test all major features together
  - Verify no regressions
  - Document final kernel state

  **Must NOT do**:
  - Skip critical tests

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
    - Reason: Final integration verification
  - **Skills**: [`testing`, `integration`]
    - `testing`: Comprehensive testing
    - `integration`: Full system verification

  **Parallelization**:
  - **Can Run In Parallel**: NO
  - **Parallel Group**: Wave 3 (last task)
  - **Blocks**: None (final)
  - **Blocked By**: Tasks 11-14

  **References**:
  - All previous test evidence
  - Kernel README

  **Acceptance Criteria**:
  - [ ] All features work together
  - [ ] No critical bugs
  - [ ] Kernel boots to shell
  - [ ] User mode works

  **QA Scenarios**:
  ```
  Scenario: Final integration test
    Tool: interactive_bash (QEMU)
    Preconditions: Tasks 11-14 complete
    Steps:
      1. Boot kernel fresh
      2. Run comprehensive test sequence
      3. Document results
    Expected Result: All tests pass
    Evidence: .sisyphus/evidence/final-integration.log
  ```

---

## Final Verification Wave (MANDATORY — after ALL implementation tasks)

> 4 review agents run in PARALLEL. ALL must APPROVE. Rejection → fix → re-run.

- [ ] F1. **Boot Compliance Audit** — `oracle`
  Verify: Boot works in QEMU, kernel reaches shell, no panics.
  Output: `Boot [SUCCESS/FAIL] | Shell [YES/NO] | VERDICT: APPROVE/REJECT`

- [ ] F2. **Syscall Verification** — `unspecified-high`
  Run: Test each major syscall category (process, file, memory, time).
  Output: `Syscalls [N/N working] | VERDICT`

- [ ] F3. **User Mode Verification** — `unspecified-high`
  Run: Test fork, execve, user program execution.
  Output: `User Mode [WORKING/BROKEN] | VERDICT`

- [ ] F4. **Code Quality Check** — `unspecified-high`
  Run: Check for compilation warnings, code cleanliness.
  Output: `Warnings [N] | Quality [PASS/FAIL] | VERDICT`

---

## Commit Strategy

- **Wave 1**: `feat(boot): add bootloader and bootable image` — linker.ld, boot files, *.iso
- **Wave 2**: `fix(kernel): verify subsystem init and I/O` — various fixes from testing
- **Wave 3**: `feat(kernel): enable user mode execution` — user mode fixes
- **Final**: `chore(release): v0.1.0 bootable kernel` — README updates

---

## Success Criteria

### Verification Commands
```bash
# Build kernel
cargo build --target x86_64-unknown-none --release

# Boot in QEMU
qemu-system-x86_64 -cdrom ankh.iso -m 256M -nographic -serial stdio

# Expected: Shell prompt appears, commands work
```

### Final Checklist
- [ ] Kernel builds without errors
- [ ] Bootable image created
- [ ] QEMU boots kernel to shell
- [ ] Basic commands work
- [ ] Syscalls functional
- [ ] User mode executes programs
- [ ] No kernel panics
