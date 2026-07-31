# FULL CODEBASE ANALYSIS REPORT

**Generated:** 2026-07-25
**Graph Database:** .code-review-graph/graph.db
**Schema Version:** 9 | **Git Branch:** master
**Last Updated:** 2026-07-25T06:11:49

---

## EXECUTIVE SUMMARY

Comprehensive codebase analysis of the ANKH Kernel project - a capability-based x86_64 OS kernel in Rust (no_std), with TeraX AI terminal UI, boot tooling, and Limine bootloader.

| Metric | Value |
|--------|-------|
| Total Files | 635 |
| Total Nodes | 6,153 |
| Total Edges | 35,401 |
| Functions | 3,743 |
| Classes | 1,739 |
| Tests | 36 |
| Execution Flows | 796 |
| Communities | 36 |

### Language Breakdown

| Language | Nodes | Files |
|----------|-------|-------|
| c | 2700 | 218 |
| rust | 2408 | 126 |
| tsx | 531 | 95 |
| typescript | 230 | 72 |
| python | 205 | 93 |
| bash | 70 | 22 |
| powershell | 9 | 9 |

### Edge Breakdown

| Edge Kind | Count |
|-----------|-------|
| CALLS | 25820 |
| CONTAINS | 6709 |
| IMPORTS_FROM | 2307 |
| TESTED_BY | 448 |
| REFERENCES | 93 |
| IMPLEMENTS | 23 |
| INHERITS | 1 |

---

## 1. ARCHITECTURE OVERVIEW

### High-Level Architecture

Three major subsystems:

1. **ANKH Kernel** (src/) - Bare-metal x86_64 OS kernel in Rust
   - src/arch/ - GDT, IDT, paging, context switching, boot
   - src/kernel/ - Scheduler, syscalls, networking, GPU, memory, filesystem
   - src/userspace/ - User-mode shell and applications
   - src/lib_no_std/ - Allocators, collections, sync primitives

2. **Limine Bootloader** (limine-10.8.2/) - Boot protocol in C
   - Multiboot1/2, Limine, Linux boot protocols
   - EFI support, decompressor, flanterm terminal

3. **TeraX AI Terminal** (terax-ai-main/) - Desktop AI terminal
   - React/TypeScript frontend (TSX)
   - Tauri/Rust backend (shell, PTY, secrets)
   - AI tool execution, chat sessions, agents

### Node Kind Distribution

- Function: 3743
- Class: 1739
- File: 635
- Test: 36

---

## 2. EXECUTION FLOWS

**Total Flows:** 796 | **Avg Criticality:** 0.3652 | **Max Criticality:** 0.7936
**Avg Depth:** 1.9 | **Avg Nodes/Flow:** 9.9 | **Avg Files/Flow:** 2.0

### Top 30 Most Critical Flows

- Flow #321: **useTerminalSession**
  Criticality: 0.7936 | Depth: 3 | Nodes: 11 | Files: 5
  Entry: `...es\terminal\lib\useTerminalSession.ts::useTerminalSession`
- Flow #322: **shell_bg_start**
  Criticality: 0.7800 | Depth: 3 | Nodes: 11 | Files: 5
  Entry: `src\kernel\shell_session.rs::shell_bg_start`
- Flow #323: **run_shell**
  Criticality: 0.7425 | Depth: 6 | Nodes: 57 | Files: 7
  Entry: `src\kernel\ai_shell.rs::run_shell`
- Flow #324: **handle_pipe**
  Criticality: 0.7385 | Depth: 9 | Nodes: 227 | Files: 25
  Entry: `src\userspace\shell.rs::Shell.handle_pipe`
- Flow #325: **run**
  Criticality: 0.7288 | Depth: 8 | Nodes: 302 | Files: 28
  Entry: `src\userspace\shell.rs::Shell.run`
- Flow #326: **handle_command**
  Criticality: 0.7288 | Depth: 8 | Nodes: 295 | Files: 28
  Entry: `src\userspace\shell.rs::Shell.handle_command`
- Flow #327: **handle_command**
  Criticality: 0.7256 | Depth: 4 | Nodes: 52 | Files: 7
  Entry: `src\kernel\ai_shell.rs::AiShell.handle_command`
- Flow #328: **tcp_connect**
  Criticality: 0.7251 | Depth: 8 | Nodes: 194 | Files: 24
  Entry: `src\kernel\net.rs::tcp_connect`
- Flow #329: **dns_resolve**
  Criticality: 0.7238 | Depth: 8 | Nodes: 195 | Files: 24
  Entry: `src\kernel\net.rs::dns_resolve`
- Flow #330: **App**
  Criticality: 0.7193 | Depth: 6 | Nodes: 215 | Files: 71
  Entry: `terax-ai-main\terax-ai-main\src\app\App.tsx::App`
- Flow #331: **shim_print**
  Criticality: 0.7137 | Depth: 7 | Nodes: 191 | Files: 24
  Entry: `src\userspace\syscall_shim.rs::shim_print`
- Flow #332: **shim_clock_gettime**
  Criticality: 0.7137 | Depth: 7 | Nodes: 191 | Files: 24
  Entry: `src\userspace\syscall_shim.rs::shim_clock_gettime`
- Flow #333: **shim_net_recv**
  Criticality: 0.7137 | Depth: 7 | Nodes: 191 | Files: 24
  Entry: `src\userspace\syscall_shim.rs::shim_net_recv`
- Flow #334: **shim_net_send**
  Criticality: 0.7137 | Depth: 7 | Nodes: 191 | Files: 24
  Entry: `src\userspace\syscall_shim.rs::shim_net_send`
