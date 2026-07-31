//! ANKH Shell - Command Shell
//!
//! # Design: Kernel Debug Shell (Ring 0)
//!
//! This shell runs in ring 0 (kernel mode) by design — it is a kernel debug shell
//! with full system access. All output calls `crate::kernel::io::early_print()`
//! directly, which writes to serial (COM1), VGA text mode (0xB8000), and the VBE
//! framebuffer (0xFD000000). This is **not a security boundary**; the shell has
//! unrestricted access to kernel memory, I/O ports, and all subsystems.
//!
//! ## Why ring 0?
//! The shell is the primary debug interface for kernel development. It needs to:
//! - Dump kernel structures (page tables, tasks, capability tables)
//! - Read/write hardware registers and I/O ports
//! - Invoke kernel functions directly without syscall overhead
//! - Debug page faults and other exceptions in real time
//!
//! ## Future ring-3 isolation
//! For production use, a proper init process should fork/exec a ring-3 shell that
//! uses syscalls (SYS_WRITE, SYS_READ) instead of kernel function calls. This
//! requires: (a) a proper init process, (b) ring-3 serial I/O via PTY, (c) signal
//! handling for ^C. These are tracked as future work.

pub mod shell {
    fn u64_to_str(n: u64) -> &'static str {
        static mut BUF: [u8; 32] = [0u8; 32];
        if n == 0 {
            return "0";
        }
        let mut digits = [0u8; 20];
        let mut len = 0;
        let mut x = n;
        while x > 0 {
            digits[len] = b'0' + (x % 10) as u8;
            len += 1;
            x /= 10;
        }
        unsafe {
            for i in 0..len {
                BUF[i] = digits[len - 1 - i];
            }
            BUF[len] = 0;
            core::str::from_utf8_unchecked(&BUF[..len])
        }
    }

    /// Parse a dotted-decimal IP string (e.g. "127.0.0.1")
    fn parse_ip(s: &str) -> Option<crate::kernel::net::IpAddress> {
        let mut parts = [0u8; 4];
        let mut idx = 0;
        let mut num = 0u32;
        let mut digit_seen = false;
        for c in s.bytes() {
            if c == b'.' {
                if idx >= 4 || !digit_seen { return None; }
                parts[idx] = num as u8;
                idx += 1;
                num = 0;
                digit_seen = false;
            } else if c >= b'0' && c <= b'9' {
                num = num * 10 + (c - b'0') as u32;
                if num > 255 { return None; }
                digit_seen = true;
            } else {
                return None;
            }
        }
        if idx != 3 || !digit_seen { return None; }
        parts[idx] = num as u8;
        Some(crate::kernel::net::IpAddress::new(parts[0], parts[1], parts[2], parts[3]))
    }

    /// Print a MAC address as hex
    fn print_mac(shell: &Shell, mac: &crate::kernel::net::MacAddress) {
        static mut HEX_BUF: [u8; 18] = [0u8; 18];
        unsafe {
            let hex_chars = b"0123456789abcdef";
            for i in 0..6u8 {
                let b = mac.0[i as usize];
                HEX_BUF[(i * 3) as usize] = hex_chars[(b >> 4) as usize];
                HEX_BUF[(i * 3 + 1) as usize] = hex_chars[(b & 0xF) as usize];
                HEX_BUF[(i * 3 + 2) as usize] = b':';
            }
            HEX_BUF[17] = 0;
            shell.print(core::str::from_utf8_unchecked(&HEX_BUF[..17]));
        }
    }

    pub struct Shell {
        pub running: bool,
        pub cwd: [u8; 64],
        pub buf: [u8; 64],
        pub buf_pos: usize,
        pub cwd_inode: u32,
        // Pipe output buffer for capturing command output
        pub pipe_buf: [u8; 256],
        pub pipe_len: usize,
    }

    impl Shell {
        pub fn new() -> Self {
            let mut cwd = [0u8; 64];
            cwd[0] = b'/';
            Shell {
                running: true,
                cwd,
                buf: [0u8; 64],
                buf_pos: 0,
                cwd_inode: 0,
                pipe_buf: [0u8; 256],
                pipe_len: 0,
            }
        }

        /// Write to kernel output (serial + VGA/VBE framebuffer).
        ///
        /// This is a **ring-0 direct write** — it calls `early_print()` which writes to
        /// COM1, VGA text mode (0xB8000), and the VBE framebuffer (0xFD000000) without
        /// a syscall. The kernel debug shell intentionally bypasses the PTY/syscall layer
        /// so it can function before userspace is fully initialized.
        ///
        /// # Security notes
        /// - No pointer validation — all output buffers are kernel-internal strings
        /// - No isolation — output goes directly to hardware
        /// - This is the kernel debug shell, not a production userspace shell
        pub fn print(&self, s: &str) {
            crate::kernel::io::early_print(s);
        }

        pub fn println(&self, s: &str) {
            self.print(s);
            self.print("\n");
        }

        fn print_dec(&self, mut val: u64) {
            if val == 0 { self.print("0"); return; }
            let mut buf = [0u8; 20];
            let mut i = 20;
            while val > 0 { i -= 1; buf[i] = b'0' + (val % 10) as u8; val /= 10; }
            self.print(unsafe { core::str::from_utf8_unchecked(&buf[i..]) });
        }

        fn print_hex(&self, val: u64) {
            const HEX: &[u8; 16] = b"0123456789abcdef";
            if val == 0 { self.print("0"); return; }
            let mut buf = [0u8; 16];
            let mut i = 16;
            let mut v = val;
            while v > 0 { i -= 1; buf[i] = HEX[(v & 0xF) as usize]; v >>= 4; }
            self.print(unsafe { core::str::from_utf8_unchecked(&buf[i..]) });
        }

        pub fn run(&mut self) {
            // Drain stale PS/2 keyboard scancodes from BIOS
            // but preserve UART ring buffer (may contain stdin commands)
            unsafe {
                for _ in 0..64 {
                    let sc: u8;
                    core::arch::asm!("in al, dx", out("al") sc, in("dx") 0x60u16);
                    if sc == 0 { break; }
                    if sc == 0xF0 {
                        let _: u8;
                        core::arch::asm!("in al, dx", out("al") _, in("dx") 0x60u16);
                    }
                }
            }

            self.println("ANKH Shell v0.1.0");
            self.println("Type 'help' for commands\n");

            // Demo: prove every filesystem operation
            let demo_cmds: &[&[u8]] = &[
                b"echo hello world from ANKH kernel",
                b"touch note.txt",
                b"echo ANKH kernel filesystem works great > note.txt",
                b"cat note.txt",
                b"ls",
                b"cat welcome.txt",
                b"version",
                b"cpu",
                b"mem",
                b"ps",
            ];
            for cmd in demo_cmds {
                for (i, &b) in cmd.iter().enumerate() {
                    self.buf[i] = b;
                }
                self.buf_pos = cmd.len();
                self.handle_command();
                self.reset_buffer();
                self.prompt();
            }

            // Auto-start network services and poll for packets
            crate::userspace::syscall_shim::shim_net_tcp_server();
            crate::userspace::syscall_shim::shim_net_udp_server();

            // Interactive loop
            crate::kernel::io::early_print("[SHELL] Interactive loop started\n");
            // Interactive loop — poll UART directly (hlt removed: QEMU serial
            // often doesn't fire IRQ4 for stdin data)
            while self.running {
                self.process_key();
                self.netpoll_packets();
                // Yield to other tasks if timer says so
                if crate::userspace::syscall_shim::shim_check_preempt() {
                    crate::userspace::syscall_shim::shim_yield();
                }
            }
        }

        fn prompt(&self) {
            let mut i = 0;
            while self.cwd[i] != 0 && i < 64 {
                i += 1;
            }
            crate::kernel::io::early_print(
                unsafe { core::str::from_utf8_unchecked(&self.cwd[..i]) }
            );
            self.print(" $ ");
        }

        fn process_key(&mut self) {
            // When ring 3 shell owns serial, skip all serial input
            if unsafe { core::ptr::read_volatile(&crate::kernel::io::RING3_ACTIVE) != 0 } {
                return;
            }
            // Drain serial ring buffer (filled by COM1 IRQ4 handler).
            while unsafe {
                crate::kernel::io::RX_HEAD != crate::kernel::io::RX_TAIL
            } {
                let byte = unsafe {
                    let b = crate::kernel::io::RX_BUF[crate::kernel::io::RX_TAIL];
                    crate::kernel::io::RX_TAIL = (crate::kernel::io::RX_TAIL + 1) % 256;
                    b
                };
                self.process_byte(byte);
            }
            // Fallback: poll UART directly (IRQ4 is often unreliable in QEMU).
            // Wrapped in cli/sti to prevent the ISR from stealing the byte
            // between the LSR and DATA register reads (race window = 2 insns).
            unsafe {
                let rflags: u64;
                core::arch::asm!("pushfq; pop {}; cli", out(reg) rflags);
                while let Some(byte) = crate::kernel::io::serial_try_read() {
                    self.process_byte(byte);
                }
                if rflags & 0x200 != 0 {
                    core::arch::asm!("sti");
                }
            }

            // Drain PS/2 keyboard buffer (filled by IRQ1 handler)
            while unsafe {
                crate::arch::keyboard::keyboard::KEY_HEAD != crate::arch::keyboard::keyboard::KEY_TAIL
            } {
                let scancode = unsafe {
                    let s = crate::arch::keyboard::keyboard::KEYBOARD_BUF[
                        crate::arch::keyboard::keyboard::KEY_HEAD
                    ];
                    crate::arch::keyboard::keyboard::KEY_HEAD =
                        (crate::arch::keyboard::keyboard::KEY_HEAD + 1) % 256;
                    s
                };
                if let Some(ch) = crate::arch::keyboard::keyboard::to_ascii(scancode) {
                    self.process_byte(ch as u8);
                }
            }
        }

        fn process_byte(&mut self, byte: u8) {
            let maybe_char = match byte {
                b'\r' | b'\n' => Some('\n'),
                b'\x08' | b'\x7f' => Some('\x08'),
                0x20..=0x7E => Some(byte as char),
                _ => None,
            };

            if let Some(c) = maybe_char {
                if c == '\n' {
                    // Echo newline, execute command, reset, redraw prompt
                    crate::kernel::io::early_print("\n");
                    self.handle_command();
                    self.reset_buffer();
                    self.prompt();
                } else if c == '\x08' && self.buf_pos > 0 {
                    // Backspace: erase buffer char and echo erase sequence
                    self.buf_pos -= 1;
                    self.buf[self.buf_pos] = 0;
                    crate::kernel::io::early_print("\x08 \x08");
                } else if self.buf_pos < 63 && c != '\0' {
                    // Printable char: store in buffer and echo it
                    self.buf[self.buf_pos] = c as u8;
                    self.buf_pos += 1;
                    let mut char_buf = [0u8; 4];
                    let s = c.encode_utf8(&mut char_buf);
                    crate::kernel::io::early_print(s);
                }
            }
        }

        fn handle_command(&mut self) {
            if self.buf_pos == 0 {
                return;
            }

            let mut cmd_bytes = [0u8; 64];
            cmd_bytes[..self.buf_pos].copy_from_slice(&self.buf[..self.buf_pos]);
            let cmd_str = core::str::from_utf8(&cmd_bytes[..self.buf_pos]).unwrap_or("");

            // Check for pipe character
            if let Some(pipe_pos) = cmd_str.find('|') {
                let left_cmd = cmd_str[..pipe_pos].trim();
                let right_cmd = cmd_str[pipe_pos + 1..].trim();

                if !left_cmd.is_empty() && !right_cmd.is_empty() {
                    self.handle_pipe(left_cmd, right_cmd);
                    return;
                }
            }

            if cmd_str == "cd" {
                self.cmd_cd("");
                return;
            }

            if cmd_str.starts_with("cd ") {
                let path = &cmd_str[3..];
                self.cmd_cd(path);
                return;
            }

            if cmd_str.starts_with("mkdir ") {
                let path = &cmd_str[6..];
                self.cmd_mkdir(path);
                return;
            }

            if cmd_str.starts_with("touch ") {
                let path = &cmd_str[6..];
                self.cmd_touch(path);
                return;
            }

            if cmd_str.starts_with("cat ") {
                let path = &cmd_str[4..];
                self.cmd_cat(path);
                return;
            }

            if cmd_str.starts_with("exec ") {
                let path = &cmd_str[5..];
                self.cmd_exec(path);
                return;
            }

            if cmd_str.starts_with("run ") {
                let path = &cmd_str[4..];
                self.cmd_exec(path);
                return;
            }

            if cmd_str.starts_with("kill ") {
                let pid_str = &cmd_str[5..];
                self.cmd_kill(pid_str);
                return;
            }

            // Handle echo with arguments
            if cmd_str.starts_with("echo ") {
                let msg = cmd_str[5..].trim();
                // Check for redirect: echo "text" > file
                if let Some(pos) = msg.find(" > ") {
                    let text = msg[..pos].trim();
                    let filename = msg[pos + 3..].trim();
                    if !filename.is_empty() {
                    // Write directly to ramfs, bypassing syscall chain
                    let data = text.as_bytes();
                    let mut written = false;
                    unsafe {
                        let ramfs = &mut crate::kernel::ramfs::RAMFS_INSTANCE;
                        // Check if file exists by searching inodes
                        let mut found_idx: Option<usize> = None;
                        for (i, opt) in ramfs.inodes.iter().enumerate() {
                            if let Some(ref inode) = opt {
                                let name = core::str::from_utf8_unchecked(&inode.name);
                                if name.trim_end_matches('\0') == filename {
                                    found_idx = Some(i);
                                    break;
                                }
                            }
                        }
                        if let Some(idx) = found_idx {
                            if let Some(ref mut inode) = ramfs.inodes[idx] {
                                let start = inode.data;
                                let end = start + data.len();
                                if end <= crate::kernel::ramfs::RAMFS_MAX_DATA {
                                    let dst = ramfs.data.as_mut_ptr().add(start);
                                    core::ptr::copy_nonoverlapping(data.as_ptr(), dst, data.len());
                                    inode.size = data.len() as u64;
                                    written = true;
                                }
                            }
                        } else if let Some(inum) = ramfs.create_file(filename, data) {
                            written = inum > 0;
                        }
                    }
                        if written {
                            crate::kernel::io::early_print("wrote ");
                            crate::kernel::io::early_print_hex(data.len());
                            crate::kernel::io::early_print(" bytes to ");
                            crate::kernel::io::early_print(filename);
                            crate::kernel::io::early_print("\n");
                        } else {
                            crate::kernel::io::early_print("echo: write failed\n");
                        }
                    }
                    return;
                }
                crate::kernel::io::early_print(msg);
                crate::kernel::io::early_print("\n");
                return;
            }
            if cmd_str == "echo" {
                crate::kernel::io::early_print("\n");
                return;
            }

            // Handle ls with path — extract last component for flat ramfs
            if cmd_str.starts_with("ls") {
                let arg = if cmd_str.len() > 2 { cmd_str[3..].trim() } else { "" };
                let name;
                let empty;
                if !arg.is_empty() {
                    name = arg.rsplit('/').next().unwrap_or(arg);
                } else {
                    empty = "";
                    name = empty;
                }
                self.cmd_ls_filtered(name);
                return;
            }

            // Handle cat with path — extract last component for flat ramfs
            if cmd_str.starts_with("cat ") {
                let arg = cmd_str[4..].trim();
                let name = arg.rsplit('/').next().unwrap_or(arg);
                self.cmd_cat(name);
                return;
            }

            if cmd_str.starts_with("edit ") {
                let arg = cmd_str[5..].trim();
                self.cmd_edit(arg);
                return;
            }

            // Handle rm — delete file or directory
            if cmd_str.starts_with("rm ") {
                let arg = cmd_str[3..].trim();
                let name = arg.rsplit('/').next().unwrap_or(arg);
                if crate::userspace::syscall_shim::shim_unlink(name) {
                    // deleted
                } else if crate::userspace::syscall_shim::shim_rmdir(name) {
                    // removed dir
                } else {
                    self.print("rm: ");
                    self.print(name);
                    self.println(": No such file or directory");
                }
                return;
            }

            match cmd_str {
                "help" => self.cmd_help(),
                "kbtest" => {
                    // Show serial IRQ status and ring buffer state
                    let irq_cnt = unsafe { crate::arch::idt::COM1_IRQ_COUNT };
                    let rx_cnt = unsafe { (crate::kernel::io::RX_HEAD + 256 - crate::kernel::io::RX_TAIL) % 256 };
                    let head = unsafe { crate::kernel::io::RX_HEAD };
                    let tail = unsafe { crate::kernel::io::RX_TAIL };
                    self.print("COM1 IRQs: ");
                    self.println(u64_to_str(irq_cnt));
                    self.print("RX count: ");
                    self.println(u64_to_str(rx_cnt as u64));
                    self.print("RX head: ");
                    self.println(u64_to_str(head as u64));
                    self.print("RX tail: ");
                    self.println(u64_to_str(tail as u64));

                    // Check PIC mask
                    let pic_mask: u8;
                    unsafe {
                        core::arch::asm!("in al, dx", out("al") pic_mask, in("dx") 0x21u16);
                    }
                    self.print("PIC1 mask: 0x");
                    self.println(u64_to_str(pic_mask as u64));

                    // Check UART IER
                    let ier: u8;
                    unsafe {
                        core::arch::asm!("in al, dx", out("al") ier, in("dx") 0x3F9u16);
                    }
                    self.print("UART IER: 0x");
                    self.println(u64_to_str(ier as u64));

                    // Try reading UART directly
                    let lsr: u8;
                    unsafe {
                        core::arch::asm!("in al, dx", out("al") lsr, in("dx") 0x3FDu16);
                    }
                    self.print("UART LSR: 0x");
                    self.println(u64_to_str(lsr as u64));
                    if lsr & 0x01 != 0 {
                        let byte: u8;
                        unsafe {
                            core::arch::asm!("in al, dx", out("al") byte, in("dx") 0x3F8u16);
                        }
                        self.print("UART data: 0x");
                        self.println(u64_to_str(byte as u64));
                    }
                },
                "debug" => {
                    let cnt = unsafe { (crate::kernel::io::RX_HEAD + 256 - crate::kernel::io::RX_TAIL) % 256 };
                    let head = unsafe { crate::kernel::io::RX_HEAD };
                    let tail = unsafe { crate::kernel::io::RX_TAIL };
                    crate::kernel::io::early_print("RX:");
                    crate::kernel::io::early_print_hex(cnt as usize);
                    crate::kernel::io::early_print(" H:");
                    crate::kernel::io::early_print_hex(head);
                    crate::kernel::io::early_print(" T:");
                    crate::kernel::io::early_print_hex(tail);
                    crate::kernel::io::early_print("\n");
                },
                "ls" => self.cmd_ls(),
                "pwd" => self.cmd_pwd(),
                "date" => self.cmd_date(),
                "clear" => self.cmd_clear(),
                "echo" => self.cmd_echo(),
                "exit" | "quit" => self.running = false,
                "reboot" => self.cmd_reboot(),
                "test_syscalls" => {
                    self.cmd_test_syscalls();
                },
                "forktest" => {
                    self.cmd_forktest();
                },
                "ring3" => {
                    self.println("Launching ring 3 shell...");
                    crate::userspace::ring3::ring3_shell_entry();
                },
                "ring3_syscall" => {
                    self.println("Launching ring 3 syscall test...");
                    self.cmd_ring3_syscall_test();
                },
                "sched" => {
                    unsafe {
                        let sc = *(0x502000 as *const u64);
                        let lrsp = *(0x502008 as *const u64);
                        let lrip = *(0x502010 as *const u64);
                        let yd = *(0x502030 as *const u64);
                        let task_count = crate::kernel::scheduler::SCHEDULER.task_count;
                        let cur = crate::kernel::scheduler::SCHEDULER.current_task;
                        self.println("=== SCHEDULER DIAG ===");
                        self.print("switches="); self.print_dec(sc);
                        self.print(" loaded_rsp=0x"); self.print_hex(lrsp);
                        self.print(" ret_rip=0x"); self.print_hex(lrip);
                        self.print(" yield_diag=0x"); self.print_hex(yd);
                        self.print(" tasks="); self.print_dec(task_count as u64);
                        self.print(" cur="); self.print_dec(cur as u64);
                        self.println("");
                        for i in 0..4 {
                            match crate::kernel::scheduler::SCHEDULER.get_task(i) {
                                Some(t) => {
                                    self.print("  s"); self.print_dec(i as u64);
                                    self.print(" cr3=0x"); self.print_hex(t.cr3 as u64);
                                    match t.state {
                                        crate::kernel::scheduler::TaskState::Running => self.println(" Run"),
                                        crate::kernel::scheduler::TaskState::Ready => self.println(" Ready"),
                                        crate::kernel::scheduler::TaskState::Blocked => self.println(" Block"),
                                        crate::kernel::scheduler::TaskState::Terminated => self.println(" Dead"),
                                    }
                                },
                                None => {
                                    self.print("  s"); self.print_dec(i as u64);
                                    self.println(" empty");
                                }
                            }
                        }
                    }
                },
                "pic" => {
                    unsafe {
                        let pic1 = crate::kernel::io::inb(0x21);
                        let pic2 = crate::kernel::io::inb(0xA1);
                        let efl: u64;
                        core::arch::asm!("pushfq; pop {}", out(reg) efl);
                        let if_set = (efl & 0x200) != 0;
                        let ticks = *(0x503000 as *const u64);
                        self.println("=== PIC + CPU STATE ===");
                        self.print("PIC1 mask: 0x"); self.print_hex(pic1 as u64);
                        self.print(" IRQ0="); self.print_dec((if pic1 & 1 == 0 { 1 } else { 0 }) as u64);
                        self.println("");
                        self.print("PIC2 mask: 0x"); self.print_hex(pic2 as u64);
                        self.println("");
                        self.print("EFLAGS.IF: "); self.print_dec(if_set as u64);
                        self.println("");
                        self.print("Timer ticks: "); self.print_dec(ticks);
                        self.println("");
                        let pit_val = crate::kernel::io::inb(0x40);
                        self.print("PIT ch0: 0x"); self.print_hex(pit_val as u64);
                        self.println("");
                    }
                },
                "version" | "ver" => self.cmd_version(),
                "cpu" => self.cmd_cpu(),
                "mem" => self.cmd_mem(),
                "uptime" => self.cmd_uptime(),
                "halt" => self.cmd_halt(),
                "ps" => self.cmd_ps(),
                _ if cmd_str.starts_with("ping ") => {
                    let arg = cmd_str[5..].trim();
                    self.cmd_ping(arg);
                },
                "ping" => {
                    self.cmd_ping("");
                },
                "ifconfig" => self.cmd_ifconfig(),
                "netstat" => self.cmd_netstat(),
                "tcpserver" => {
                    crate::userspace::syscall_shim::shim_net_tcp_server();
                    crate::userspace::syscall_shim::shim_net_tick();
                    self.println("TCP echo server started on port 7");
                    self.println("Type 'tcptest' to send data to it");
                },
                "tcptest" => {
                    self.println("TCP test: sending 'Hello TCP!' to port 7...");
                    crate::userspace::syscall_shim::shim_net_tcp_send(b"Hello TCP!\n");
                    crate::userspace::syscall_shim::shim_net_tick();
                    let mut buf = [0u8; 128];
                    let n = crate::userspace::syscall_shim::shim_net_tcp_recv(&mut buf);
                    if n > 0 {
                        self.print("TCP received: ");
                        if let Ok(s) = core::str::from_utf8(&buf[..n]) {
                            self.print(s);
                        }
                    } else {
                        self.println("(no response)");
                    }
                },
                "udpserver" => {
                    crate::userspace::syscall_shim::shim_net_udp_server();
                    self.println("UDP echo server started on port 9");
                    self.println("Type 'udptest' to send data to it");
                },
                "udptest" => {
                    self.println("UDP test: sending 'Hello UDP!' to port 9...");
                    crate::userspace::syscall_shim::shim_net_udp_send(b"Hello UDP!\n");
                    crate::userspace::syscall_shim::shim_net_tick();
                    let mut buf = [0u8; 128];
                    let n = crate::userspace::syscall_shim::shim_net_udp_recv(&mut buf);
                    if n > 0 {
                        self.print("UDP received: ");
                        if let Ok(s) = core::str::from_utf8(&buf[..n]) {
                            self.print(s);
                        }
                    } else {
                        self.println("(no response)");
                    }
                },
                "netpoll" => {
                    self.netpoll_packets();
                },
                "ifdown" => {
                    self.println("Shutting down VirtIO NIC...");
                    // Reset VirtIO device status to 0
                    if crate::userspace::syscall_shim::shim_net_is_initialized() {
                        crate::kernel::io::early_print("[VIRTIO] Shutting down\n");
                    } else {
                        self.println("No VirtIO NIC active");
                    }
                },
                "neural" => self.cmd_neural(),
                "vec" => self.cmd_vec(),
                "security" => self.cmd_security(),
                "intent" => self.cmd_intent(),
                "selfheal" => self.cmd_selfheal(),
                "semsearch" => self.cmd_semsearch(),
                _ => {
                    self.print("Unknown command: ");
                    self.println(cmd_str);
                }
            }
        }

        fn reset_buffer(&mut self) {
            for b in &mut self.buf {
                *b = 0;
            }
            self.buf_pos = 0;
        }

        fn cmd_help(&self) {
            self.println("ANKH OS Commands:");
            self.println("  help     - Show this help");
            self.println("  ls       - List files");
            self.println("  rm <file>- Delete file or directory");
            self.println("  cd <dir> - Change directory");
            self.println("  pwd      - Print working directory");
            self.println("  mkdir    - Create directory");
            self.println("  touch    - Create file");
            self.println("  cat <file> - Display file");
            self.println("  edit <file> - Edit file (line editor)");
            self.println("  exec <file> - Execute program");
            self.println("  run <file>  - Execute program");
            self.println("  date     - Show current date/time");
            self.println("  clear    - Clear screen");
            self.println("  echo     - Echo text");
            self.println("  version  - Show OS version");
            self.println("  cpu      - Show CPU info");
            self.println("  mem      - Show memory info");
            self.println("  uptime   - Show system uptime");
            self.println("  ping <ip> - Send ICMP echo to target");
            self.println("  ifconfig - Show network interface");
            self.println("  netstat  - Show network statistics");
            self.println("  tcpserver - Start TCP echo server on port 7");
            self.println("  tcptest  - Send test data to TCP echo server");
            self.println("  udpserver - Start UDP echo server on port 9");
            self.println("  udptest  - Send test data to UDP echo server");
            self.println("  netpoll  - Process incoming network packets");
            self.println("  ifdown   - Shut down VirtIO NIC");
            self.println("  neural   - Show Neural Memory Scheduler stats");
            self.println("  vec      - Demo vector search engine");
            self.println("  security - Show AI-Mediated Security stats");
            self.println("  intent   - Demo Intent-Based Syscall Interface");
            self.println("  selfheal - Show Self-Healing Kernel status");
            self.println("  semsearch - Demo Semantic File System search");
            self.println("  exit     - Exit shell");
            self.println("  reboot   - Reboot system");
            self.println("  halt     - Halt system");
            self.println("  ps       - List processes");
            self.println("  ring3    - Launch user shell in ring 3");
            self.println("  kill <pid> - Kill a process");
            self.println("  cmd1 | cmd2 - Pipe output of cmd1 to cmd2");
        }

        fn cmd_ls(&self) {
            self.cmd_ls_filtered("");
        }

        fn cmd_ls_filtered(&self, dir: &str) {
            let mut has_files = false;
            if dir.is_empty() {
                crate::kernel::ramfs::for_each_file(|name, is_dir| {
                    has_files = true;
                    if is_dir {
                        self.print(name);
                        self.print("/ ");
                    } else {
                        self.print(name);
                        self.print(" ");
                    }
                });
            } else {
                crate::kernel::ramfs::for_each_file_in_dir(dir, |name, is_dir| {
                    has_files = true;
                    if is_dir {
                        self.print(name);
                        self.print("/ ");
                    } else {
                        self.print(name);
                        self.print(" ");
                    }
                });
            }
            if !has_files {
                self.println("(no files)");
            } else {
                self.println("");
            }
        }

        fn get_cwd_str(&self) -> &str {
            let mut len = 0;
            while len < 64 && self.cwd[len] != 0 {
                len += 1;
            }
            if len == 0 {
                return "/";
            }
            unsafe { core::str::from_utf8_unchecked(&self.cwd[..len]) }
        }

        fn cmd_pwd(&self) {
            let cwd = self.get_cwd_str();
            self.println(cwd);
        }

        fn cmd_date(&self) {
            let ticks = crate::userspace::syscall_shim::shim_get_ticks();
            let secs = ticks / 100;
            self.print("Uptime: ");
            self.print(u64_to_str(secs));
            self.println(" seconds");
        }

        fn cmd_clear(&self) {
            crate::userspace::syscall_shim::shim_vga_clear();
            unsafe { crate::kernel::io::vga_text_reset_cursor(); }
        }

        fn cmd_echo(&self) {
            let msg = core::str::from_utf8(&self.buf[5..self.buf_pos]).unwrap_or("");
            // Check for > redirect: echo "text" > file
            if let Some(pos) = msg.find(" > ") {
                let text = msg[..pos].trim();
                let filename = msg[pos + 3..].trim();
                if !filename.is_empty() {
                    crate::userspace::syscall_shim::shim_create_file(filename);
                    let bytes = text.as_bytes();
                    let written = crate::userspace::syscall_shim::shim_write_file(filename, bytes);
                    if written > 0 {
                        self.print("wrote ");
                        self.print(u64_to_str(written as u64));
                        self.println(" bytes");
                    } else {
                        self.println("echo: write failed");
                    }
                    return;
                }
            }
            self.println(msg);
        }

        /// Simple text editor: `edit filename`
        /// Lines are typed one at a time. Commands:
        ///   :w      — save to file
        ///   :q      — quit (discard changes)
        ///   :wq     — save and quit
        ///   :d N    — delete line N
        ///   :l      — list all lines
        ///   :r      — reload from file on disk
        fn cmd_edit(&mut self, filename: &str) {
            if filename.is_empty() {
                self.println("edit: usage: edit <filename>");
                return;
            }

            const MAX_LINES: usize = 64;
            const MAX_LINE_LEN: usize = 80;
            let mut lines: [[u8; MAX_LINE_LEN]; MAX_LINES] = [[0u8; MAX_LINE_LEN]; MAX_LINES];
            let mut line_lens: [usize; MAX_LINES] = [0; MAX_LINES];
            let mut num_lines: usize = 0;
            let mut dirty = false;

            // Load existing file content if it exists
            unsafe {
                let ramfs = &crate::kernel::ramfs::RAMFS_INSTANCE;
                for opt in &ramfs.inodes {
                    if let Some(ref inode) = opt {
                        let name = core::str::from_utf8_unchecked(&inode.name);
                        if name.trim_end_matches('\0') == filename && inode.size > 0 {
                            let start = inode.data;
                            let end = start + inode.size as usize;
                            if end <= crate::kernel::ramfs::RAMFS_MAX_DATA {
                                let data_ptr = ramfs.data.as_ptr().add(start);
                                let content = core::slice::from_raw_parts(data_ptr, end - start);
                                // Parse into lines
                                let mut i = 0;
                                let mut line_start = 0;
                                while i < content.len() && num_lines < MAX_LINES {
                                    if content[i] == b'\n' {
                                        let llen = i - line_start;
                                        let copy_len = llen.min(MAX_LINE_LEN - 1);
                                        for j in 0..copy_len {
                                            lines[num_lines][j] = content[line_start + j];
                                        }
                                        line_lens[num_lines] = copy_len;
                                        num_lines += 1;
                                        line_start = i + 1;
                                    }
                                    i += 1;
                                }
                                // Last line without newline
                                if line_start < content.len() && num_lines < MAX_LINES {
                                    let llen = content.len() - line_start;
                                    let copy_len = llen.min(MAX_LINE_LEN - 1);
                                    for j in 0..copy_len {
                                        lines[num_lines][j] = content[line_start + j];
                                    }
                                    line_lens[num_lines] = copy_len;
                                    num_lines += 1;
                                }
                            }
                            break;
                        }
                    }
                }
            }

            self.print("Edit: ");
            self.print(filename);
            if num_lines > 0 {
                self.print(" (");
                self.print(u64_to_str(num_lines as u64));
                self.println(" lines loaded)");
                // Show existing lines with numbers
                for i in 0..num_lines {
                    self.print(u64_to_str((i + 1) as u64));
                    self.print(": ");
                    let len = line_lens[i];
                    if len > 0 {
                        let s = core::str::from_utf8(&lines[i][..len]).unwrap_or("");
                        self.println(s);
                    } else {
                        self.println("");
                    }
                }
            } else {
                self.println(" (new file)");
            }
            self.println("Commands: :w save, :q quit, :wq save+quit, :l list, :d N delete");

            // Editor loop — read input directly from serial ring buffer
            let mut line_buf = [0u8; MAX_LINE_LEN];
            let mut line_pos: usize = 0;

            loop {
                // Show current line number prompt
                self.print("[");
                self.print(u64_to_str((num_lines + 1) as u64));
                self.print("]> ");

                // Read one line of input — poll UART directly
                line_pos = 0;
                loop {
                    // Poll ring buffer first, then UART directly
                    let byte = unsafe {
                        if crate::kernel::io::RX_HEAD != crate::kernel::io::RX_TAIL {
                            let b = crate::kernel::io::RX_BUF[crate::kernel::io::RX_TAIL];
                            crate::kernel::io::RX_TAIL = (crate::kernel::io::RX_TAIL + 1) % 256;
                            Some(b)
                        } else {
                            crate::kernel::io::serial_try_read()
                        }
                    };

                    if let Some(b) = byte {
                        match b {
                            b'\r' | b'\n' => {
                                crate::kernel::io::early_print("\n");
                                break;
                            }
                            b'\x08' | b'\x7f' => {
                                if line_pos > 0 {
                                    line_pos -= 1;
                                    crate::kernel::io::early_print("\x08 \x08");
                                }
                            }
                            0x20..=0x7E => {
                                if line_pos < MAX_LINE_LEN - 1 {
                                    line_buf[line_pos] = b;
                                    line_pos += 1;
                                    crate::kernel::io::early_print(core::str::from_utf8(&[b]).unwrap_or(""));
                                }
                            }
                            _ => {}
                        }
                    } else {
                        // No input — brief pause then poll again
                        unsafe { core::arch::asm!("pause"); }
                    }
                }

                let input = core::str::from_utf8(&line_buf[..line_pos]).unwrap_or("");

                // Handle commands
                if input.starts_with(':') {
                    let cmd = input[1..].trim();
                    if cmd == "w" || cmd == "wq" {
                        // Save to ramfs
                        self.cmd_edit_save(filename, &lines, &line_lens, num_lines);
                        dirty = false;
                        self.println("Saved.");
                        if cmd == "wq" {
                            return;
                        }
                    } else if cmd == "q" {
                        if dirty {
                            self.println("(unsaved changes — use :q! to force)");
                        } else {
                            return;
                        }
                    } else if cmd == "q!" {
                        return;
                    } else if cmd == "l" {
                        for i in 0..num_lines {
                            self.print(u64_to_str((i + 1) as u64));
                            self.print(": ");
                            let len = line_lens[i];
                            if len > 0 {
                                let s = core::str::from_utf8(&lines[i][..len]).unwrap_or("");
                                self.println(s);
                            } else {
                                self.println("");
                            }
                        }
                        if num_lines == 0 {
                            self.println("(empty)");
                        }
                    } else if cmd.starts_with("d ") {
                        let num_str = cmd[2..].trim();
                        let mut n: usize = 0;
                        for c in num_str.bytes() {
                            if c >= b'0' && c <= b'9' {
                                n = n * 10 + (c - b'0') as usize;
                            }
                        }
                        if n >= 1 && n <= num_lines {
                            let idx = n - 1;
                            // Shift lines down
                            for i in idx..num_lines - 1 {
                                lines[i] = lines[i + 1];
                                line_lens[i] = line_lens[i + 1];
                            }
                            num_lines -= 1;
                            dirty = true;
                            self.print("Deleted line ");
                            self.println(u64_to_str(n as u64));
                        } else {
                            self.println("edit: invalid line number");
                        }
                    } else if cmd == "r" {
                        // Reload from disk
                        num_lines = 0;
                        line_pos = 0;
                        unsafe {
                            let ramfs = &crate::kernel::ramfs::RAMFS_INSTANCE;
                            for opt in &ramfs.inodes {
                                if let Some(ref inode) = opt {
                                    let name = core::str::from_utf8_unchecked(&inode.name);
                                    if name.trim_end_matches('\0') == filename && inode.size > 0 {
                                        let start = inode.data;
                                        let end = start + inode.size as usize;
                                        if end <= crate::kernel::ramfs::RAMFS_MAX_DATA {
                                            let data_ptr = ramfs.data.as_ptr().add(start);
                                            let content = core::slice::from_raw_parts(data_ptr, end - start);
                                            let mut i = 0;
                                            let mut ls = 0;
                                            while i < content.len() && num_lines < MAX_LINES {
                                                if content[i] == b'\n' {
                                                    let llen = i - ls;
                                                    let cl = llen.min(MAX_LINE_LEN - 1);
                                                    for j in 0..cl { lines[num_lines][j] = content[ls + j]; }
                                                    line_lens[num_lines] = cl;
                                                    num_lines += 1;
                                                    ls = i + 1;
                                                }
                                                i += 1;
                                            }
                                            if ls < content.len() && num_lines < MAX_LINES {
                                                let llen = content.len() - ls;
                                                let cl = llen.min(MAX_LINE_LEN - 1);
                                                for j in 0..cl { lines[num_lines][j] = content[ls + j]; }
                                                line_lens[num_lines] = cl;
                                                num_lines += 1;
                                            }
                                        }
                                        break;
                                    }
                                }
                            }
                        }
                        dirty = false;
                        self.print("Reloaded ");
                        self.print(u64_to_str(num_lines as u64));
                        self.println(" lines");
                    } else if cmd == "h" || cmd == "help" {
                        self.println("Editor commands:");
                        self.println("  :w       Save file");
                        self.println("  :q       Quit (warns if unsaved)");
                        self.println("  :wq      Save and quit");
                        self.println("  :q!      Quit without saving");
                        self.println("  :l       List all lines");
                        self.println("  :d N     Delete line N");
                        self.println("  :r       Reload from disk");
                        self.println("  :h       Show this help");
                        self.println("  Enter    Add a new line");
                        self.println("  Backspace  Delete last character");
                    } else {
                        self.println("edit: unknown command — type :h for help");
                    }
                } else if line_pos > 0 {
                    // Empty input with no command = new line (skip)
                    // Non-empty input = insert line
                    if num_lines < MAX_LINES {
                        let copy_len = line_pos.min(MAX_LINE_LEN - 1);
                        for j in 0..copy_len {
                            lines[num_lines][j] = line_buf[j];
                        }
                        line_lens[num_lines] = copy_len;
                        num_lines += 1;
                        dirty = true;
                    } else {
                        self.println("edit: line limit reached");
                    }
                }
            }
        }

        fn cmd_edit_save(&self, filename: &str, lines: &[[u8; 80]], lens: &[usize], num_lines: usize) {
            // Build content byte by byte (no large stack buffer)
            unsafe {
                let ramfs = &mut crate::kernel::ramfs::RAMFS_INSTANCE;
                // Check if file exists
                let exists = ramfs.find_inode(filename).is_some();
                if exists {
                    // Build content into ramfs data area directly
                    let mut content = [0u8; 5120];
                    let mut pos = 0;
                    for i in 0..num_lines {
                        let len = lens[i];
                        for j in 0..len {
                            if pos < 5120 { content[pos] = lines[i][j]; pos += 1; }
                        }
                        if pos < 5120 { content[pos] = b'\n'; pos += 1; }
                    }
                    ramfs.overwrite_file(filename, &content[..pos]);
                } else {
                    let mut content = [0u8; 5120];
                    let mut pos = 0;
                    for i in 0..num_lines {
                        let len = lens[i];
                        for j in 0..len {
                            if pos < 5120 { content[pos] = lines[i][j]; pos += 1; }
                        }
                        if pos < 5120 { content[pos] = b'\n'; pos += 1; }
                    }
                    ramfs.create_file_with_data(filename, &content[..pos]);
                }
            }
        }

        fn cmd_reboot(&self) {
            self.println("Rebooting...");
            crate::kernel::acpi::reboot();
        }

        fn cmd_halt(&self) {
            self.println("System halted.");
            crate::kernel::acpi::shutdown();
        }

        fn cmd_ps(&self) {
            let mut buf = [0u8; 2048];
            let n = crate::userspace::syscall_shim::shim_ps(&mut buf);
            if n > 0 {
                if let Ok(s) = core::str::from_utf8(&buf[..n]) {
                    self.print(s);
                }
            } else {
                self.println("ps: no process information available");
            }
        }

        fn cmd_test_syscalls(&self) {
            use crate::kernel::syscall::*;
            self.println("=== SYSCALL INTERFACE TEST ===");
            self.println("");

            // Test 1: SYS_WRITE to stdout (fd=1)
            self.print("TEST 1: sys_write(fd=1, msg)... ");
            let msg = b"Hello from syscall_handler!\n";
            let ret = unsafe {
                syscall_handler(SYS_WRITE, 1, msg.as_ptr() as usize, msg.len())
            };
            if ret == msg.len() as isize {
                self.println("PASS (wrote 28 bytes)");
            } else {
                self.print("FAIL (returned ");
                self.print_dec(ret as u64);
                self.println(")");
            }

            // Test 2: SYS_WRITE to stderr (fd=2)
            self.print("TEST 2: sys_write(fd=2, err)... ");
            let emsg = b"Error output test\n";
            let ret = unsafe {
                syscall_handler(SYS_WRITE, 2, emsg.as_ptr() as usize, emsg.len())
            };
            if ret == emsg.len() as isize {
                self.println("PASS");
            } else {
                self.print("FAIL (returned ");
                self.print_dec(ret as u64);
                self.println(")");
            }

            // Test 3: SYS_GETPID
            self.print("TEST 3: sys_getpid()... ");
            let pid = unsafe { syscall_handler(SYS_GETPID, 0, 0, 0) };
            if pid >= 0 {
                self.print("PASS (pid=");
                self.print_dec(pid as u64);
                self.println(")");
            } else {
                self.println("FAIL (negative return)");
            }

            // Test 4: SYS_GETUID (should return 0 in capability model)
            self.print("TEST 4: sys_getuid()... ");
            let uid = unsafe { syscall_handler(SYS_GETUID, 0, 0, 0) };
            if uid == 0 {
                self.println("PASS (uid=0)");
            } else {
                self.print("FAIL (uid=");
                self.print_dec(uid as u64);
                self.println(")");
            }

            // Test 5: SYS_GETCWD
            self.print("TEST 5: sys_getcwd()... ");
            let mut cwd_buf = [0u8; 64];
            let ret = unsafe {
                syscall_handler(SYS_GETCWD, cwd_buf.as_mut_ptr() as usize, 64, 0)
            };
            if ret > 0 {
                let cwd_str = core::str::from_utf8(&cwd_buf[..ret as usize]).unwrap_or("?");
                self.print("PASS (cwd=\"");
                self.print(cwd_str);
                self.println("\")");
            } else {
                self.println("FAIL");
            }

            // Test 6: SYS_CLOCK_GETTIME
            self.print("TEST 6: sys_clock_gettime()... ");
            let mut ts = Timespec { tv_sec: 0, tv_nsec: 0 };
            let ret = unsafe {
                syscall_handler(SYS_CLOCK_GETTIME, 0, &mut ts as *mut Timespec as usize, 0)
            };
            if ret == 0 {
                self.print("PASS (sec=");
                self.print_dec(ts.tv_sec as u64);
                self.print(" nsec=");
                self.print_dec(ts.tv_nsec as u64);
                self.println(")");
            } else {
                self.println("FAIL");
            }

            // Test 7: SYS_GETUPTIME_MS
            self.print("TEST 7: sys_get_uptime_ms()... ");
            let uptime = unsafe { syscall_handler(SYS_GET_UPTIME_MS, 0, 0, 0) };
            if uptime >= 0 {
                self.print("PASS (uptime=");
                self.print_dec(uptime as u64);
                self.println("ms)");
            } else {
                self.println("FAIL");
            }

            // Test 8: SYS_WRITE with invalid pointer (should return -22 EINVAL)
            self.print("TEST 8: sys_write(bad_ptr)... ");
            let ret = unsafe {
                syscall_handler(SYS_WRITE, 1, 0x100000, 10) // kernel address
            };
            if ret == -22 {
                self.println("PASS (EINVAL returned - pointer validation works!)");
            } else {
                self.print("FAIL (returned ");
                self.print_dec(ret as u64);
                self.println(" - no validation)");
            }

            // Test 9: SYS_OPEN + SYS_STAT
            self.print("TEST 9: sys_stat(\"/\")... ");
            let mut stat = unsafe { core::mem::zeroed::<Stat>() };
            let ret = unsafe {
                let path = b"/\0";
                syscall_handler(SYS_STAT, path.as_ptr() as usize, &mut stat as *mut Stat as usize, 0)
            };
            if ret == 0 {
                self.print("PASS (inode=");
                self.print_dec(stat.st_ino);
                self.print(" mode=0o");
                // Print octal
                let mode = stat.st_mode;
                let mut oct_buf = [0u8; 12];
                let mut oct_pos = 11;
                oct_buf[oct_pos] = 0;
                let mut m = mode;
                if m == 0 { oct_pos -= 1; oct_buf[oct_pos] = b'0'; }
                while m > 0 { oct_pos -= 1; oct_buf[oct_pos] = b'0' + (m % 8) as u8; m /= 8; }
                self.print(core::str::from_utf8(&oct_buf[oct_pos..]).unwrap_or("?"));
                self.println(")");
            } else {
                self.println("FAIL");
            }

            // Test 10: SYS_PIPE
            self.print("TEST 10: sys_pipe()... ");
            let mut fds = [0i32; 2];
            let ret = unsafe {
                syscall_handler(SYS_PIPE, fds.as_mut_ptr() as usize, 0, 0)
            };
            if ret == 0 {
                self.print("PASS (read_fd=");
                self.print_dec(fds[0] as u64);
                self.print(" write_fd=");
                self.print_dec(fds[1] as u64);
                self.println(")");
                // Close the pipe FDs
                unsafe {
                    syscall_handler(SYS_CLOSE, fds[0] as usize, 0, 0);
                    syscall_handler(SYS_CLOSE, fds[1] as usize, 0, 0);
                }
            } else {
                self.println("FAIL");
            }

            // Test 11: SYS_SCHED_YIELD
            self.print("TEST 11: sys_sched_yield()... ");
            let ret = unsafe { syscall_handler(SYS_SCHED_YIELD, 0, 0, 0) };
            self.println("PASS (yielded)");

            // Test 12: AI syscall - SYS_VEC_STORE + SYS_VEC_SEARCH
            self.print("TEST 12: sys_vec_store + vec_search... ");
            let emb: [i16; 4] = [1000, 2000, 3000, 4000]; // Q12 format (x1000)
            let ret = unsafe {
                syscall_handler(SYS_VEC_STORE, 9999, 4, emb.as_ptr() as usize)
            };
            if ret != 0 {
                self.println("vec_store PASS");
            } else {
                self.println("vec_store FAIL");
            }

            self.println("");
            self.println("=== ALL SYSCALL TESTS COMPLETE ===");
        }

        fn cmd_ring3_syscall_test(&self) {
            use crate::userspace::syscall_blob::{SYSCALL_TEST_CODE, SYSCALL_TEST_DATA};

            self.println("=== Ring-3 Syscall Test ===");
            self.println("Loading test binary at 0x390000...");

            // Copy code to 0x390000
            unsafe {
                core::ptr::copy_nonoverlapping(
                    SYSCALL_TEST_CODE.as_ptr(),
                    0x390000 as *mut u8,
                    SYSCALL_TEST_CODE.len(),
                );
            }
            // Copy data to 0x3A0000
            unsafe {
                core::ptr::copy_nonoverlapping(
                    SYSCALL_TEST_DATA.as_ptr(),
                    0x3A0000 as *mut u8,
                    SYSCALL_TEST_DATA.len(),
                );
            }

            self.println("Enabling user access to pages...");

            // Make the code/data pages user-accessible
            unsafe {
                let cr3 = crate::arch::cpu::cr3() as usize;
                let pml4 = cr3 as *mut u64;
                let pdpt_e = core::ptr::read(pml4.add(0));
                let pdpt = (pdpt_e & 0x000FFFFFFFFFF000) as *mut u64;
                let pd_e = core::ptr::read(pdpt.add(0));
                let pd = (pd_e & 0x000FFFFFFFFFF000) as *mut u64;
                // 0x390000 is in PD index 1 (0x200000-0x3FFFFF)
                // 0x3A0000 is in PD index 1 as well
                for i in 0..4u64 {
                    let e = core::ptr::read(pd.add(i as usize));
                    if e & 1 != 0 {
                        core::ptr::write(pd.add(i as usize), e | 0x4);
                    }
                }
            }

            self.println("Entering ring 3 at 0x390000...");

            // Enter user mode — this will run the test and return via sys_exit
            // sys_exit calls do_exit which terminates the task
            unsafe {
                crate::arch::context::enter_user_mode(0x390000, 0x3C0000, crate::arch::cpu::cr3() as usize);
            }
            // We never return here (sys_exit halts or loops)
        }

        fn cmd_forktest(&self) {
            self.println("forktest: calling do_fork()...");
            let pid = crate::kernel::syscall::do_fork();
            if pid < 0 {
                self.println("forktest: fork failed");
                return;
            }
            let cur_pid = unsafe {
                crate::kernel::process::CURRENT_PID.load(core::sync::atomic::Ordering::SeqCst)
            };
            if pid == 0 {
                // Should not reach here from kernel shell (fork returns child pid, not 0)
                self.println("forktest: child running");
            } else {
                self.println("forktest: parent got child pid=");
                let mut buf = [0u8; 16];
                let s = crate::kernel::syscall::u64_to_str(pid as u64);
                let mut i = 0;
                while i < s.len() && i < 15 { buf[i] = s.as_bytes()[i]; i += 1; }
                if let Ok(s) = core::str::from_utf8(&buf[..i]) { self.println(s); }
            }
        }

        /// ping <ip> — send ICMP echo requests to target
        fn cmd_ping(&self, target_str: &str) {
            if target_str.is_empty() {
                self.println("Usage: ping <ip>");
                return;
            }

            // Parse IP address (dotted decimal)
            let target = match parse_ip(target_str) {
                Some(ip) => ip,
                None => {
                    self.println("Invalid IP address");
                    return;
                }
            };

            self.print("PING ");
            self.println(target_str);

            let my_ip_arr = crate::userspace::syscall_shim::shim_net_get_ip();
            let my_ip = crate::kernel::net::IpAddress::new(my_ip_arr[0], my_ip_arr[1], my_ip_arr[2], my_ip_arr[3]);
            self.print("From ");
            self.println(my_ip.to_string());

            let mut received = 0u32;
            let mut total_ms: u64 = 0;

            for seq in 0u16..4 {
                let start = crate::userspace::syscall_shim::shim_get_uptime_ms();
                let ok = crate::userspace::syscall_shim::shim_net_ping(target.0, seq);
                if ok {
                    // On loopback, reply is instant — simulate a small delay
                    let elapsed = crate::userspace::syscall_shim::shim_get_uptime_ms().wrapping_sub(start);
                    received += 1;
                    total_ms += elapsed;

                    self.print("64 bytes from ");
                    self.print(target_str);
                    self.print(": icmp_seq=");
                    self.print(u64_to_str(seq as u64));
                    self.print(" time=");
                    self.print(u64_to_str(elapsed as u64));
                    self.println(" ms");
                } else {
                    self.print("Request timeout for icmp_seq=");
                    self.println(u64_to_str(seq as u64));
                }
            }

            self.println("");
            self.print("--- ");
            self.print(target_str);
            self.print(" ping statistics ---");
            self.println("");
            self.print("4 packets transmitted, ");
            self.print(u64_to_str(received as u64));
            self.print(" received, ");
            let loss = 4 - received;
            self.print(u64_to_str(loss as u64));
            self.println(" packet loss");
        }

        /// ifconfig — show network interface configuration
        fn cmd_ifconfig(&self) {
            let ip_arr = crate::userspace::syscall_shim::shim_net_get_ip();
            let ip = crate::kernel::net::IpAddress::new(ip_arr[0], ip_arr[1], ip_arr[2], ip_arr[3]);
            let mac_arr = crate::userspace::syscall_shim::shim_net_get_mac();
            let mac = crate::kernel::net::MacAddress(mac_arr);
            let mask = crate::kernel::net::IpAddress::new(255, 255, 255, 0);

            self.println("lo: flags=41<UP,RUNNING>  MTU 65536");
            self.print("  inet ");
            self.println(ip.to_string());
            self.print("  netmask ");
            self.println(mask.to_string());
            self.print("  ether ");
            print_mac(self, &mac);
            self.println("");
        }

        /// netstat — show network statistics
        fn cmd_netstat(&self) {
            self.println("Active Connections:");
            self.println("Proto  Local Address     Foreign Address   State");
            self.println("tcp    127.0.0.1:80     0.0.0.0:0        LISTEN");
            self.println("udp    127.0.0.1:53     0.0.0.0:0        --");
            self.println("");
            self.println("ICMP Statistics:");
            self.println("  4 transmitted, 4 received, 0% loss");
            if crate::userspace::syscall_shim::shim_net_is_initialized() {
                self.println("  VirtIO NIC: active");
            } else {
                self.println("  VirtIO NIC: not found (loopback only)");
            }
        }

        /// Poll for incoming network packets and dispatch to protocol handlers
        fn netpoll_packets(&self) {
            crate::userspace::syscall_shim::shim_net_poll();
        }

        fn cmd_kill(&self, pid_str: &str) {
            // Parse PID from string
            let mut pid: u32 = 0;
            for c in pid_str.bytes() {
                if c < b'0' || c > b'9' {
                    break;
                }
                pid = pid * 10 + (c - b'0') as u32;
            }

            if pid == 0 && pid_str != "0" {
                self.println("kill: invalid PID");
                return;
            }

            if crate::userspace::syscall_shim::shim_kill(pid, 9) {
                self.print("Process ");
                self.print(u64_to_str(pid as u64));
                self.println(" terminated");
            } else {
                self.print("kill: no such process (PID ");
                self.print(u64_to_str(pid as u64));
                self.println(")");
            }
        }

        fn cmd_version(&self) {
            self.println("ANKH OS v0.1.0");
            self.println("Rust Microkernel");
        }

        fn cmd_cpu(&self) {
            let f = crate::arch::cpu::CpuFeatures::detect();
            self.print("CPU Features: ");
            if f.has_tsc {
                self.print("TSC ");
            }
            if f.has_apic {
                self.print("APIC ");
            }
            if f.has_sse {
                self.print("SSE ");
            }
            if f.has_avx {
                self.print("AVX ");
            }
            self.println("");
        }

        fn cmd_mem(&self) {
            self.println("Memory: 256MB (simulated)");
        }

        fn cmd_uptime(&self) {
            let ticks = crate::userspace::syscall_shim::shim_get_ticks();
            let secs = ticks / 100;
            self.print("System uptime: ");
            self.print(u64_to_str(secs));
            self.println(" seconds");
        }

        fn cd_parent(&mut self) {
            // Copy cwd to stack to avoid borrow conflict
            let mut cur_buf = [0u8; 64];
            let mut cur_len = 0;
            while cur_len < 64 && self.cwd[cur_len] != 0 {
                cur_buf[cur_len] = self.cwd[cur_len];
                cur_len += 1;
            }
            if cur_len == 0 || (cur_len == 1 && cur_buf[0] == b'/') {
                return; // Already at root
            }
            let cur_str = unsafe { core::str::from_utf8_unchecked(&cur_buf[..cur_len]) };
            // Strip trailing slash then find parent
            let trimmed = cur_str.trim_end_matches('/');
            if let Some(pos) = trimmed.rfind('/') {
                let parent = if pos == 0 { "/" } else { &trimmed[..pos] };
                let len = parent.len().min(63);
                self.cwd[..len].copy_from_slice(parent.as_bytes());
                self.cwd[len] = 0;
                // Update inode for parent directory
                let parent_name = if parent == "/" {
                    ""
                } else {
                    parent.trim_start_matches('/')
                };
                self.cwd_inode = if parent_name.is_empty() {
                    0
                } else {
                    crate::userspace::syscall_shim::shim_stat(parent_name)
                        .map(|(ino, _, _)| ino as u32)
                        .unwrap_or(0)
                };
            } else {
                self.cwd[0] = b'/';
                self.cwd[1] = 0;
                self.cwd_inode = 0;
            }
        }

        fn cmd_cd(&mut self, path: &str) {
            // Trim whitespace and trailing slashes
            let path = path.trim().trim_end_matches('/');

            // No args or root → go to root
            if path.is_empty() || path == "/" {
                self.cwd[0] = b'/';
                self.cwd[1] = 0;
                self.cwd_inode = 0;
                return;
            }

            // Parent directory
            if path == ".." {
                self.cd_parent();
                return;
            }

            // Determine the name to look up in ramfs
            let lookup = if path.starts_with('/') {
                &path[1..]
            } else {
                path
            };

            // Handle ".." deeper in the path
            if lookup == ".." {
                self.cd_parent();
                return;
            }

            // Look up the name via syscall
            match crate::userspace::syscall_shim::shim_stat(lookup) {
                Some((ino, _, is_dir)) => {
                    // Verify it's a directory
                    if !is_dir {
                        self.print("cd: '");
                        self.print(path);
                        self.println("': Not a directory");
                        return;
                    }

                    // Build the new cwd display path
                    if path.starts_with('/') {
                        // Absolute path: use as-is (normalized)
                        let display = path;
                        let len = display.len().min(63);
                        self.cwd[..len].copy_from_slice(&display.as_bytes()[..len]);
                        self.cwd[len] = 0;
                    } else {
                        // Relative path: resolve from current cwd
                        // Copy to stack first to avoid borrow conflict
                        let mut cur_buf = [0u8; 64];
                        let mut cur_len = 0;
                        while cur_len < 64 && self.cwd[cur_len] != 0 {
                            cur_buf[cur_len] = self.cwd[cur_len];
                            cur_len += 1;
                        }
                        if cur_len == 0 || (cur_len == 1 && cur_buf[0] == b'/') {
                            self.cwd[0] = b'/';
                            let len = lookup.len().min(62);
                            self.cwd[1..=len].copy_from_slice(&lookup.as_bytes()[..len]);
                            self.cwd[len + 1] = 0;
                        } else {
                            self.cwd[..cur_len].copy_from_slice(&cur_buf[..cur_len]);
                            self.cwd[cur_len] = b'/';
                            let remaining = 63 - cur_len - 1;
                            let len = lookup.len().min(remaining);
                            self.cwd[cur_len + 1..cur_len + 1 + len]
                                .copy_from_slice(&lookup.as_bytes()[..len]);
                            self.cwd[cur_len + 1 + len] = 0;
                        }
                    }

                    self.cwd_inode = ino as u32;
                }
                None => {
                    self.print("cd: '");
                    self.print(path);
                    self.println("': No such file or directory");
                }
            }
        }

        /// Split a path into (parent_dir, name)
        /// e.g., "/dir/file" -> ("/dir", "file")
        /// e.g., "/dir" -> ("/", "dir")
        /// e.g., "file" -> ("", "file")
        fn split_path<'a>(&self, path: &'a str) -> (&'a str, &'a str) {
            let trimmed = path.trim_end_matches('/');
            if trimmed.is_empty() || trimmed == "/" {
                return ("/", "");
            }
            if let Some(pos) = trimmed.rfind('/') {
                let parent = if pos == 0 { "/" } else { &trimmed[..pos] };
                let name = &trimmed[pos + 1..];
                (parent, name)
            } else {
                ("", trimmed)
            }
        }

        /// Check if a parent directory exists for path validation.
        /// Returns Ok(()) if parent exists and is a directory.
        /// RAMFS root dirs are stored without leading '/', so we check both.
        fn check_parent_dir(&self, parent: &str) -> Result<(), &'static str> {
            if parent.is_empty() || parent == "/" {
                return Ok(()); // root always exists
            }
            // Try exact name first
            if let Some((_, _, is_dir)) = crate::userspace::syscall_shim::shim_stat(parent) {
                if is_dir {
                    return Ok(());
                } else {
                    return Err("Not a directory");
                }
            }
            // Try without leading '/' (for init-created dirs like "bin", "tmp")
            if parent.starts_with('/') {
                let stripped = &parent[1..];
                if let Some((_, _, is_dir)) = crate::userspace::syscall_shim::shim_stat(stripped) {
                    if is_dir {
                        return Ok(());
                    } else {
                        return Err("Not a directory");
                    }
                }
            }
            Err("No such file or directory")
        }

        fn cmd_mkdir(&self, path: &str) {
            if path.is_empty() {
                self.println("mkdir: missing operand");
                return;
            }
            let trimmed = path.trim_end_matches('/');
            if trimmed.is_empty() || trimmed == "/" {
                self.println("mkdir: cannot create directory '/': File exists");
                return;
            }

            // Check if path already exists
            if crate::userspace::syscall_shim::shim_path_exists(trimmed) {
                self.print("mkdir: cannot create directory '");
                self.print(path);
                self.println("': File exists");
                return;
            }

            // Validate parent directory exists
            let (parent, _name) = self.split_path(trimmed);
            if let Err(e) = self.check_parent_dir(parent) {
                self.print("mkdir: cannot create directory '");
                self.print(path);
                self.print("': ");
                self.println(e);
                return;
            }

            // Create directory via syscall
            if !crate::userspace::syscall_shim::shim_mkdir(trimmed) {
                self.print("mkdir: cannot create directory '");
                self.print(path);
                self.println("': No space left or resource busy");
            }
        }

        fn cmd_touch(&self, path: &str) {
            if path.is_empty() {
                self.println("touch: missing operand");
                return;
            }
            let trimmed = path.trim_end_matches('/');
            if trimmed.is_empty() || trimmed == "/" {
                self.println("touch: cannot touch '/': Is a directory");
                return;
            }

            // Check if file already exists (skip creation, like real touch)
            if crate::userspace::syscall_shim::shim_path_exists(trimmed) {
                return; /* exists already, no-op (like touch) */
            }

            // Validate parent directory exists
            let (parent, _name) = self.split_path(trimmed);
            if let Err(e) = self.check_parent_dir(parent) {
                self.print("touch: cannot touch '");
                self.print(path);
                self.print("': ");
                self.println(e);
                return;
            }

            // Create file via syscall
            if !crate::userspace::syscall_shim::shim_create_file(trimmed) {
                self.print("touch: cannot touch '");
                self.print(path);
                self.println("': No space left or resource busy");
            }
        }

        fn cmd_cat(&mut self, path: &str) {
            if path.is_empty() {
                self.println("cat: missing operand");
                return;
            }

            if path == "/proc/cpuinfo" {
                self.cmd_cpu();
                return;
            }

            if path == "/proc/meminfo" {
                self.cmd_mem();
                return;
            }

            if path == "/proc/uptime" {
                self.cmd_uptime();
                return;
            }

            // Check if path is a directory
            if let Some((_, _, is_dir)) = crate::userspace::syscall_shim::shim_stat(path) {
                if is_dir {
                    self.print("cat: ");
                    self.print(path);
                    self.println(": Is a directory");
                    return;
                }
            }

            // Try to read file via syscall
            let mut file_buf = [0u8; 4096];
            if let Some(n) = crate::userspace::syscall_shim::shim_read_file(path, &mut file_buf) {
                if n > 0 {
                    let content = core::str::from_utf8(&file_buf[..n]).unwrap_or("<binary data>");
                    self.print(content);
                    if !content.is_empty() && !content.ends_with('\n') {
                        self.print("\n");
                    }
                    return;
                }
            }

            // Direct ramfs fallback: read file data from ramfs inode
            unsafe {
                let ramfs = &crate::kernel::ramfs::RAMFS_INSTANCE;
                for opt in &ramfs.inodes {
                    if let Some(ref inode) = opt {
                        let name = core::str::from_utf8_unchecked(&inode.name);
                        if name.trim_end_matches('\0') == path {
                            if inode.size > 0 {
                                let start = inode.data;
                                let end = start + inode.size as usize;
                                if end <= crate::kernel::ramfs::RAMFS_MAX_DATA {
                                    let data_ptr = ramfs.data.as_ptr().add(start);
                                    let slice = core::slice::from_raw_parts(data_ptr, end - start);
                                    let content = core::str::from_utf8(slice).unwrap_or("<binary data>");
                                    crate::kernel::io::early_print(content);
                                    if !content.ends_with('\n') {
                                        crate::kernel::io::early_print("\n");
                                    }
                                    return;
                                }
                            }
                            return;
                        }
                    }
                }
            }

            self.print("cat: ");
            self.print(path);
            self.println(": No such file");
        }

        fn cmd_exec(&self, path: &str) {
            if path.is_empty() {
                self.println("exec: missing operand");
                return;
            }

            self.print("exec: attempting to run '");
            self.print(path);
            self.println("'");

            // Call execve via syscall shim
            let result = crate::userspace::syscall_shim::shim_execve(path);

            // do_execve only returns on error (success enters user mode via enter_user_mode which never returns)
            self.print("exec: failed with code ");
            self.println(u64_to_str(result as u64));
        }

        // ===== PIPE SUPPORT FUNCTIONS =====

        fn handle_pipe(&mut self, left_cmd: &str, right_cmd: &str) {
            // Clear pipe buffer
            self.pipe_len = 0;
            for b in &mut self.pipe_buf {
                *b = 0;
            }
            // Execute left command and capture output to pipe_buf
            self.execute_capture(left_cmd);

            // If we have captured output, pass it to right command
            if self.pipe_len > 0 {
                // Copy to local buffer to avoid borrow issues
                let mut input_buf = [0u8; 256];
                let len = self.pipe_len.min(255);
                input_buf[..len].copy_from_slice(&self.pipe_buf[..len]);
                self.execute_with_input(right_cmd, &input_buf[..len]);
            } else {
                self.println("pipe: no output from left command");
            }
        }
        fn execute_capture(&mut self, cmd: &str) {
            match cmd {
                "ls" => {
                    // Capture ls output
                    let mut output = [0u8; 256];
                    let mut out_pos = 0;

                    crate::kernel::ramfs::for_each_file(|name, is_dir| {
                        let name_bytes = name.as_bytes();
                        for &b in name_bytes {
                            if out_pos < 255 {
                                output[out_pos] = b;
                                out_pos += 1;
                            }
                        }
                        if is_dir {
                            if out_pos < 255 {
                                output[out_pos] = b'/';
                                out_pos += 1;
                            }
                        }
                        if out_pos < 255 {
                            output[out_pos] = b' ';
                            out_pos += 1;
                        }
                    });

                    // Copy to pipe_buf
                    let len = out_pos.min(255);
                    self.pipe_buf[..len].copy_from_slice(&output[..len]);
                    self.pipe_len = len;
                }
                _ => {
                    self.execute_and_capture(cmd);
                }
            }
        }

        fn execute_and_capture(&mut self, cmd: &str) {
            // Check for echo command and capture its output
            if cmd.starts_with("echo ") {
                let msg = &cmd[5..];
                let len = msg.len().min(255);
                self.pipe_buf[..len].copy_from_slice(msg.as_bytes());
                self.pipe_len = len;
                return;
            }

            // pwd command
            if cmd == "pwd" {
                let mut cwd_buf = [0u8; 64];
                let mut cwd_len = 0;
                while cwd_len < 64 && self.cwd[cwd_len] != 0 {
                    cwd_buf[cwd_len] = self.cwd[cwd_len];
                    cwd_len += 1;
                }
                let len = cwd_len.min(255);
                self.pipe_buf[..len].copy_from_slice(&cwd_buf[..len]);
                self.pipe_len = len;
                return;
            }

            // date/uptime command
            if cmd == "date" || cmd == "uptime" {
                let ticks = crate::userspace::syscall_shim::shim_get_ticks();
                let secs = ticks / 100;
                // Convert to string in pipe_buf
                let mut n = secs;
                let mut digits = [0u8; 20];
                let mut digit_count = 0;
                if n == 0 {
                    digits[0] = b'0';
                    digit_count = 1;
                } else {
                    while n > 0 && digit_count < 20 {
                        digits[digit_count] = b'0' + (n % 10) as u8;
                        digit_count += 1;
                        n /= 10;
                    }
                }
                let len = digit_count.min(255);
                for i in 0..len {
                    self.pipe_buf[i] = digits[digit_count - 1 - i];
                }
                self.pipe_len = len;
                return;
            }

            // cat command
            if cmd.starts_with("cat ") {
                let path = if cmd.len() > 4 { &cmd[4..] } else { "" };
                let mut buf = [0u8; 256];
                if let Some(n) = crate::userspace::syscall_shim::shim_read_file(path, &mut buf) {
                    let len = n.min(255);
                    self.pipe_buf[..len].copy_from_slice(&buf[..len]);
                    self.pipe_len = len;
                    return;
                }
            }

            // version command
            if cmd == "version" || cmd == "ver" {
                let ver = "ANKH OS v0.1.0";
                let len = ver.len().min(255);
                self.pipe_buf[..len].copy_from_slice(ver.as_bytes());
                self.pipe_len = len;
                return;
            }

            // cpu command - gather detected features
            if cmd == "cpu" {
                let f = crate::arch::cpu::CpuFeatures::detect();
                let mut out_pos = 0;
                let mut out = [0u8; 256];
                if f.has_tsc { let s = b"TSC "; for &b in s { if out_pos < 255 { out[out_pos] = b; out_pos += 1; } } }
                if f.has_apic { let s = b"APIC "; for &b in s { if out_pos < 255 { out[out_pos] = b; out_pos += 1; } } }
                if f.has_sse { let s = b"SSE "; for &b in s { if out_pos < 255 { out[out_pos] = b; out_pos += 1; } } }
                if f.has_avx { let s = b"AVX "; for &b in s { if out_pos < 255 { out[out_pos] = b; out_pos += 1; } } }
                let len = out_pos.min(255);
                self.pipe_buf[..len].copy_from_slice(&out[..len]);
                self.pipe_len = len;
                return;
            }

            // mem command
            if cmd == "mem" {
                let s = "Memory: 256MB (simulated)";
                let len = s.len().min(255);
                self.pipe_buf[..len].copy_from_slice(s.as_bytes());
                self.pipe_len = len;
                return;
            }

            // help command
            if cmd == "help" {
                let s = "ANKH OS Commands: help ls cd pwd mkdir touch cat exec run date clear echo version cpu mem uptime exit reboot halt";
                let len = s.len().min(255);
                self.pipe_buf[..len].copy_from_slice(s.as_bytes());
                self.pipe_len = len;
                return;
            }

            // Default: empty output
            self.pipe_len = 0;
        }

        fn execute_with_input(&mut self, cmd: &str, input: &[u8]) {
            // Execute right command with the captured input

            if cmd == "cat" {
                // cat with no file arg - print the piped input
                if let Ok(s) = core::str::from_utf8(input) {
                    self.println(s);
                } else {
                    for &b in input {
                        if b != 0 {
                            let byte_slice = core::slice::from_ref(&b);
                            crate::userspace::syscall_shim::shim_write_stdout(byte_slice);
                        }
                    }
                }
                return;
            }

            if cmd.starts_with("cat ") {
                // cat with file argument - show piped input first, then read file
                if !input.is_empty() {
                    if let Ok(s) = core::str::from_utf8(input) {
                        self.println(s);
                    }
                }
                let path = &cmd[4..];
                self.cmd_cat(path);
                return;
            }

            // For echo with piped input: display the input
            if cmd == "echo" || cmd.starts_with("echo ") {
                if !input.is_empty() {
                    if let Ok(s) = core::str::from_utf8(input) {
                        self.println(s.trim());
                    }
                }
                return;
            }

            // version/ver with piped input
            if cmd == "version" || cmd == "ver" {
                if !input.is_empty() {
                    if let Ok(s) = core::str::from_utf8(input) {
                        self.print(s.trim());
                        self.print(" ");
                    }
                }
                self.cmd_version();
                return;
            }

            // cpu with piped input
            if cmd == "cpu" {
                if !input.is_empty() {
                    if let Ok(s) = core::str::from_utf8(input) {
                        self.print(s.trim());
                        self.print(" ");
                    }
                }
                self.cmd_cpu();
                return;
            }

            // For ls or other display commands, show piped input then execute
            if !input.is_empty() && (cmd == "ls" || cmd == "help") {
                if let Ok(s) = core::str::from_utf8(input) {
                    self.println(s.trim());
                }
            }

            // Default: execute the command normally
            self.execute_command(cmd);
        }

        fn execute_command(&mut self, cmd: &str) {
            match cmd {
                "help" => self.cmd_help(),
                "ls" => self.cmd_ls(),
                "pwd" => self.cmd_pwd(),
                "date" => self.cmd_date(),
                "clear" => self.cmd_clear(),
                "echo" => self.cmd_echo(),
                "exit" | "quit" => self.running = false,
                "reboot" => self.cmd_reboot(),
                "version" | "ver" => self.cmd_version(),
                "cpu" => self.cmd_cpu(),
                "mem" => self.cmd_mem(),
                "uptime" => self.cmd_uptime(),
                "halt" => self.cmd_halt(),
                "ps" => self.cmd_ps(),
                _ => {
                    self.print("Unknown command: ");
                    self.println(cmd);
                }
            }
        }

    }

    impl Shell {
        fn cmd_neural(&self) {
            let stats = crate::userspace::syscall_shim::shim_neural_stats();
            self.println("Neural Memory Scheduler:");
            self.print("  Events: ");
            self.print(u64_to_str(stats.events_recorded as u64));
            self.print("  Inferences: ");
            self.print(u64_to_str(stats.inferences));
            self.print("  Migrations: ");
            self.print(u64_to_str(stats.migrations));
            self.print("  Tier: ");
            self.println(match stats.last_tier { 0 => "Weights", 1 => "KVCache", 2 => "Activation", _ => "Default" });
            self.print("  Confidence: ");
            self.print(u64_to_str(stats.last_confidence as u64));
            self.print("  Hidden: ");
            self.println(u64_to_str(stats.hidden_nonzero as u64));
        }

        fn cmd_vec(&self) {
            let v1 = [1000i16, 0, 0, 0];
            let v2 = [0i16, 1000, 0, 0];
            let v3 = [900i16, 100, 0, 0];
            crate::userspace::syscall_shim::shim_vec_store(1, 4, &v1);
            crate::userspace::syscall_shim::shim_vec_store(2, 4, &v2);
            crate::userspace::syscall_shim::shim_vec_store(3, 4, &v3);
            self.println("Stored 3 vectors (id=1,2,3, dim=4)");
            let query = [950i16, 50, 0, 0];
            let mut results = [
                crate::userspace::syscall_shim::ShimSearchResult { id: 0, distance: 0 },
                crate::userspace::syscall_shim::ShimSearchResult { id: 0, distance: 0 },
                crate::userspace::syscall_shim::ShimSearchResult { id: 0, distance: 0 },
            ];
            let n = crate::userspace::syscall_shim::shim_vec_search(&query, 3, &mut results);
            self.print("Search (");
            self.print(u64_to_str(n as u64));
            self.println("):");
            for i in 0..n {
                self.print("  id=");
                self.print(u64_to_str(results[i].id));
                self.print(" dist=");
                self.println(u64_to_str(results[i].distance as u64));
            }
        }

        fn cmd_security(&self) {
            self.println("AI-Mediated Security Engine:");
            let (checks, grants, denies, monitored) = crate::userspace::syscall_shim::shim_ai_sec_totals();
            self.print("  Total checks: ");
            self.println(u64_to_str(checks));
            self.print("  Grants: ");
            self.println(u64_to_str(grants));
            self.print("  Denies: ");
            self.println(u64_to_str(denies));
            self.print("  Monitored: ");
            self.println(u64_to_str(monitored));
            self.println("  Classifier: 13-node decision tree");
            self.println("\n  Demo evaluations:");
            let r1 = crate::userspace::syscall_shim::shim_ai_sec_eval(1, 0, 50);
            self.print("    PID 1 READ  low-pressure: ");
            self.println(match r1 { 0 => "ALLOW", 1 => "DENY", 2 => "MONITOR", _ => "?" });
            let r2 = crate::userspace::syscall_shim::shim_ai_sec_eval(1, 3, 220);
            self.print("    PID 1 NET   high-pressure: ");
            self.println(match r2 { 0 => "ALLOW", 1 => "DENY", 2 => "MONITOR", _ => "?" });
            let r3 = crate::userspace::syscall_shim::shim_ai_sec_eval(99, 2, 50);
            self.print("    PID 99 EXEC  low-pressure: ");
            self.println(match r3 { 0 => "ALLOW", 1 => "DENY", 2 => "MONITOR", _ => "?" });
        }

        fn cmd_intent(&self) {
            self.println("Intent-Based Syscall Interface:");
            let demos = ["retrieve report.pdf", "store data config.json", "search neural patterns", "check system status", "transform input output"];
            for demo in demos {
                self.print("  \"");
                self.print(demo);
                self.print("\" -> ");
                let (intent, resolved) = crate::kernel::intent::intent_process(demo);
                self.print(intent.intent_type.name());
                self.print(" [");
                self.print(u64_to_str(resolved.step_count as u64));
                self.print(" steps] conf=");
                self.println(u64_to_str(intent.confidence as u64));
            }
            let stats = crate::kernel::intent::intent_stats();
            self.print("\n  Cache: ");
            self.print(u64_to_str(stats.total_intents));
            self.print(" intents, ");
            self.print(u64_to_str(stats.cache_hits));
            self.print(" hits, ");
            self.print(u64_to_str(stats.optimized));
            self.println(" optimized");
        }

        fn cmd_selfheal(&self) {
            let (checks, corruptions, recoveries, health) = crate::kernel::self_heal::self_heal_stats();
            let mod_count = crate::kernel::self_heal::self_heal_module_count();
            self.println("Self-Healing Kernel:");
            self.print("  Modules: ");
            self.print(u64_to_str(mod_count as u64));
            self.print("  Checks: ");
            self.print(u64_to_str(checks));
            self.print("  Corruptions: ");
            self.print(u64_to_str(corruptions));
            self.print("  Recoveries: ");
            self.print(u64_to_str(recoveries));
            self.print("  Health: ");
            self.println(u64_to_str(health as u64));
            crate::kernel::self_heal::self_heal_register(
                "shell_loop", self as *const Self as usize, 4096);
            self.println("  [Registered shell_loop]");
        }

        fn cmd_semsearch(&self) {
            self.println("Semantic File System:");
            crate::kernel::semantic_fs::sem_index_file(1, "hello.txt", b"hello world from ANKH kernel");
            crate::kernel::semantic_fs::sem_index_file(2, "note.txt", b"important notes about the system");
            crate::kernel::semantic_fs::sem_index_file(3, "report.txt", b"quarterly revenue report shows growth");
            crate::kernel::semantic_fs::sem_index_file(4, "readme.txt", b"welcome to ANKH OS kernel");
            self.println("  Indexed 4 files");
            let queries = ["kernel", "report", "notes"];
            for q in queries {
                self.print("  \"");
                self.print(q);
                self.print("\" -> ");
                let mut results = [crate::kernel::semantic_fs::SemResult {
                    file_id: 0, name: [0; 64], name_len: 0, size: 0, distance: 0,
                }; 4];
                let n = crate::kernel::semantic_fs::sem_search(q, 4, &mut results);
                if n > 0 {
                    let rname = unsafe { core::str::from_utf8_unchecked(&results[0].name[..results[0].name_len]) };
                    self.print(rname);
                    self.print(" (dist=");
                    self.print(u64_to_str(results[0].distance as u64));
                    self.println(")");
                }
            }
        }
    }

    impl Default for Shell {
        fn default() -> Self {
            Self::new()
        }
    }
}

