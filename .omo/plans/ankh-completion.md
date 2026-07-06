# ANKH Kernel Completion Plan - Phase 2: Architectural Completion

> **IMPORTANT**: This plan supersedes the earlier Phase 1 goals. Phase 1 (boot, basic user mode) is largely complete. Phase 2 focuses on completing the architectural vision: pure capabilities, user-space drivers, AI-aware scheduling.

## TL;DR

> **Quick Summary**: Complete ANKH kernel to match architectural specification: pure capabilities, user-space drivers, AI-aware scheduling.
> 
> **Deliverables**: 
> - Pure capability-based process model (no UID/GID)
> - Capability-mediated async IPC (no POSIX signals)
> - User-space driver framework
> - AI-aware scheduler with GPU/NPU support
> 
> **Estimated Effort**: XL (6-12 months for full vision)
> **Parallel Execution**: YES - 4 waves
> **Critical Path**: Capability Model → IPC → Scheduler → Drivers

## TL;DR

> **Quick Summary**: Complete ANKH kernel by implementing working debug output, full user mode (ring 3) execution, and comprehensive testing.
> 
> **Deliverables**: 
> - Working serial debug output visible on boot
> - User mode programs executing in ring 3
> - Verified shell commands work
> 
> **Estimated Effort**: Medium
> **Parallel Execution**: YES - 3 waves
> **Critical Path**: Debug Output → User Mode → Integration Testing

---

## Context

### Current State
- **Kernel builds**: ✅ ~733KB binary at `target/x86_64-unknown-none/release/ankh`
- **Boot works**: ✅ Floppy boot (`ankh_boot.img`) runs in QEMU, process stays alive
- **Codebase**: 5,909 lines across 42 Rust files
- **Completion**: ~85% done

### What's Implemented
1. Boot system (floppy-based)
2. x86_64 architecture (GDT, IDT, TSS, paging)
3. Virtual memory manager
4. Process management (create, kill, process structures)
5. Scheduler with user task support (`spawn_user()`, `switch_to()`)
6. User page tables (`setup_user_page_tables()`)
7. ELF loader
8. VFS + RAMFS
9. Interactive shell with commands
10. Serial I/O (COM1 at 0x3F8)
11. VGA text mode
12. Keyboard input
13. Capability-based security
14. IPC system
15. ATA disk driver
16. Network stack initialization

### What's Missing
1. **Debug output**: Serial not captured during boot (need working output)
2. **User mode execution**: Ring 3 transition not working yet
3. **Verification**: Need to confirm all subsystems initialize

---

## Work Objectives

### Core Objective
Complete ANKH kernel to a production-ready state with:
1. Working debug output from boot
2. Full user mode (ring 3) execution
3. Verified functionality through testing

### Concrete Deliverables
- [ ] Serial debug output visible on boot
- [ ] User mode programs execute in ring 3
- [ ] Shell commands verified working
- [ ] Process scheduler runs user tasks

### Definition of Done
- [ ] QEMU shows kernel boot messages via serial
- [ ] User process switches to ring 3 and returns to kernel
- [ ] Shell responds to commands

---

## Verification Strategy

### Test Decision
- **Infrastructure exists**: NO (bare metal kernel)
- **Automated tests**: NO (manual verification via QEMU)
- **Framework**: N/A

### QA Policy
Every task includes agent-executed QA scenarios:
- **QEMU**: Run kernel, verify output/behavior
- **Serial capture**: Use `-serial file:output.txt` to capture boot messages
- **Manual verification**: Check expected outputs exist

---

## Execution Strategy

### Parallel Execution Waves

```
Wave 1 (Foundation - Debug Output):
├── Task 1: Fix boot sector to enable serial output
├── Task 2: Configure QEMU for serial capture  
└── Task 3: Verify boot messages appear

Wave 2 (User Mode):
├── Task 4: Implement ring 3 transition in scheduler
├── Task 5: Create test user program
├── Task 6: Hook up user program to shell
└── Task 7: Test user mode execution

Wave 3 (Verification):
├── Task 8: Test all shell commands
├── Task 9: Verify scheduler runs user tasks
└── Task 10: Final integration test
```

---

## TODOs