- Flow #335: **shim_net_ifdown**
  Criticality: 0.7137 | Depth: 7 | Nodes: 191 | Files: 24
  Entry: `src\userspace\syscall_shim.rs::shim_net_ifdown`
- Flow #336: **shim_sleep_ms**
  Criticality: 0.7137 | Depth: 7 | Nodes: 191 | Files: 24
  Entry: `src\userspace\syscall_shim.rs::shim_sleep_ms`
- Flow #337: **shim_vec_delete**
  Criticality: 0.7137 | Depth: 7 | Nodes: 191 | Files: 24
  Entry: `src\userspace\syscall_shim.rs::shim_vec_delete`
- Flow #338: **execute_tool_with_approval**
  Criticality: 0.7063 | Depth: 4 | Nodes: 52 | Files: 5
  Entry: `src\kernel\ai_tools.rs::execute_tool_with_approval`
- Flow #339: **buildTools**
  Criticality: 0.7008 | Depth: 3 | Nodes: 24 | Files: 15
  Entry: `...n\terax-ai-main\src\modules\ai\tools\tools.ts::buildTools`
- Flow #340: **kernel_main**
  Criticality: 0.7004 | Depth: 5 | Nodes: 128 | Files: 36
  Entry: `src\main.rs::kernel_main`
- Flow #341: **SettingsApp**
  Criticality: 0.6900 | Depth: 4 | Nodes: 71 | Files: 26
  Entry: `...n\terax-ai-main\src\settings\SettingsApp.tsx::SettingsApp`
- Flow #342: **isr_dispatch**
  Criticality: 0.6870 | Depth: 5 | Nodes: 23 | Files: 5
  Entry: `src\arch\idt.rs::isr_dispatch`
- Flow #343: **do_clone**
  Criticality: 0.6858 | Depth: 4 | Nodes: 12 | Files: 8
  Entry: `src\kernel\syscall.rs::do_clone`
- Flow #344: **composite**
  Criticality: 0.6800 | Depth: 3 | Nodes: 11 | Files: 6
  Entry: `src\kernel\gpu\compositor.rs::Compositor.composite`
- Flow #345: **FileTreeNodeImpl**
  Criticality: 0.6800 | Depth: 3 | Nodes: 21 | Files: 7
  Entry: `...n\src\modules\explorer\FileTreeNode.tsx::FileTreeNodeImpl`
- Flow #346: **AiTools**
  Criticality: 0.6700 | Depth: 2 | Nodes: 11 | Files: 5
  Entry: `...\terax-ai-main\src\modules\statusbar\AiTools.tsx::AiTools`
- Flow #347: **MarkdownCode**
  Criticality: 0.6635 | Depth: 5 | Nodes: 13 | Files: 4
  Entry: `...rc\components\ai-elements\markdown-code.tsx::MarkdownCode`
- Flow #348: **ToolImpl**
  Criticality: 0.6577 | Depth: 6 | Nodes: 22 | Files: 4
  Entry: `...rax-ai-main\src\components\ai-elements\tool.tsx::ToolImpl`
- Flow #349: **keyring_set_provider_key**
  Criticality: 0.6533 | Depth: 2 | Nodes: 6 | Files: 2
  Entry: `src\kernel\secrets.rs::keyring_set_provider_key`
- Flow #350: **shell_create_session**
  Criticality: 0.6350 | Depth: 1 | Nodes: 5 | Files: 2
  Entry: `src\kernel\shell_session.rs::shell_create_session`

### Critical Findings

- **Shell dominates:** Shell.run, handle_command, handle_pipe span 25-28 files, 200-300 nodes
- **Syscall shim fan-out:** All shim_* functions share criticality 0.7137, reach 191 nodes/24 files
- **Network stack:** tcp_connect and dns_resolve touch 194-195 nodes across 24 files
- **AI shell:** run_shell in ai_shell.rs is a 6-depth flow with 57 nodes

---

## 3. HUB NODES (Architectural Hotspots)

Top 20 most connected nodes:

1. **limine-10.8.2\configure** (bash, File)
   Out: 1673, In: 0, Total: 1673
   File: `limine-10.8.2\configure`
2. **src\kernel\io.rs::early_print** (rust, Function)
   Out: 56, In: 572, Total: 628
   File: `src\kernel\io.rs`
3. **src\kernel\gpu\color.rs::Color.rgb** (rust, Function)
   Out: 0, In: 587, Total: 587
   File: `src\kernel\gpu\color.rs`
4. **src\kernel\gpu\theme.rs** (rust, File)
   Out: 516, In: 4, Total: 520
   File: `src\kernel\gpu\theme.rs`
5. **limine-10.8.2\common\lib\stb_image.h** (c, File)
   Out: 374, In: 0, Total: 374
   File: `limine-10.8.2\common\lib\stb_image.h`
6. **...10.8.2\common\protos\limine.c::limine_load** (c, Function)
   Out: 284, In: 1, Total: 285
   File: `limine-10.8.2\common\protos\limine.c`
7. **...ai-main\terax-ai-main\src\app\App.tsx::App** (tsx, Function)
   Out: 237, In: 2, Total: 239
   File: `terax-ai-main\terax-ai-main\src\app\App.tsx`
8. **src\userspace\shell.rs::Shell.println** (rust, Function)
   Out: 6, In: 230, Total: 236
   File: `src\userspace\shell.rs`
9. **...ai-main\terax-ai-main\src\lib\utils.ts::cn** (typescript, Function)
   Out: 2, In: 234, Total: 236
   File: `terax-ai-main\terax-ai-main\src\lib\utils.ts`
10. **src\userspace\shell.rs::Shell.handle_command** (rust, Function)
   Out: 224, In: 3, Total: 227
   File: `src\userspace\shell.rs`
