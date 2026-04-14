# ANKH Kernel - 100% Completion Plan

## TL;DR

> **Goal**: Deliver a fully working production ANKH microkernel with boot, user mode execution, and shell working.
> 
> **Key Deliverables**:
> - Kernel boots with visible serial debug output
> - User mode (ring 3) execution works
> - Shell commands functional
> - Verified in QEMU

---

## Context

### What's Already Built
- ~733KB kernel binary
- Boot sector + floppy image
- GDT, IDT, TSS, paging
- VFS, RAMFS, ELF loader
- Scheduler with task management
- Serial I/O (COM1 at 0x3F8)
- Shell with commands
- Capability system, IPC, disk driver

### The Problems
1. **Debug output**: Serial not captured in QEMU
2. **User mode**: Ring 3 transition not working
3. **No user program**: Nothing to run in user mode

---

## Execution Strategy

### Wave 1: Debug Output (Foundation)
1. Configure QEMU with proper serial capture
2. Verify kernel boot messages appear
3. Fix any output issues

### Wave 2: User Mode Core (Ring 3)
4. Implement working ring 3 context switch
5. Create test user program
6. Connect user program to shell

### Wave 3: Integration & Testing
7. Test all shell commands
8. Full boot-to-user-mode flow test

---

## Implementation Details

### Task 1: QEMU Serial Capture Setup

**Steps**:
1. Create `run_qemu.bat` wrapper script
2. Use `-serial file:serial.txt` to capture COM1
3. Run boot test

**Files to create**:
- `run_qemu.bat` - QEMU launcher with serial redirect

**Verification**:
- Boot messages visible in `serial.txt`

### Task 2: Verify Boot Output

**Expected messages**:
```
[BOOT] Starting...
[TIME] Init...
[KERNEL] Initializing...
[HEAP] Init...
[VFS] Init...
[RAMFS] Init...
[ELF] Init...
...
ANKH Microkernel Ready!
```

### Task 3: Fix Ring 3 Transition

**Current state**: `scheduler.rs` has `spawn_user()` and `switch_to()` but ring 3 not verified working

**What needs fixing**:
- Ensure proper segment selectors (CS=0x1B, SS=0x23 for user mode)
- Proper stack switch
- Return from interrupt/syscall to user mode

**Files to modify**:
- `src/kernel/scheduler.rs` - Ensure switch_to() does proper ring 3
- `src/arch/context.rs` - Verify set_user_segments() works

### Task 4: Create Test User Program

**User program requirements**:
- Simple ELF64 binary
- Prints "Hello from user mode!"
- Returns gracefully to kernel (or uses syscalls)

**Implementation options**:
1. Compile separate Rust program as ELF
2. Or embed simple assembly program in kernel

### Task 5: Shell Run Command

**Add to shell**:
- `run` command that loads and executes user program

### Task 6: Integration Test

**Full flow**:
1. Boot kernel → See boot messages
2. Type `run` → User program executes in ring 3
3. Verify output appears
4. All shell commands work

---

## Success Criteria

### Must Have
- [ ] QEMU shows boot messages via serial capture
- [ ] User program runs in ring 3 (CS = 0x1B)
- [ ] Shell `run` command works
- [ ] All shell commands functional

### Verification
```powershell
# Boot with serial capture
& "C:\Program Files\qemu\qemu-system-x86_64.exe" -drive file="ankh_boot.img" -boot order=a -m 128 -serial file:serial.txt

# Check serial.txt for boot messages
# Then test user mode execution
```