- [ ] 1. Fix boot sector for serial output

  **What to do**:
  - Modify boot sector code to enable serial port before loading kernel
  - Configure COM1 (I/O port 0x3F8) for 115200 baud, 8n1
  - Add early print via serial in boot sector
  
  **Must NOT do**:
  - Break floppy loading functionality
  - Change kernel load address

  **Recommended Agent Profile**:
  - **Category**: `deep`
    - Reason: Requires understanding of x86 boot process and serial hardware
  - **Skills**: [`embedded-systems`]
    - `embedded-systems`: Understanding of bare-metal serial I/O

  **Parallelization**:
  - **Can Run In Parallel**: YES (Wave 1)
  - **Parallel Group**: Wave 1 (with Tasks 2, 3)
  - **Blocks**: Task 4
  - **Blocked By**: None

  **References**:
  - `src/kernel/io.rs:142-151` - Serial output implementation (COM1)
  - `src/arch/boot/entry.S` - Current boot sector code

  **Acceptance Criteria**:
  - [ ] Boot sector enables serial before loading kernel
  - [ ] Serial output appears in QEMU capture file

  **QA Scenarios**:

  Scenario: Serial output during boot
    Tool: Bash (QEMU with serial redirect)
    Preconditions: Modified boot sector, kernel binary
    Steps:
      1. Run: `qemu -drive file=ankh_boot.img -serial file:serial.txt`
      2. Wait 3 seconds for boot
      3. Read serial.txt
    Expected Result: Boot messages visible in serial.txt
    Evidence: .sisyphus/evidence/boot-serial.txt

- [ ] 2. Configure QEMU for serial capture

  **What to do**:
  - Create wrapper script to run QEMU with proper serial redirection
  - Capture COM1 output to file
  - Set up consistent test environment

  **Must NOT do**:
  - Break existing boot functionality

  **Recommended Agent Profile**:
  - **Category**: `quick`
    - Reason: Configuration task
  - **Skills**: []

  **Parallelization**:
  - **Can Run In Parallel**: YES (Wave 1)
  - **Parallel Group**: Wave 1 (with Tasks 1, 3)
  - **Blocks**: Task 4
  - **Blocked By**: None

  **References**:
  - QEMU documentation for `-serial` option

  **Acceptance Criteria**:
  - [ ] QEMU wrapper script exists
  - [ ] Serial output captured to file

  **QA Scenarios**:

  Scenario: QEMU wrapper works
    Tool: Bash
    Preconditions: None
    Steps:
      1. Run wrapper script
      2. Check output file created
    Expected Result: Output file exists with content
    Evidence: .sisyphus/evidence/qemu-wrapper.txt

- [ ] 3. Verify boot messages appear

  **What to do**:
  - Run full boot test
  - Verify "[BOOT]", "[TIME]", "[KERNEL]" messages appear
  - Confirm all subsystems initialize

  **Must NOT do**:
  - Modify kernel code yet

  **Recommended Agent Profile**:
  - **Category**: `quick`
  - **Skills**: []

  **Parallelization**:
  - **Can Run In Parallel**: YES (Wave 1)
  - **Parallel Group**: Wave 1 (with Tasks 1, 2)
  - **Blocks**: Task 4
  - **Blocked By**: Task 1, 2

  **References**:
  - `src/main.rs:25-129` - Expected boot messages

  **Acceptance Criteria**:
  - [ ] Boot messages visible in serial output

  **QA Scenarios**:

  Scenario: Boot messages visible
    Tool: Bash (grep output file)
    Preconditions: Boot completed
    Steps:
      1. Read serial output
      2. Grep for "[BOOT]", "[KERNEL]"
    Expected Result: Messages found in output
    Evidence: .sisyphus/evidence/boot-messages.txt