11. **src\kernel\syscall.rs::syscall_handler** (rust, Function)
   Out: 178, In: 47, Total: 225
   File: `src\kernel\syscall.rs`
12. **...rnel\scheduler_ai.rs::test_gang_scheduling** (rust, Test)
   Out: 103, In: 104, Total: 207
   File: `src\kernel\scheduler_ai.rs`
13. **src\userspace\shell.rs::Shell.print** (rust, Function)
   Out: 1, In: 203, Total: 204
   File: `src\userspace\shell.rs`
14. **limine-10.8.2\common\menu.c** (c, File)
   Out: 191, In: 0, Total: 191
   File: `limine-10.8.2\common\menu.c`
15. **limine-10.8.2\host\limine.c::bios_install** (c, Function)
   Out: 158, In: 2, Total: 160
   File: `limine-10.8.2\host\limine.c`
16. **limine-10.8.2\build-aux\install-sh** (bash, File)
   Out: 150, In: 0, Total: 150
   File: `limine-10.8.2\build-aux\install-sh`
17. **...-10.8.2\common\lib\stb_image.h::stbi__get8** (c, Function)
   Out: 8, In: 138, Total: 146
   File: `limine-10.8.2\common\lib\stb_image.h`
18. **make_working_pvh.py** (python, File)
   Out: 146, In: 0, Total: 146
   File: `make_working_pvh.py`
19. **limine-10.8.2\common\cc-runtime.s2.c** (c, File)
   Out: 143, In: 0, Total: 143
   File: `limine-10.8.2\common\cc-runtime.s2.c`
20. **limine-10.8.2\decompressor\cc-runtime.c** (c, File)
   Out: 143, In: 0, Total: 143
   File: `limine-10.8.2\decompressor\cc-runtime.c`

### Critical Kernel Hub Nodes

| Node | Total | Why Critical |
|------|-------|-------------|
| early_print | 628 | Called by virtually every component; 572 callers |
| Color.rgb | 587 | All GUI/drawing code depends on it |
| Shell.handle_command | 227 | Command dispatch hub, 224 outgoing calls |
| syscall_handler | 225 | Central syscall dispatch, 178 out / 47 in |
| Shell.println | 236 | 230 callers across userspace |

---

## 4. BRIDGE NODES (Chokepoints)

Top 20 bridge nodes (high in-degree AND out-degree):

1. **...ai.rs::AiBatchScheduler.gang_add_task** (rust)
   Out: 70, In: 63, Min(in,out): 63 | `src\kernel\scheduler_ai.rs`
2. **src\kernel\io.rs::early_print** (rust)
   Out: 56, In: 572, Min(in,out): 56 | `src\kernel\io.rs`
3. **src\kernel\syscall.rs::syscall_handler** (rust)
   Out: 178, In: 47, Min(in,out): 47 | `src\kernel\syscall.rs`
4. **...ler_ai.rs::AiBatchScheduler.form_gang** (rust)
   Out: 18, In: 19, Min(in,out): 18 | `src\kernel\scheduler_ai.rs`
5. **src\kernel\syscall.rs::u64_to_str** (rust)
   Out: 15, In: 23, Min(in,out): 15 | `src\kernel\syscall.rs`
6. **...framebuffer.rs::Framebuffer.set_pixel** (rust)
   Out: 18, In: 14, Min(in,out): 14 | `src\kernel\gpu\framebuffer.rs`
7. **...scheduler_ai.rs::AiBatchScheduler.new** (rust)
   Out: 14, In: 14, Min(in,out): 14 | `src\kernel\scheduler_ai.rs`
8. **...0.8.2\common\mm\vmm.c::get_next_level** (c)
   Out: 13, In: 13, Min(in,out): 13 | `limine-10.8.2\common\mm\vmm.c`
9. **limine-10.8.2\configure::rel2abs** (bash)
   Out: 13, In: 37, Min(in,out): 13 | `limine-10.8.2\configure`
10. **...ai.rs::AiBatchScheduler.gang_complete** (rust)
   Out: 13, In: 13, Min(in,out): 13 | `src\kernel\scheduler_ai.rs`
11. **...uler_ai.rs::AiBatchScheduler.schedule** (rust)
   Out: 22, In: 12, Min(in,out): 12 | `src\kernel\scheduler_ai.rs`
12. **...r_ai.rs::AiBatchScheduler.gang_remove** (rust)
   Out: 12, In: 12, Min(in,out): 12 | `src\kernel\scheduler_ai.rs`
13. **...\common\lib\stb_image.h::stbi__rewind** (c)
   Out: 10, In: 45, Min(in,out): 10 | `limine-10.8.2\common\lib\stb_image.h`
14. **src\kernel\heap.rs::kfree** (rust)
   Out: 10, In: 15, Min(in,out): 10 | `src\kernel\heap.rs`
15. **...8.2\common\cc-runtime.s2.c::__udivXi3** (c)
   Out: 9, In: 11, Min(in,out): 9 | `limine-10.8.2\common\cc-runtime.s2.c`
16. **...8.2\common\cc-runtime.s2.c::__umodXi3** (c)
   Out: 9, In: 11, Min(in,out): 9 | `limine-10.8.2\common\cc-runtime.s2.c`
17. **....8.2\common\cc-runtime.s2.c::__divXi3** (c)
   Out: 9, In: 12, Min(in,out): 9 | `limine-10.8.2\common\cc-runtime.s2.c`
18. **....8.2\common\cc-runtime.s2.c::__modXi3** (c)
   Out: 9, In: 11, Min(in,out): 9 | `limine-10.8.2\common\cc-runtime.s2.c`
