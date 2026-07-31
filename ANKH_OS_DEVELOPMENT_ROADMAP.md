# ANKH OS — Complete Development Roadmap
## From Hobby Kernel to Production Operating System

**Generated**: 2026-07-25
**Current State**: ~25% complete (GUI shell, basic syscalls, RAMFS, ELF loader)
**Target**: Full POSIX-like OS with networking, browser, GNU utilities

---

## PHASE 0: Critical Fixes (Week 1-2)

### 0.1 Uncomment & Fix ATA Driver
- **File**: `src/kernel/disk.rs` (currently disabled in main.rs)
- **Why**: Without disk I/O, nothing persists across reboots
- **Tasks**:
  - Enable ATA PIO mode reads/writes
  - Add IRQ14/IRQ15 handlers for primary/secondary IDE
  - Implement LBA28 sector read/write
  - Add 400ns delay after ATA commands (polling timeout)
  - Test with QEMU `-drive file=disk.img,format=raw`

### 0.2 Fix Heap Allocator
- **File**: `src/kernel/heap.rs`
- **Why**: Current heap is a single 4MB block with no free/realloc
- **Tasks**:
  - Implement best-fit or buddy allocator
  - Add `kmalloc()`, `kfree()`, `krealloc()`
  - Add heap statistics tracking
  - Implement stack overflow guard pages

### 0.3 Fix Process Scheduler
- **File**: `src/kernel/scheduler.rs`
- **Why**: Cooperative scheduling means one busy loop kills everything
- **Tasks**:
  - Implement timer-driven preemptive context switches (IRQ0)
  - Add process states: Running, Ready, Blocked, Zombie
  - Implement `sleep()` / `waitpid()`
  - Add round-robin with time slices (10ms)
  - Fix context switch to save/restore all registers properly

---

## PHASE 1: Filesystem & Storage (Week 3-6)

### 1.1 Block Device Layer
- **New file**: `src/kernel/blockdev.rs`
- **Interface**: `trait BlockDevice { fn read_sectors(&self, lba: u64, count: u32, buf: &mut [u8]); fn write_sectors(&self, ...); }`
- **Implementations**: ATA, VirtIO-blk, RAM disk

