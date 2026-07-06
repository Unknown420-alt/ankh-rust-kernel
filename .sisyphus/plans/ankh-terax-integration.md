# ANKH-Terax Integration Plan

## TL;DR

> **Objective**: Enhance ANKH kernel with Terax-inspired AI capabilities to create a kernel capable of running Terax as primary userspace while providing enhanced AI services to any userspace

> **Current State**: ANKH kernel has basic AI subsystems (agent, model, stream, ai_shell, security) but lacks PTY, secrets management, AI tool execution framework, and enhanced file operations needed for Terax

> **Estimated Effort**: L (large project)
> **Parallel Execution**: YES - 3 waves
> **Critical Path**: Wave 1 → Wave 2 → Wave 3

---

## Context

### Previous Work
- ANKH completion plan focuses on basic kernel functionality (boot, user mode, shell, VFS)
- Terax provides AI-native terminal with PTY backend, file explorer/editor, shell command execution, secrets management, AI side-panel

### Gap Analysis Summary
| Subsystem | Status | Gap |
|-----------|--------|-----|
| PTY Support | ❌ Missing | No /dev/pty* devices or PTY syscalls |
| Secrets Management | ❌ Missing | No secure storage for API keys |
| AI Tool Execution | ❌ Missing | No mechanism for user-space to invoke AI agent tools |
| Enhanced File Ops | ⚠️ Partial | Basic read/write but missing stat, fstat, directory ops for file explorer |
| AI Subsystems | ⚠️ Basic | Exist but could be enhanced with Terax patterns |
| Memory Management | ⚠️ Basic | Bump allocator needs free() and better OOM handling |

---

## Work Objectives

### Core Objective
Create an enhanced ANKH kernel that:
1. Provides PTY subsystem for terminal emulation
2. Offers secrets management for secure API key storage
3. Implements AI tool execution framework for user-space AI agent interaction
4. Enhances file operations for better file explorer/editor integration
5. Optionally enhances existing AI subsystems with Terax-inspired patterns

### Must Have
- [ ] PTY subsystem with /dev/pty* character devices
- [ ] Secrets management system (key-value store with access controls)
- [ ] AI tool execution syscall/service
- [ ] Enhanced file operations (stat, fstat, readdir, etc.)
- [ ] Initialize new services in kernel_main

### Must NOT Have
- [ ] Break existing ANKH boot process or memory model
- [ ] Remove pure capability security model
- [ ] Change kernel load address (0x100000)
- [ ] Require C/assembly changes unless absolutely necessary

---

## Execution Strategy

### Wave Structure

```
Wave 1 (Foundation - PTY & Secrets):
├── Task 1: Implement PTY subsystem (/dev/pty* devices)
├── Task 2: Add secrets management system
├── Task 3: Enhance heap allocator with free() and OOM handling
└── Task 4: Wire PTY and secrets to VFS/syscalls

Wave 2 (AI Tool Execution & File Ops):
├── Task 5: Implement AI tool execution framework
├── Task 6: Enhance file operations (stat, fstat, etc.)
├── Task 7: Connect AI tool execution to agent/model subsystems
└── Task 8: Update VFS for better file explorer integration

Wave 3 (Integration & Polish):
├── Task 9: Enhance existing AI subsystems with Terax patterns
├── Task 10: Initialize all new services in kernel_main
├── Task 11: Test PTY, secrets, and AI tool execution
└── Task 12: System integration testing
```

---

## Detailed Tasks

### Wave 1: PTY & Secrets Foundation