19. **...lib\stb_image.h::stbi__convert_format** (c)
   Out: 25, In: 9, Min(in,out): 9 | `limine-10.8.2\common\lib\stb_image.h`
20. **limine-10.8.2\common\mm\vmm.c::map_page** (c)
   Out: 21, In: 9, Min(in,out): 9 | `limine-10.8.2\common\mm\vmm.c`

### Critical Chokepoints

1. **AiBatchScheduler** dominates: 6 of top 17 bridge nodes in scheduler_ai.rs
2. **early_print** chokepoint: 572 callers; serial I/O bug blinds entire kernel
3. **syscall_handler** bridges kernel/userspace: sole gateway, 178 outgoing calls
4. **Heap allocators:** kmalloc/kfree are bottleneck nodes for all dynamic allocation
5. **GPU framebuffer:** set_pixel bridges compositor to hardware framebuffer

---

## 5. KNOWLEDGE GAPS

### 5.1 Test Coverage Crisis

- **Untested:** 5459 nodes
- **Tested:** 59 nodes
- **Coverage Ratio: 1.07%**

**CRITICAL: 98.93% of the codebase is UNTESTED.** Only 59 out of 5518 nodes have test relationships.

### 5.2 Test Distribution by File

- `src\kernel\scheduler_ai.rs` (rust): 313 test relationships
- `src\kernel\gpu_cmd.rs` (rust): 89 test relationships
- `src\kernel\syscall_ai.rs` (rust): 77 test relationships
- `src\kernel\memory_tiers.rs` (rust): 72 test relationships
- `limine-10.8.2\common\lib\stb_image.h` (c): 68 test relationships
- `src\kernel\io.rs` (rust): 51 test relationships
- `src\userspace\shell.rs` (rust): 25 test relationships
- `src\kernel\net.rs` (rust): 23 test relationships
- `src\kernel\syscall.rs` (rust): 14 test relationships
- `src\kernel\gpu\color.rs` (rust): 5 test relationships
- `src\kernel\gpu\window.rs` (rust): 3 test relationships
- `src\arch\cpu.rs` (rust): 2 test relationships
- `src\arch\context.rs` (rust): 1 test relationships
- `src\kernel\gpu\draw.rs` (rust): 1 test relationships

### 5.3 High-Risk Untested Kernel Nodes

| Node | Risk | Callers | File |
|------|------|---------|------|
| ...\kerneltest1\src\kernel\secrets.rs::find_secret | 0.85 | 5 | E:\vmtest\kerneltest1\src\kernel\secrets.rs |
| ...ll_session.rs::ShellSessionManager.find_session | 0.85 | 6 | E:\vmtest\kerneltest1\src\kernel\shell_session.rs |
| ...rc\kernel\agent.rs::CostBudget.remaining_tokens | 0.70 | 0 | E:\vmtest\kerneltest1\src\kernel\agent.rs |
| ...ltest1\src\kernel\agent.rs::Agent.record_tokens | 0.70 | 0 | E:\vmtest\kerneltest1\src\kernel\agent.rs |
| ...kerneltest1\src\kernel\ai_chat.rs::SessionState | 0.70 | 0 | E:\vmtest\kerneltest1\src\kernel\ai_chat.rs |
| ...\kerneltest1\src\kernel\ai_chat.rs::ChatSession | 0.70 | 0 | E:\vmtest\kerneltest1\src\kernel\ai_chat.rs |
| ...c\kernel\ai_chat.rs::ChatManager.create_session | 0.70 | 0 | E:\vmtest\kerneltest1\src\kernel\ai_chat.rs |
| ...c\kernel\ai_chat.rs::ChatManager.delete_session | 0.70 | 0 | E:\vmtest\kerneltest1\src\kernel\ai_chat.rs |
| ...\src\kernel\ai_chat.rs::ChatManager.get_session | 0.70 | 3 | E:\vmtest\kerneltest1\src\kernel\ai_chat.rs |
| ...c\kernel\ai_chat.rs::ChatManager.active_session | 0.70 | 0 | E:\vmtest\kerneltest1\src\kernel\ai_chat.rs |
| ...rc\kernel\ai_chat.rs::ChatManager.session_count | 0.70 | 0 | E:\vmtest\kerneltest1\src\kernel\ai_chat.rs |
| ...rc\kernel\ai_chat.rs::ChatManager.list_sessions | 0.70 | 1 | E:\vmtest\kerneltest1\src\kernel\ai_chat.rs |
| ...rneltest1\src\kernel\ai_chat.rs::create_session | 0.70 | 1 | E:\vmtest\kerneltest1\src\kernel\ai_chat.rs |
| ...rneltest1\src\kernel\ai_chat.rs::delete_session | 0.70 | 0 | E:\vmtest\kerneltest1\src\kernel\ai_chat.rs |
| ...test1\src\kernel\ai_chat.rs::set_active_session | 0.70 | 1 | E:\vmtest\kerneltest1\src\kernel\ai_chat.rs |

### 5.4 Security-Relevant Nodes