### 1.2 FAT32 Filesystem
- **New file**: `src/kernel/fs/fat32.rs`
- **Reference**: [FAT32 Specification](https://www.microsoft.com/en-us/download/details.aspx?id=20146)
- **Tasks**:
  - BPB (BIOS Parameter Block) parsing
  - FAT table read/write
  - Directory entry handling (8.3 + LFN)
  - Cluster chain traversal
  - File create/delete/rename
  - Directory create/delete
  - Mount/umount API
  - Cache layer (read-ahead, write-back)

### 1.3 Virtual Filesystem (VFS) Layer
- **File**: `src/kernel/vfs.rs` (exists but stub)
- **Tasks**:
  - Mount points (`/`, `/mnt/usb`, etc.)
  - File descriptor table per process
  - `open()`, `read()`, `write()`, `close()`, `lseek()`
  - `stat()`, `fstat()`, `lstat()`
  - `mkdir()`, `rmdir()`, `unlink()`, `rename()`
  - Symlink support
  - File permissions (rwx for owner/group/other)

### 1.4 RAMFS Enhancement
- **File**: `src/kernel/ramfs.rs`
- **Tasks**:
  - Support file creation/deletion in RAM
  - Persistent RAMFS (save to disk on shutdown)
  - tmpfs mount for `/tmp`

---

## PHASE 2: Process Management (Week 7-10)

### 2.1 Real fork()/exec()
- **File**: `src/kernel/syscall.rs`
- **Tasks**:
  - `fork()`: Copy-on-write page tables, duplicate file descriptors
  - `execve()`: Load ELF, set up new address space, jump to entry
  - `wait()`/`waitpid()`: Block until child exits
  - `exit()`: Clean up resources, notify parent, become zombie
  - `getpid()`, `getppid()`, `getuid()`, `getgid()`

### 2.2 Signal Handling
- **New file**: `src/kernel/signal.rs`
- **Tasks**:
  - Signal numbers: SIGINT(2), SIGTERM(15), SIGKILL(9), SIGSEGV(11), SIGALRM(14)
  - `kill(pid, sig)`, `signal(sig, handler)`, `sigaction()`
  - Signal delivery on context switch return
  - Default handlers: SIGINT→exit, SIGKILL→force kill, SIGSEGV→core dump
  - Pending signal mask per process

### 2.3 Process Isolation
- **File**: `src/kernel/paging.rs`
- **Tasks**:
  - Per-process page tables (already partially done)
  - Ring 3 mode transition (already exists in context.rs)
  - User-mode memory isolation (no kernel page access)
  - Stack canaries for overflow detection
  - W^X enforcement (no execute on writable pages)

### 2.4 Real init (PID 1)
- **New file**: `src/userspace/init.rs`
- **Tasks**:
  - Reap zombie processes
  - Spawn getty/login shells
  - Handle SIGCHLD
  - System service management (mount /proc, /sys, /dev)
  - Graceful shutdown on SIGTERM

---

## PHASE 3: GNU Core Utilities (Week 11-16)

### 3.1 Shell Enhancement
- **File**: `src/userspace/shell.rs`
- **Tasks**:
  - Pipe support (`cmd1 | cmd2`) — already has `handle_pipe`
  - Redirection: `>`, `>>`, `<`, `2>`, `&>`
  - Background jobs: `cmd &`
  - Job control: `fg`, `bg`, `jobs`
  - Tab completion
  - Command history (already exists, needs persistence)
  - Environment variables: `export`, `env`, `unset`
  - Quoting: single, double, backslash
  - Glob expansion: `*.txt`, `?.c`

### 3.2 Core GNU Utilities (Implement in Rust, no_std)

| Priority | Utility | Description | Difficulty |
|----------|---------|-------------|------------|
| P0 | `ls` | List directory contents with flags (-l, -a, -h) | Easy |
| `cat` | Display file contents | Easy |
| `echo` | Print text (already exists) | Done |
| `cp` | Copy files | Easy |
| `mv` | Move/rename files | Easy |
| `rm` | Remove files/dirs | Easy |
| `mkdir` | Create directories | Easy |
| `rmdir` | Remove directories | Easy |
| `touch` | Create empty file | Easy |
| `chmod` | Change permissions | Easy |
| `chown` | Change ownership | Easy |
| `pwd` | Print working directory | Easy |
| `cd` | Change directory (shell builtin) | Done |
| `clear` | Clear terminal | Done |
| P1 | `grep` | Search text with regex | Medium |
| `find` | Find files by name/size/date | Medium |
| `sed` | Stream editor | Medium |
| `awk` | Pattern scanning (simplified) | Hard |
| `sort` | Sort lines | Easy |
| `uniq` | Remove duplicates | Easy |
| `wc` | Word/line/char count | Easy |
| `head` | Show first N lines | Easy |
| `tail` | Show last N lines | Easy |
| `cut` | Cut columns | Easy |
| `tr` | Translate characters | Easy |
| `tee` | Write to file and stdout | Easy |
| `xargs` | Build command from stdin | Medium |
| P2 | `tar` | Archive files | Medium |
| `gzip`/`gunzip` | Compression | Hard |
| `bzip2` | Compression | Hard |
| `zip`/`unzip` | ZIP archives | Medium |
| `diff`/`patch` | File comparison | Medium |
| `tee` | Write to multiple outputs | Easy |
| `date` | Show/set date | Easy (show done) |
| `cal` | Calendar | Easy |
| `expr` | Evaluate expressions | Easy |
| `test`/`[` | Conditional expressions | Medium |
| `true`/`false` | Exit codes | Easy |
| `yes` | Repeat string | Easy |
| `seq` | Print number sequence | Easy |

### 3.3 Text Processing
- **`grep`**: Basic regex with `-i`, `-v`, `-c`, `-n`, `-r` flags
- **`sed`**: `s/old/new/g`, `d`, `p` commands at minimum
- **`awk`**: `$1`, `$2` field access, `NR`, `NF` variables, `{print}`, basic patterns
- **`sort`**: `-n` numeric, `-r` reverse, `-k` key, `-u` unique
- **`cut`**: `-d` delimiter, `-f` fields

### 3.4 System Utilities
- **`ps`**: Show process list (already stub, needs real implementation)
- **`top`/`htop`**: Interactive process monitor
- **`df`**: Disk usage (needs real filesystem)
- **`du`**: Directory size
- **`free`**: Memory usage (already stub)
- **`mount`/`umount`**: Filesystem mounting
- **`fdisk`/`parted`**: Disk partitioning
- **`mkfs`**: Format filesystems
- **`lsblk`**: Block device listing
- **`lspci`**: PCI device listing (already partial)
- **`lsusb`**: USB device listing
- **`lsmod`**: Module listing (when modules are implemented)
- **`dmesg`**: Kernel message buffer
- **`journalctl`**: System log (when logging is implemented)
- **`hostname`**: Show/set hostname
- **`uname`**: System information (already exists)
- **`uptime`**: System uptime (already exists)
- **`whoami`**: Current user (already exists)
- **`id`**: User/group IDs
- **`groups`**: Group membership
- **`su`/`sudo`**: Switch user / escalate privileges
- **`login`/`logout`**: Session management
- **`passwd`**: Change password
- **`crontab`**: Scheduled tasks
- **`at`**: One-shot scheduled tasks
- **`nohup`**: Run command immune to hangups
- **`screen`/`tmux`**: Terminal multiplexers (advanced)

---

## PHASE 4: Networking Stack (Week 17-22)

### 4.1 VirtIO NIC Driver
- **File**: `src/kernel/virtio_net.rs` (exists, needs completion)
- **Tasks**:
  - Initialize VirtIO device (negotiate features)
  - Set up TX/RX virtqueues
  - Allocate DMA-capable buffers
  - Implement interrupt handler for TX/RX completion
  - MAC address retrieval
  - MTU negotiation (1500 default)

### 4.2 Ethernet Layer
- **New file**: `src/kernel/net/ethernet.rs`
- **Tasks**:
  - Ethernet frame send/receive
  - MAC address filtering
  - ARP protocol (RFC 826)
  - ARP cache with timeout

### 4.3 IP Layer
- **New file**: `src/kernel/net/ip.rs`
- **Tasks**:
  - IPv4 header parsing/construction
  - IP fragmentation and reassembly
  - Checksum calculation
  - Routing table (default gateway)
  - TTL management

### 4.4 ICMP
- **New file**: `src/kernel/net/icmp.rs`
- **Tasks**:
  - Echo request/reply (ping)
  - Destination unreachable
  - Time exceeded

### 4.5 UDP
- **New file**: `src/kernel/net/udp.rs`
- **Tasks**:
  - UDP datagram send/receive
  - Checksum calculation
  - Socket binding (port numbers)

### 4.6 TCP
- **New file**: `src/kernel/net/tcp.rs`
- **Tasks**:
  - Three-way handshake (SYN, SYN-ACK, ACK)
  - Data transfer with sequence numbers
  - Acknowledgments and retransmission
  - Flow control (window size)
  - Connection teardown (FIN, FIN-ACK)
  - TIME_WAIT state
  - Nagle's algorithm (optional)

### 4.7 Socket API
- **New file**: `src/kernel/net/socket.rs`
- **Syscalls**: `socket()`, `bind()`, `listen()`, `accept()`, `connect()`, `send()`, `recv()`, `sendto()`, `recvfrom()`, `close()`
- **BSD socket compatibility** where possible

### 4.8 DNS Resolver
- **New file**: `src/kernel/net/dns.rs`
- **Tasks**:
  - UDP DNS client (port 53)
  - A record queries
  - Name compression parsing
  - Recursive resolution via configured nameserver
  - Simple cache

### 4.9 DHCP Client
- **New file**: `src/kernel/net/dhcp.rs`
- **Tasks**:
  - DISCOVER/OFFER/REQUEST/ACK protocol
  - IP address, netmask, gateway, DNS server negotiation
  - Lease renewal

---

## PHASE 5: Userspace Programs (Week 23-30)

### 5.1 /bin/sh (Enhanced)
- Already exists, needs pipe/redirection/job control

### 5.2 /bin/init
- PID 1 process manager

### 5.3 /bin/getty
- Login prompt, authentication

### 5.4 /bin/login
- User authentication, session setup

### 5.5 /bin/su
- Switch user

### 5.6 /bin/sudo
- Privilege escalation

### 5.7 /sbin/mount
- Filesystem mounting

### 5.8 /sbin/fdisk
- Disk partitioning

### 5.9 /sbin/mkfs.fat
- FAT32 formatting

### 5.10 /usr/bin/*
- All the GNU utilities from Phase 3

---

## PHASE 6: Built-in Web Browser (Week 31-40)

### 6.1 HTTP Client
- **New file**: `src/kernel/net/http.rs`
- **Tasks**:
  - HTTP/1.1 GET/POST request construction
  - Response parsing (status line, headers, body)
  - Chunked transfer encoding
  - Content-Length handling
  - Redirect following (301, 302, 307, 308)
  - Connection keep-alive
  - TLS/SSL (initially skip, add later)

### 6.2 HTML Parser
- **New file**: `src/kernel/browser/html.rs`
- **Tasks**:
  - HTML5 tag tokenizer
  - DOM tree construction
  - Tag matching (html, head, body, div, p, a, img, etc.)
  - Attribute parsing (href, src, class, id)
  - Text node extraction
  - Comment handling
  - Doctype detection
  - Self-closing tags (br, hr, img, input)

### 6.3 CSS Parser (Minimal)
- **New file**: `src/kernel/browser/css.rs`
- **Tasks**:
  - Selectors: type, class, id, descendant
  - Properties: color, background-color, font-size, margin, padding, border, display, text-align
  - Units: px, em, %
  - Cascade basics (specificity)
  - Media queries: `screen` only

### 6.4 Layout Engine (Minimal)
- **New file**: `src/kernel/browser/layout.rs`
- **Tasks**:
  - Block layout (div, p, h1-h6)
  - Inline layout (span, a, strong, em)
  - Box model (margin, padding, border)
  - Text wrapping
  - Scrollable viewport
  - Absolute/relative positioning (basic)

### 6.5 Renderer
- **New file**: `src/kernel/browser/render.rs`
- **Tasks**:
  - Render DOM tree to framebuffer
  - Text rendering with font (already have 8x16)
  - Background colors
  - Text colors
  - Borders
  - Scrolling
  - Hyperlink highlighting
  - Image placeholder (alt text)

### 6.6 URL Bar & Navigation
- **New file**: `src/kernel/browser/ui.rs`
- **Tasks**:
  - URL input field
  - Back/forward buttons
  - Refresh button
  - Loading indicator
  - Page title display

### 6.7 Browser Commands
- **New command**: `browse <url>` or `http <url>`
- Opens the built-in browser to the specified URL
- Renders the page in the console area

---

## PHASE 7: Security (Week 41-46)

### 7.1 Capability Security
- **File**: `src/kernel/capability.rs` (exists, mostly stubs)
- **Tasks**:
  - Real capability tokens per process
  - Capability checks on syscalls
  - Capability inheritance on fork
  - Capability dropping (privilege de-escalation)

### 7.2 Memory Protection
- **Tasks**:
  - NX bit enforcement (no execute on stack/heap)
  - ASLR (randomize kernel and user base addresses)
  - Stack canaries (detect buffer overflows)
  - Guard pages (unmapped page before stack)

### 7.3 Audit Logging
- **New file**: `src/kernel/audit.rs`
- **Tasks**:
  - Syscall logging with timestamps
  - Failed access attempts
  - Process creation/destruction events
  - File access logging
  - Ring buffer in kernel memory

### 7.4 Seccomp (Optional)
- **Tasks**:
  - Whitelist of allowed syscalls per process
  - Kill process on violation

---

## PHASE 8: Advanced Features (Week 47-56)

### 8.1 SMP (Symmetric Multiprocessing)
- **File**: `src/kernel/smp.rs`
- **Tasks**:
  - AP (Application Processor) startup via INIT-SIPI-SIPI
  - Per-CPU data structures
  - Lock-free data structures or spinlocks
  - Inter-processor interrupts (IPI)
  - Load balancing

### 8.2 ACPI
- **New file**: `src/kernel/acpi.rs`
- **Tasks**:
  - RSDP/XSDT discovery
  - ACPI table parsing (FADT, MADT, etc.)
  - Proper shutdown (power management)
  - Proper reboot
  - Sleep/suspend states

### 8.3 USB Stack
- **New file**: `src/kernel/usb/`
- **Tasks**:
  - UHCI/OHCI/EHCI host controller driver
  - USB device enumeration
  - HID class (keyboard, mouse — currently PS/2 only)
  - Mass storage class (USB drives)
  - Hub support

### 8.4 Sound
- **New file**: `src/kernel/sound/`
- **Tasks**:
  - AC97 or Intel HDA codec
  - PCM playback
  - Mixer controls
  - `/dev/dsp` or `/dev/audio`

### 8.5 Window Manager (Advanced)
- **New file**: `src/kernel/wm/`
- **Tasks**:
  - Multiple overlapping windows
  - Window dragging/resizing
  - Title bars with close/minimize/maximize
  - Taskbar with running apps
  - Desktop icons
  - Alt+Tab switching

### 8.6 Package Manager
- **New file**: `src/kernel/pkg/`
- **Tasks**:
  - Package format (tar.gz with metadata)
  - Repository index
  - `pkg install`, `pkg remove`, `pkg update`
  - Dependency resolution
  - Checksum verification

---

## PHASE 9: Development Tools (Week 57-62)

### 9.1 Compiler Integration
- **Tasks**:
  - Bundle a cross-compiler (GCC or LLVM/Clang)
  - `cc` command for compiling C programs
  - `rustc` for Rust programs (if toolchain available)
  - Make/build system

### 9.2 Debugger
- **Tasks**:
  - GDB stub (GDB remote serial protocol)
  - Breakpoints (int3)
  - Single stepping
  - Register/memory inspection
  - Stack traces

### 9.3 Text Editor
- **New file**: `src/userspace/editor.rs`
- **Tasks**:
  - Nano-like line editor
  - Syntax highlighting (basic)
  - File open/save
  - Search and replace
  - Undo/redo

### 9.4 Package System
- Git client (clone, pull, commit, push)
- Make/CMake build system
- Python interpreter (micropython?)
- Node.js (duktape or quickjs)

---

## PHASE 10: Polish & Distribution (Week 63-70)

### 10.1 Installer
- Bootable USB creation tool
- Disk partitioning wizard
- Filesystem formatting
- GRUB installation

### 10.2 Documentation
- Man pages for all utilities
- API documentation for syscalls
- Developer guide
- User guide

### 10.3 Theming
- Theme engine for desktop
- Icon themes
- Font rendering (TrueType/WOFF)
- Cursor themes

### 10.4 Accessibility
- Screen reader support
- High contrast mode
- Keyboard navigation
- Font scaling

---

## Quick Reference: What to Implement First

```
Week 1-2:   ATA driver, heap fix, preemptive scheduler
Week 3-6:   FAT32, VFS with real open/read/write/close
Week 7-10:  fork(), exec(), signals, init
Week 11-16: ls, cat, cp, mv, rm, grep, find, sed, sort
Week 17-22: VirtIO NIC, TCP/IP stack, sockets
Week 23-30: /bin/sh pipes, login, mount, all utilities
Week 31-40: HTTP client, HTML/CSS parser, simple renderer
Week 41-46: Capabilities, memory protection, audit
Week 47-56: SMP, ACPI, USB, sound
Week 57-62: Compiler, debugger, editor
Week 63-70: Installer, docs, theming
```

---

## Key Technical Decisions Needed

1. **Memory model**: 4-level paging (already done) vs. 5-level
2. **Scheduling**: CFS (Linux-style) vs. MLFQ vs. Real-time hybrid
3. **Networking**: Custom TCP/IP vs. lwIP vs. minimal implementation
4. **Filesystem**: FAT32 first, then ext2/3/4, or custom?
5. **Browser**: Full HTML5 vs. HTML 4.01 subset
6. **Security**: Capability-based (current) vs. DAC (Unix) vs. MAC (SELinux-like)
7. **Shell**: POSIX sh compatible vs. custom syntax

---

## Estimated Timeline

| Phase | Duration | Milestone |
|-------|----------|-----------|
| 0 | 2 weeks | Can persist files across reboot |
| 1 | 4 weeks | Real filesystem with files |
| 2 | 4 weeks | Multiple processes with isolation |
| 3 | 6 weeks | All core GNU utilities |
| 4 | 6 weeks | TCP/IP networking |
| 5 | 8 weeks | Full userspace environment |
| 6 | 10 weeks | Working web browser |
| 7 | 6 weeks | Security hardening |
| 8 | 10 weeks | SMP, ACPI, USB, sound |
| 9 | 6 weeks | Dev tools |
| 10 | 8 weeks | Polish & distribution |
| **Total** | **~60 weeks** | **Production OS** |

---

*This roadmap represents approximately 15,000-20,000 lines of new Rust code across ~200 new source files. The existing codebase is approximately 3,743 functions across 635 files.*