#### Task 1: Implement PTY subsystem (/dev/pty* devices)
**What to do**:
- Add PTY device driver in `src/kernel/device.rs` or new `pty.rs`
- Implement character device interface for PTY master/slave
- Add PTY syscalls: `sys_pty_open`, `sys_pty_write`, `sys_pty_resize`, `sys_pty_close`
- Create PTY session management (similar to Terax's portable-pty approach)
- Add PTY nodes to devfs (/dev/pty*)

**References**:
- `src/kernel/device.rs` - existing device infrastructure
- `src/kernel/syscall.rs` - syscall infrastructure
- Terax PTY implementation (portable-pty crate patterns)

**Acceptance Criteria**:
- [ ] `cargo build --release` succeeds
- [ ] PTY syscalls added to syscall.rs
- [ ] /dev/pty* devices creatable and usable
- [ ] Basic PTY write/read functionality works

#### Task 2: Add secrets management system
**What to do**:
- Create secrets subsystem in `src/kernel/secrets.rs`
- Implement key-value store with access controls (capability-based)
- Add secrets syscalls: `sys_secrets_get`, `sys_secrets_set`, `sys_secrets_delete`, `sys_secrets_list`
- Back with secure storage (could be simple in-memory for now, with option to persist)
- Integrate with capability system for access control

**References**:
- `src/kernel/capability.rs` - capability-based security
- `src/kernel/syscall.rs` - syscall infrastructure
- Terax secrets management (tauri-plugin-secrets patterns)

**Acceptance Criteria**:
- [ ] Secrets syscalls added
- [ ] Can store and retrieve key-value pairs
- [ ] Access control via capabilities works
- [ ] Memory safe implementation

#### Task 3: Enhance heap allocator with free() and OOM handling
**What to do**:
- Modify `src/kernel/heap.rs` to return error on OOM instead of halting
- Ensure `kfree()` works correctly (already exists but verify)
- Consider adding basic heap expansion or page-aligned allocations
- Add slab allocator for common object sizes (PTY sessions, secrets, etc.)

**References**:
- `src/kernel/heap.rs` - current heap implementation
- `src/kernel/agent.rs`, `src/kernel/model.rs` - objects that will be allocated

**Acceptance Criteria**:
- [ ] `kmalloc` returns null on OOM instead of halting
- [ ] `kfree` correctly marks blocks as free
- [ ] No memory leaks in basic usage

#### Task 4: Wire PTY and secrets to VFS/syscalls
**What to do**:
- Register PTY device with VFS or create special handling in syscalls
- Ensure PTY syscalls properly validate capabilities
- Test PTY device node creation and usage
- Verify secrets syscalls enforce capability checks

**References**:
- `src/kernel/vfs.rs` - VFS layer
- `src/kernel/syscall.rs` - syscall dispatcher
- `src/kernel/capability.rs` - capability checking

**Acceptance Criteria**:
- [ ] PTY syscalls check capabilities correctly
- [ ] Secrets syscalls enforce access controls
- [ ] Devices appear in VFS/devfs appropriately

---

### Wave 2: AI Tool Execution & Enhanced File Ops

#### Task 5: Implement AI tool execution framework
**What to do**:
- Create AI tool execution subsystem in `src/kernel/ai_tool.rs`
- Define tool interface (file read/write, shell command execution, etc.)
- Add AI tool syscalls: `sys_ai_tool_invoke`, `sys_ai_tool_create`, `sys_ai_tool_destroy`
- Connect to existing agent/model subsystems for actual AI processing
- Implement capability-based access control for AI tools

**References**:
- `src/kernel/agent.rs` - agent management
- `src/kernel/model.rs` - model pool
- `src/kernel/stream.rs` - token streaming
- `src/kernel/security.rs` - existing path deny-list (can extend)
- Terax AI tool execution patterns

**Acceptance Criteria**:
- [ ] AI tool syscalls added
- [ ] Can invoke file read/write tools via AI subsystem
- [ ] Can invoke shell command execution tools
- [ ] Proper capability checking for tool access

#### Task 6: Enhance file operations (stat, fstat, etc.)
**What to do**:
- Add file stat syscalls: `sys_fstat`, `sys_stat`, `sys_lstat`
- Add directory operations: `sys_getdents`, `sys_mkdirat`, `sys_unlinkat`
- Enhance VFS to support these operations properly
- Ensure file explorer can get file attributes, directory listings, etc.

**References**:
- `src/kernel/vfs.rs` - VFS layer
- `src/kernel/fs/` (if exists) or file operation implementations
- Terax file explorer/editor requirements

**Acceptance Criteria**:
- [ ] stat/fstat syscalls added
- [ ] Directory listing operations work
- [ ] File explorer can read file attributes
- [ ] Editor can create/modify files properly

#### Task 7: Connect AI tool execution to agent/model subsystems
**What to do**:
- Wire AI tool syscalls to actual agent/model/stream functionality
- Implement tool execution flow: receive request -> find agent -> execute -> return result
- Handle token streaming for interactive tools
- Ensure proper error handling and timeout management

**References**:
- `src/kernel/agent.rs` - agent state machine
- `src/kernel/model.rs` - model inference
- `src/kernel/stream.rs` - token streaming
- `src/kernel/ai_shell.rs` - existing AI shell (for reference)

**Acceptance Criteria**:
- [ ] AI tools can invoke agent inference
- [ ] Token streaming works for interactive tools
- [ ] File read/write tools function correctly
- [ ] Shell command execution tools work

#### Task 8: Update VFS for better file explorer integration
**What to do**:
- Enhance VFS metadata to support file explorer features
- Add support for file notifications/changes (for auto-refresh)
- Ensure efficient directory traversal for large file trees
- Add file type detection (regular, directory, symlink, device)

**References**:
- `src/kernel/vfs.rs` - VFS implementation
- Terax file explorer requirements

**Acceptance Criteria**:
- [ ] VFS provides sufficient metadata for file explorer
- [ ] Directory operations are efficient
- [ ] File type detection works correctly
- [ ] Change notifications can be implemented (if needed)

---

### Wave 3: Integration & Polish

#### Task 9: Enhance existing AI subsystems with Terax patterns
**What to do**:
- Review existing AI subsystems (agent, model, stream, ai_shell, security)
- Apply Terax-inspired improvements where beneficial:
  - Better session management patterns
  - Improved error handling and recovery
  - Enhanced configuration options
  - Better resource limits and quotas
- Consider adding OS keychain-style secrets to security subsystem
- Improve agent lifecycle management

**References**:
- All existing AI subsystem files
- Terax architecture patterns
- ANKH completion plan AI subsystems

**Acceptance Criteria**:
- [ ] AI subsystems maintain backward compatibility
- [ ] Performance is not degraded
- [ ] New features work as expected
- [ ] Code quality is maintained

#### Task 10: Initialize all new services in kernel_main
**What to do**:
- Add initialization calls for PTY, secrets, AI tool execution, enhanced heap
- Ensure proper initialization order (dependencies first)
- Add error handling for initialization failures
- Log initialization status to serial/console

**References**:
- `src/main.rs` - kernel_main function
- `src/lib.rs` - library exports
- Existing initialization patterns in kernel

**Acceptance Criteria**:
- [ ] All new services initialize successfully
- [ ] Kernel boots with new services active
- [ ] No initialization panics
- [ ] Services ready for syscall use

#### Task 11: Test PTY, secrets, and AI tool execution
**What to do**:
- Create test programs to verify each new feature
- Test PTY: open device, write/read data, resize
- Test secrets: store/retrieve API keys, access control
- Test AI tools: invoke file read, shell commands via AI subsystem
- Test integration: PTY + secrets + AI tools working together

**References**:
- Test programs can be simple ELF binaries
- Existing test framework in ANKH (if any)

**Acceptance Criteria**:
- [ ] PTY device functional for basic terminal emulation
- [ ] Secrets storage secure and accessible
- [ ] AI tool execution works for core use cases
- [ ] No regressions in existing functionality

#### Task 12: System integration testing
**What to do**:
- Full boot test in QEMU/emulator
- Verify serial output shows initialization of new services
- Test that userspace can access PTY devices
- Test that userspace can use secrets syscalls
- Test that userspace can invoke AI tools
- Verify existing ANKH functionality still works

**References**:
- ANKH completion plan verification strategy
- QEMU testing procedures

**Acceptance Criteria**:
- [ ] Kernel boots to prompt with new services initialized
- [ ] All new features accessible from userspace
- [ ] Existing functionality preserved
- [ ] System stable under basic load

---

## Verification Strategy

### Test Decision
- **Infrastructure exists**: YES (basic ANKH kernel works)
- **Automated tests**: NO (bare-metal kernel limitation)
- **Verification**: Manual QEMU testing + code analysis + userspace test programs

### QA Policy
Every task verification via:
- Code analysis (read the implementation)
- Build verification (cargo build --release)
- QEMU boot test when available
- Userspace test program execution

---

## Dependencies

### Depends on ANKH Completion Plan
This plan assumes the ANKH completion plan (Wave 1-4) is either:
1. Already completed, or
2. Will be completed in parallel with integration points

### Integration Points
- PTY subsystem depends on working VFS and syscall infrastructure
- Secrets management depends on capability system
- AI tool execution depends on agent/model subsystems
- Enhanced file operations depend on VFS
- All depend on basic kernel boot and memory management

---

## Open Questions & Decisions Needed

1. **Memory Allocation**: Should we implement slab allocator or keep enhanced bump allocator?
   - *Decision needed*: Simple free list vs slab allocator for kernel objects

2. **Secrets Persistence**: Should secrets be persistent across reboots?
   - *Decision needed*: In-memory only vs simple persistence mechanism

3. **AI Tool Granularity**: How fine-grained should AI tools be?
   - *Decision needed*: Specific tools (file_read, shell_exec) vs generic tool interface

4. **Existing AI Subsystems**: Replace/augment or keep separate?
   - *Decision needed*: Enhance in-place vs new parallel services

5. **Boot Verbosity**: How much initialization info to show on serial?
   - *Decision needed*: Silent boot vs detailed service initialization logs

---

## Success Criteria

### Verification Commands
```bash
# Build
cargo build --release

# Test userspace programs (would need to create)
# ./test_pty
# ./test_secrets
# ./test_ai_tools

# QEMU test
qemu-system-x86_64 -cdrom ankh.iso -m 128 -serial stdio
```

### Final Verification
- [ ] F1. PTY subsystem - /dev/pty* devices functional
- [ ] F2. Secrets management - secure API key storage
- [ ] F3. AI tool execution - user-space can invoke AI agent tools
- [ ] F4. Enhanced file operations - stat, fstat, directory ops work
- [ ] F5. System integration - all features work together
- [ ] F6. Backward compatibility - existing ANKH functionality preserved