- ...common\lib\stb_image.h::stbi__hdr_gettoken (risk: 0.85) @ `limine-10.8.2\common\lib\stb_image.h`
- src\kernel\secrets.rs::find_secret (risk: 0.85) @ `src\kernel\secrets.rs`
- ...ssion.rs::ShellSessionManager.find_session (risk: 0.85) @ `src\kernel\shell_session.rs`
- ...ts\ai-elements\context.tsx::TokensWithCost (risk: 0.85) @ `terax-ai-main\terax-ai-main\src\components\ai-elements\context.tsx`
- ...dules\ai\lib\sessions.ts::saveSessionsList (risk: 0.85) @ `terax-ai-main\terax-ai-main\src\modules\ai\lib\sessions.ts`
- limine-10.8.2\common\menu.c::putchar_tokencol (risk: 0.70) @ `limine-10.8.2\common\menu.c`
- ...\inc\efi\efiip.h::EFI_IP4_COMPLETION_TOKEN (risk: 0.70) @ `limine-10.8.2\picoefi\inc\efi\efiip.h`
- ...\inc\efi\efiip.h::EFI_IP6_COMPLETION_TOKEN (risk: 0.70) @ `limine-10.8.2\picoefi\inc\efi\efiip.h`
- ...efi\inc\efi\efiprot.h::EFI_BLOCK_IO2_TOKEN (risk: 0.70) @ `limine-10.8.2\picoefi\inc\efi\efiprot.h`
- ...oefi\inc\efi\efiprot.h::EFI_DISK_IO2_TOKEN (risk: 0.70) @ `limine-10.8.2\picoefi\inc\efi\efiprot.h`

### 5.5 Isolated Files

20 files have zero graph edges:
- `create-image.ps1` (powershell)
- `dump_elf.ps1` (powershell)
- `fix_pvh.ps1` (powershell)
- `limine-10.8.2\common\lib\bli.h` (c)
- `limine-10.8.2\common\lib\macros.aarch64_asm.h` (c)
- `limine-10.8.2\common\libc-compat\stdlib.h` (c)
- `limine-10.8.2\common\mm\mtrr.h` (c)
- `limine-10.8.2\common\sys\iommu.h` (c)
- `limine-10.8.2\freestnd-c-hdrs\include\float.h` (c)
- `limine-10.8.2\freestnd-c-hdrs\include\iso646.h` (c)
- `limine-10.8.2\freestnd-c-hdrs\include\limits.h` (c)
- `limine-10.8.2\freestnd-c-hdrs\include\stdalign.h` (c)
- `limine-10.8.2\freestnd-c-hdrs\include\stdbool.h` (c)
- `limine-10.8.2\freestnd-c-hdrs\include\stdnoreturn.h` (c)
- `limine-10.8.2\picoefi\inc\efi\eficompiler.h` (c)
- `limine-10.8.2\picoefi\inc\efi\efierr.h` (c)
- `limine-10.8.2\picoefi\inc\efi\protocol\adapterdebug.h` (c)
- `limine-10.8.2\picoefi\inc\efi\protocol\eficonsplit.h` (c)
- `limine-10.8.2\picoefi\inc\efi\protocol\intload.h` (c)
- `pkg_build.ps1` (powershell)

---

## 6. SURPRISING CONNECTIONS

### 6.1 Cross-Language Edges

- tsx -> typescript: 507 edges

### 6.2 IMPLEMENTS Edges (Trait Implementations)

- `Gdt` implements `Default` @ `src\arch\gdt.rs`
- `DynamicCapArray` implements `Drop` @ `src\kernel\capability.rs`
- `TermColor` implements `Default` @ `src\kernel\gpu\vt100.rs`
- `StubGpuBackend` implements `GpuBackend` @ `src\kernel\gpu_cmd.rs`
- `SerialPort` implements `Write` @ `src\kernel\io.rs`
- `StackWriter` implements `Write` @ `src\kernel\io.rs`
- `PteFlags` implements `BitOr` @ `src\kernel\paging.rs`
- `RamFS` implements `FileSystem` @ `src\kernel\ramfs.rs`
- `IrqGuard` implements `Drop` @ `src\kernel\scheduler.rs`
- `Box` implements `Drop` @ `src\lib_no_std\src\collections.rs`
- `Option` implements `OptionExt` @ `src\lib_no_std\src\collections.rs`
- `Vec` implements `Clone` @ `src\lib_no_std\src\collections.rs`
- `Vec` implements `Drop` @ `src\lib_no_std\src\collections.rs`
- `BumpAllocator` implements `GlobalAlloc` @ `src\lib_no_std\src\lib.rs`
- `SpinLock` implements `Default` @ `src\lib_no_std\src\sync.rs`
- `SpinLockGuard` implements `Drop` @ `src\lib_no_std\src\sync.rs`
- `SpinLockGuard` implements `Deref` @ `src\lib_no_std\src\sync.rs`
- `ProfilerAllocator` implements `GlobalAlloc` @ `src\userspace\profiler.rs`
- `Shell` implements `Default` @ `src\userspace\shell.rs`
- `PtyState` implements `Default` @ `...\terax-ai-main\src-tauri\src\modules\pty\mod.rs`
- `Session` implements `Drop` @ `...ax-ai-main\src-tauri\src\modules\pty\session.rs`
- `BackgroundProc` implements `Drop` @ `...-main\src-tauri\src\modules\shell\background.rs`
- `ShellState` implements `Default` @ `...erax-ai-main\src-tauri\src\modules\shell\mod.rs`

### 6.3 INHERITS Edges

- `serve_kernel.py::Handler` inherits `http.server.SimpleHTTPRequestHandler`

### 6.4 Kernel Cross-Module Calls (Top 20)