- [ ] 4. Implement ring 3 transition in scheduler

  **What to do**:
  - Implement proper context switch to user mode (ring 3)
  - Set CS to user code segment (0x1B in GDT)
  - Set SS to user data segment (0x23 in GDT)
  - Enable interrupts for user mode
  - Return from syscall/interrupt to user space

  **Must NOT do**:
  - Break kernel mode execution
  - Cause triple faults

  **Recommended Agent Profile**:
  - **Category**: `deep`
    - Reason: Complex low-level assembly for ring transitions
  - **Skills**: [`embedded-systems`, `assembly`]
    - `embedded-systems`: x86 privilege levels
    - `assembly`: Writing context switch code

  **Parallelization**:
  - **Can Run In Parallel**: YES (Wave 2)
  - **Parallel Group**: Wave 2 (with Tasks 5, 6, 7)
  - **Blocks**: Task 8
  - **Blocked By**: Task 3

  **References**:
  - `src/kernel/scheduler.rs:238` - switch_to() function
  - `src/arch/context.rs:214` - set_user_segments()
  - `src/arch/tss.rs` - TSS for user mode

  **Acceptance Criteria**:
  - [ ] Ring 3 transition code implemented
  - [ ] User segment selectors correct

  **QA Scenarios**:

  Scenario: Context switch to user mode
    Tool: QEMU
    Preconditions: Kernel boots with debug output
    Steps:
      1. Start kernel
      2. Try to run user program
      3. Check for triple fault or success
    Expected Result: No triple fault, process runs
    Evidence: .sisyphus/evidence/user-mode.txt

- [ ] 5. Create test user program

  **What to do**:
  - Create simple user-mode test program
  - Should print "Hello from user mode!"
  - Return gracefully to kernel
  - Compile as separate ELF binary

  **Must NOT do**:
  - Use kernel-only instructions (like lgdt)

  **Recommended Agent Profile**:
  - **Category**: `deep`
  - **Skills**: [`embedded-systems`]

  **Parallelization**:
  - **Can Run In Parallel**: YES (Wave 2)
  - **Parallel Group**: Wave 2 (with Tasks 4, 6, 7)
  - **Blocks**: Task 7
  - **Blocked By**: Task 3

  **References**:
  - `src/kernel/user.rs` - User page table setup
  - `src/kernel/elf.rs` - ELF loading

  **Acceptance Criteria**:
  - [ ] User program ELF created
  - [ ] Program prints message

  **QA Scenarios**:

  Scenario: User program compiles
    Tool: Bash
    Preconditions: None
    Steps:
      1. Compile user program
      2. Check ELF file created
    Expected Result: Valid ELF64 file exists
    Evidence: .sisyphus/evidence/user-prog.elf

- [ ] 6. Hook up user program to shell

  **What to do**:
  - Add "run" command to shell
  - Load user ELF into memory
  - Set up user page tables
  - Switch to user mode via scheduler

  **Must NOT do**:
  - Break existing shell commands

  **Recommended Agent Profile**:
  - **Category**: `deep`
  - **Skills**: []

  **Parallelization**:
  - **Can Run In Parallel**: YES (Wave 2)
  - **Parallel Group**: Wave 2 (with Tasks 4, 5, 7)
  - **Blocks**: Task 8
  - **Blocked By**: Task 3

  **References**:
  - `src/userspace/shell.rs` - Shell implementation
  - `src/kernel/elf.rs:112` - ELF load function

  **Acceptance Criteria**:
  - [ ] Shell has "run" command
  - [ ] Command loads and executes user program

  **QA Scenarios**:

  Scenario: Shell run command
    Tool: QEMU
    Preconditions: User program compiled
    Steps:
      1. Boot kernel
      2. Type "run"
      3. Observe output
    Expected Result: User program output appears
    Evidence: .sisyphus/evidence/shell-run.txt

- [ ] 7. Test user mode execution

  **What to do**:
  - Verify user program runs in ring 3
  - Check segment registers are correct
  - Confirm user program returns to kernel

  **Must NOT do**:
  - Crash the kernel

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
  - **Skills**: [`debugging-wizard`]

  **Parallelization**:
  - **Can Run In Parallel**: YES (Wave 2)
  - **Parallel Group**: Wave 2 (with Tasks 4, 5, 6)
  - **Blocks**: Task 8
  - **Blocked By**: Task 3

  **Acceptance Criteria**:
  - [ ] User program executes in ring 3
  - [ ] No kernel panics

  **QA Scenarios**:

  Scenario: User mode ring check
    Tool: QEMU with debugging
    Preconditions: User program runs
    Steps:
      1. Run user program
      2. Check CS register value is 0x1B (user code)
    Expected Result: CS = 0x1B
    Evidence: .sisyphus/evidence/ring-check.txt