- E:\vmtest\kerneltest1\src\kernel\gpu\theme.rs -> E:\vmtest\kerneltest1\src\kernel\gpu\color.rs: 513 calls
- E:\vmtest\kerneltest1\src\main.rs -> E:\vmtest\kerneltest1\src\kernel\io.rs: 78 calls
- E:\vmtest\kerneltest1\src\kernel\ai_tools.rs -> E:\vmtest\kerneltest1\src\kernel\io.rs: 76 calls
- E:\vmtest\kerneltest1\src\kernel\net.rs -> E:\vmtest\kerneltest1\src\kernel\io.rs: 65 calls
- E:\vmtest\kerneltest1\src\kernel\syscall_ai.rs -> E:\vmtest\kerneltest1\src\kernel\io.rs: 57 calls
- E:\vmtest\kerneltest1\src\userspace\shell.rs -> E:\vmtest\kerneltest1\src\userspace\syscall_shim.rs: 54 calls
- E:\vmtest\kerneltest1\src\arch\idt.rs -> E:\vmtest\kerneltest1\src\kernel\io.rs: 53 calls
- E:\vmtest\kerneltest1\src\userspace\syscall_shim.rs -> E:\vmtest\kerneltest1\src\kernel\syscall.rs: 46 calls
- E:\vmtest\kerneltest1\src\kernel\virtio_net.rs -> E:\vmtest\kerneltest1\src\kernel\io.rs: 37 calls
- E:\vmtest\kerneltest1\src\userspace\shell.rs -> E:\vmtest\kerneltest1\src\kernel\io.rs: 35 calls
- E:\vmtest\kerneltest1\src\kernel\ai_tools.rs -> E:\vmtest\kerneltest1\src\kernel\security.rs: 34 calls
- E:\vmtest\kerneltest1\src\kernel\gpu\vesa.rs -> E:\vmtest\kerneltest1\src\kernel\io.rs: 34 calls
- E:\vmtest\kerneltest1\src\kernel\syscall.rs -> E:\vmtest\kerneltest1\src\kernel\io.rs: 33 calls
- E:\vmtest\kerneltest1\src\kernel\gpu\shell_app.rs -> E:\vmtest\kerneltest1\src\kernel\io.rs: 31 calls
- E:\vmtest\kerneltest1\src\kernel\syscall.rs -> E:\vmtest\kerneltest1\src\kernel\process.rs: 30 calls
- E:\vmtest\kerneltest1\src\kernel\pci.rs -> E:\vmtest\kerneltest1\src\kernel\io.rs: 28 calls
- E:\vmtest\kerneltest1\src\kernel\ai_shell.rs -> E:\vmtest\kerneltest1\src\kernel\io.rs: 26 calls
- E:\vmtest\kerneltest1\src\kernel\disk.rs -> E:\vmtest\kerneltest1\src\kernel\io.rs: 21 calls
- E:\vmtest\kerneltest1\src\kernel\gpu\vt100.rs -> E:\vmtest\kerneltest1\src\kernel\gpu\color.rs: 19 calls
- E:\vmtest\kerneltest1\src\kernel\gpu\widget_block.rs -> E:\vmtest\kerneltest1\src\kernel\gpu\buffer.rs: 19 calls

---

## 7. COMMUNITIES

**Total Communities:** 36

### All Communities (by size)

- **#282: efi-efi** (size: 2485, cohesion: 0.1840, lang: c)
  Key symbols: ... "bios_install", "stbi__get8", "multiboot2_load", "stbi__err"]
- **#295: kernel-stub** (size: 2195, cohesion: 0.4690, lang: rust)
  Key symbols: ...print", "rgb", "println", "handle_command", "syscall_handler"]
- **#296: ui-context** (size: 684, cohesion: 0.2045, lang: tsx)
  Key symbols: ["App", "cn", "fs_grep", "spawn", "useFileTree"]
- **#261: kerneltest1-check** (size: 26, cohesion: 0.4098, lang: bash)
  Key symbols: ...nloader", "get_architecture", "main", "check_help_for", "err"]
- **#280: kerneltest1-packet** (size: 10, cohesion: 0.2899, lang: python)
  Key symbols: ...n", "send_packet", "recv_packet", "g_read_regs", "g_read_reg"]
- **#278: kerneltest1-elf** (size: 6, cohesion: 0.0685, lang: python)
  Key symbols: ...er", "parse_program_headers", "find_note_section", "read_elf"]
- **#279: kerneltest1-elf-parse** (size: 6, cohesion: 0.0641, lang: python)
  Key symbols: ..., "parse_program_headers", "find_section_by_name", "read_elf"]
- **#263: kerneltest1-mb2** (size: 5, cohesion: 0.0000, lang: c)
  Key symbols: ["_start", "mb2_header", "mb2_tag", "boot_info", "calc_checksum"]
- **#274: kerneltest1-drain** (size: 5, cohesion: 0.0476, lang: python)
  Key symbols: ["demo", "host_connect", "send", "drain", "clean"]
- **#275: kerneltest1-drain-clean** (size: 5, cohesion: 0.0526, lang: python)
  Key symbols: ["demo", "host_connect", "send", "drain", "clean"]
- **#292: kerneltest1-read** (size: 5, cohesion: 0.0978, lang: python)
  Key symbols: ["main", "rsp_send_recv", "read_regs", "gdb_connect", "read_mem"]
- **#265: kerneltest1-install** (size: 4, cohesion: 0.0000, lang: bash)
  Key symbols: ["create_iso", "setup_limine", "install_deps", "build_kernel"]
- **#269: kerneltest1-iso** (size: 4, cohesion: 0.0577, lang: python)
  Key symbols: ...ructure", "create_iso_with_python", "main", "download_limine"]
- **#277: kerneltest1-elf-read** (size: 4, cohesion: 0.0606, lang: python)
  Key symbols: ["parse_elf", "main", "read_elf", "write_elf"]
- **#264: kerneltest1-start** (size: 3, cohesion: 0.0000, lang: c)
  Key symbols: ["init", "_start", "init_paging"]
- **#270: kerneltest1-boot** (size: 3, cohesion: 0.0606, lang: python)
  Key symbols: ["main", "create_boot_sector", "create_mbr_image"]
- **#284: kerneltest1-boot-sector** (size: 3, cohesion: 0.0233, lang: python)
  Key symbols: ["main", "create_boot_sector", "create_efi_stub"]
- **#285: kerneltest1-le16** (size: 3, cohesion: 0.0000, lang: python)
  Key symbols: ["le64", "le32", "le16"]
- **#286: kerneltest1-le16-le32** (size: 3, cohesion: 0.0000, lang: python)
  Key symbols: ["le64", "le32", "le16"]
- **#287: kerneltest1-le16-le64** (size: 3, cohesion: 0.0000, lang: python)
  Key symbols: ["le64", "le32", "le16"]
- **#289: kerneltest1-word** (size: 3, cohesion: 0.0000, lang: python)
  Key symbols: ["make_word", "make_dword", "make_qword"]
- **#290: kerneltest1-le16-2** (size: 3, cohesion: 0.0000, lang: python)
  Key symbols: ["le64", "le32", "le16"]
- **#291: kerneltest1-le16-3** (size: 3, cohesion: 0.0000, lang: python)
  Key symbols: ["le64", "le16", "le32"]
- **#262: kerneltest1-strip** (size: 2, cohesion: 0.0000, lang: python)
  Key symbols: ["strip_ansi", "recv_all"]
- **#266: kerneltest1-bootloader** (size: 2, cohesion: 0.0556, lang: python)
  Key symbols: ["create_disk_image", "create_bootloader"]
- **#267: kerneltest1-serial** (size: 2, cohesion: 0.0678, lang: python)
  Key symbols: ["main", "serial_putchar_al"]
- **#268: kerneltest1-iso-image** (size: 2, cohesion: 0.0000, lang: python)
  Key symbols: ["create_iso", "create_iso_image"]
- **#271: kerneltest1-elf-pvh** (size: 2, cohesion: 0.0244, lang: python)
  Key symbols: ["main", "create_elf_with_pvh"]
- **#272: kerneltest1-proper** (size: 2, cohesion: 0.0189, lang: python)
  Key symbols: ["main", "create_proper_pvh_kernel"]
- **#273: kerneltest1-proper-pvh** (size: 2, cohesion: 0.0244, lang: python)
  Key symbols: ["main", "create_proper_pvh_kernel"]
- **#276: kerneltest1-pass** (size: 2, cohesion: 0.0000, lang: bash)
  Key symbols: ["fail", "pass"]
- **#281: kerneltest1-pvh** (size: 2, cohesion: 0.0256, lang: python)
  Key symbols: ["inject_pvh_note", "create_pvh_note"]
- **#283: kerneltest1-32bit** (size: 2, cohesion: 0.0417, lang: python)
  Key symbols: ["create_32bit_boot_sector", "main"]
- **#288: kerneltest1-fat12** (size: 2, cohesion: 0.0217, lang: python)
  Key symbols: ["create_fat12_image", "main"]
- **#293: scripts-load** (size: 2, cohesion: 0.0227, lang: python)
  Key symbols: ["main", "load_bytes"]
- **#294: kerneltest1-handler** (size: 2, cohesion: 0.2500, lang: python)
  Key symbols: ["Handler", "log_message"]

### Community Analysis

1. **Three dominant communities** account for ~92% of all nodes:
   - **efi-efi** (Limine, C, 2,485 nodes) - low cohesion (0.18)
   - **kernel-stub** (src/, Rust, 2,195 nodes) - moderate cohesion (0.47)
   - **ui-context** (TeraX, TSX, 684 nodes) - low cohesion (0.20)
2. **Kernel has highest cohesion** (0.4690) among major communities
3. **33 smaller communities** are standalone Python/Bash utilities - tooling sprawl

---

## 8. LARGE FUNCTIONS

### Function Size Distribution

- 1-9 lines: 1754 functions
- 10-29 lines: 1314 functions
- 30-49 lines: 302 functions
- 50-99 lines: 246 functions
- 100-199 lines: 95 functions
- 200+ lines: 32 functions

### Top 30 Largest Functions

1. **...2\common\protos\limine.c::limine_load** (1323 lines, c)
   Out: 284, In: 1 | `limine-10.8.2\common\protos\limine.c`
2. **...\protos\multiboot2.c::multiboot2_load** (950 lines, c)
   Out: 139, In: 1 | `limine-10.8.2\common\protos\multiboot2.c`
3. **...in\terax-ai-main\src\app\App.tsx::App** (704 lines, tsx)
   Out: 237, In: 2 | `...ai-main\terax-ai-main\src\app\App.tsx`
4. **...ne-10.8.2\host\limine.c::bios_install** (536 lines, c)
   Out: 158, In: 2 | `limine-10.8.2\host\limine.c`
5. **...term\src\flanterm.c::unicode_to_cp437** (469 lines, c)
   Out: 0, In: 2 | `limine-10.8.2\flanterm\src\flanterm.c`
6. **...rc\flanterm.c::control_sequence_parse** (459 lines, c)
   Out: 67, In: 2 | `limine-10.8.2\flanterm\src\flanterm.c`
7. **...\protos\multiboot1.c::multiboot1_load** (453 lines, c)
   Out: 94, In: 1 | `limine-10.8.2\common\protos\multiboot1.c`
8. **src\kernel\syscall.rs::syscall_handler** (423 lines, rust)
   Out: 178, In: 47 | `src\kernel\syscall.rs`
9. **...plorer\FileExplorer.tsx::FileExplorer** (396 lines, tsx)
   Out: 71, In: 2 | `...src\modules\explorer\FileExplorer.tsx`