- [ ] 8. Test all shell commands

  **What to do**:
  - Test each shell command: help, ls, cat, echo, cpu, mem, reboot, exit
  - Verify expected outputs
  - Fix any broken commands

  **Must NOT do**:
  - Break working functionality

  **Recommended Agent Profile**:
  - **Category**: `quick`
  - **Skills**: []

  **Parallelization**:
  - **Can Run In Parallel**: YES (Wave 3)
  - **Parallel Group**: Wave 3 (with Tasks 9, 10)
  - **Blocks**: None
  - **Blocked By**: Task 4, 5, 6, 7

  **References**:
  - `src/userspace/shell.rs` - Command implementations

  **Acceptance Criteria**:
  - [ ] All commands work as expected

  **QA Scenarios**:

  Scenario: Shell commands work
    Tool: QEMU
    Preconditions: Kernel booted
    Steps:
      1. Type each command
      2. Verify output
    Expected Result: All commands produce expected output
    Evidence: .sisyphus/evidence/shell-tests.txt

- [ ] 9. Verify scheduler runs user tasks

  **What to do**:
  - Create multiple user tasks
  - Verify scheduler switches between them
  - Check context switches work

  **Must NOT do**:
  - Cause scheduler deadlock

  **Recommended Agent Profile**:
  - **Category**: `unspecified-high`
  - **Skills**: []

  **Parallelization**:
  - **Can Run In Parallel**: YES (Wave 3)
  - **Parallel Group**: Wave 3 (with Tasks 8, 10)
  - **Blocks**: None
  - **Blocked By**: Task 4, 5, 6, 7

  **References**:
  - `src/kernel/scheduler.rs` - Scheduler implementation

  **Acceptance Criteria**:
  - [ ] Multiple user tasks can run

  **QA Scenarios**:

  Scenario: Multi-task scheduling
    Tool: QEMU
    Preconditions: User mode working
    Steps:
      1. Start multiple user tasks
      2. Verify they all run
    Expected Result: Tasks execute in sequence
    Evidence: .sisyphus/evidence/scheduler.txt

- [ ] 10. Final integration test

  **What to do**:
  - Complete end-to-end test
  - Boot kernel → Run shell → Execute user program → Verify output
  - All subsystems working together

  **Must NOT do**:
  - Leave any critical bugs

  **Recommended Agent Profile**:
  - **Category**: `deep`
  - **Skills**: []

  **Parallelization**:
  - **Can Run In Parallel**: YES (Wave 3)
  - **Parallel Group**: Wave 3 (with Tasks 8, 9)
  - **Blocks**: None
  - **Blocked By**: Task 4, 5, 6, 7

  **References**:
  - Full kernel source

  **Acceptance Criteria**:
  - [ ] Complete boot-to-user-mode flow works

  **QA Scenarios**:

  Scenario: Full integration
    Tool: QEMU
    Preconditions: None
    Steps:
      1. Boot kernel
      2. Run shell
      3. Execute user program
      4. Verify output matches expected
    Expected Result: Complete flow works
    Evidence: .sisyphus/evidence/integration.txt

---

## Final Verification Wave

- [ ] F1. **Plan Compliance Audit** — Check all tasks completed
- [ ] F2. **Boot Test** — Kernel boots without errors
- [ ] F3. **User Mode Test** — Ring 3 execution verified
- [ ] F4. **Feature Complete** — All shell commands work

---

## Success Criteria

### Verification Commands
```bash
qemu -drive file=ankh_boot.img -m 128 -serial file:output.txt
# Expected: Boot messages in output.txt
# Then: Run user program and verify ring 3 execution
```

### Final Checklist
- [ ] Serial debug output visible on boot
- [ ] User mode programs execute in ring 3
- [ ] Shell commands verified working
- [ ] Scheduler runs user tasks
- [ ] No kernel panics or triple faults

---

## Commit Strategy

- **Wave 1**: `feat(boot): Add serial debug output and QEMU wrapper`
- **Wave 2**: `feat(usermode): Implement ring 3 transition and user program execution`
- **Wave 3**: `test(integration): Full system integration testing`