10. **...rspace\shell.rs::Shell.handle_command** (393 lines, rust)
   Out: 224, In: 3 | `src\userspace\shell.rs`
11. **...10.8.2\common\lib\gterm.c::gterm_init** (392 lines, c)
   Out: 65, In: 1 | `limine-10.8.2\common\lib\gterm.c`
12. **...on\lib\elf.c::elf64_apply_relocations** (388 lines, c)
   Out: 30, In: 3 | `limine-10.8.2\common\lib\elf.c`
13. **...common\protos\linux_x86.c::linux_load** (371 lines, c)
   Out: 64, In: 1 | `limine-10.8.2\common\protos\linux_x86.c`
14. **....2\common\menu.c::config_entry_editor** (364 lines, c)
   Out: 99, In: 3 | `limine-10.8.2\common\menu.c`
15. **...nterm_backends\fb.c::flanterm_fb_init** (347 lines, c)
   Out: 48, In: 1 | `...2\flanterm\src\flanterm_backends\fb.c`
16. **...e-10.8.2\flanterm\src\flanterm.c::sgr** (314 lines, c)
   Out: 35, In: 2 | `limine-10.8.2\flanterm\src\flanterm.c`
17. **src\main.rs::kernel_main** (304 lines, rust)
   Out: 136, In: 1 | `src\main.rs`
18. **src\arch\idt.rs::isr_dispatch** (286 lines, rust)
   Out: 116, In: 1 | `src\arch\idt.rs`
19. **src\userspace\shell.rs::Shell.cmd_edit** (269 lines, rust)
   Out: 91, In: 2 | `src\userspace\shell.rs`
20. **...\lib\composer.tsx::AiComposerProvider** (267 lines, tsx)
   Out: 31, In: 2 | `...-main\src\modules\ai\lib\composer.tsx`
21. **limine-10.8.2\common\lib\pe.c::pe64_load** (252 lines, c)
   Out: 27, In: 1 | `limine-10.8.2\common\lib\pe.c`
22. **....8.2\common\lib\config.c::init_config** (244 lines, c)
   Out: 42, In: 3 | `limine-10.8.2\common\lib\config.c`
23. **%TEMP%rustup-init.sh::get_architecture** (238 lines, bash)
   Out: 33, In: 3 | `%TEMP%rustup-init.sh`
24. **...er\FileTreeNode.tsx::FileTreeNodeImpl** (233 lines, tsx)
   Out: 49, In: 2 | `...src\modules\explorer\FileTreeNode.tsx`
25. **...e-10.8.2\common\lib\elf.c::elf64_load** (224 lines, c)
   Out: 35, In: 1 | `limine-10.8.2\common\lib\elf.c`
26. **...erminalSession.ts::useTerminalSession** (223 lines, typescript)
   Out: 73, In: 2 | `...es\terminal\lib\useTerminalSession.ts`
27. **...i-elements\tool.tsx::renderToolOutput** (213 lines, tsx)
   Out: 20, In: 2 | `...n\src\components\ai-elements\tool.tsx`
28. **...components\AgentRunBridge.tsx::Bridge** (205 lines, tsx)
   Out: 41, In: 2 | `...ules\ai\components\AgentRunBridge.tsx`
29. **...ommon\lib\stb_image.h::stbi__tga_load** (204 lines, c)
   Out: 47, In: 2 | `limine-10.8.2\common\lib\stb_image.h`
30. **src\kernel\syscall.rs::do_fork** (203 lines, rust)
   Out: 62, In: 4 | `src\kernel\syscall.rs`

### Oversized Function Analysis

1. **syscall_handler** (423 lines, 178 out): Largest Rust function; massive dispatch switch. Decompose into per-syscall handlers.
2. **Shell.handle_command** (393 lines, 224 out): Monolithic match statement. Extract each command into separate module.
3. **kernel_main** (304 lines, 136 out): Decompose into named initialization phases.
4. **isr_dispatch** (286 lines, 116 out): Split by interrupt vector for maintainability.
5. **do_fork** (203 lines, 62 out): Complex but manageable; deep dependency on memory/scheduler/context.

---

## CRITICAL ARCHITECTURAL FINDINGS

### 1. TEST COVERAGE EMERGENCY
- **98.93% of the codebase is UNTESTED** (5459 untested vs 59 tested)
- Security-critical functions (find_secret, find_session) have risk score 0.85 with zero tests
- Only scheduler_ai.rs (313 test relationships) has meaningful coverage

### 2. GOD FUNCTIONS
- 675 functions exceed 30 lines (18% of all functions)
- 32 functions exceed 200 lines
- syscall_handler (423), handle_command (393), kernel_main (304) most concerning

### 3. SINGLE POINTS OF FAILURE
- early_print called by 572 functions - serial I/O bug blinds entire kernel
- syscall_handler sole kernel/userspace gateway (178 outgoing calls)
- kmalloc/kfree only heap allocators, no fallback

### 4. SCHEDULER COMPLEXITY
- AiBatchScheduler accounts for 6 of top 17 bridge nodes
- Tight gang scheduling coupling could propagate failures

### 5. TOOLING SPRAWL
- 33 of 36 communities are small Python/Bash utilities (2-26 nodes)
- ~93 Python files at root serve as one-off scripts
- Consider consolidating into tools/ or scripts/

### 6. THREE-SYSTEM ARCHITECTURE
- Three distinct systems (kernel, bootloader, terminal UI) in one repo
- No cross-system edges - clean boundaries
- Shared patterns (secrets management) could create hidden coupling

---

*Report generated by codebase graph analysis against .code-review-graph/graph.db (635 files, 6,153 nodes, 35,401 edges).*