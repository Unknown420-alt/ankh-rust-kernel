//! ANKH Shell - Simple Command Shell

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

        pub fn print(&self, s: &str) {
            unsafe {
                crate::arch::vga::print(s);
            }
        }

        pub fn println(&self, s: &str) {
            self.print(s);
            self.print("\n");
        }

        pub fn run(&mut self) {
            self.println("ANKH Shell v0.1.0");
            self.println("Type 'help' for commands\n");

            while self.running {
                self.prompt();
                self.process_key();
            }
        }

        fn prompt(&self) {
            let mut i = 0;
            while self.cwd[i] != 0 && i < 64 {
                i += 1;
            }
            unsafe {
                crate::arch::vga::print(core::str::from_utf8_unchecked(&self.cwd[..i]));
            }
            self.print(" $ ");
        }

        fn process_key(&mut self) {
            // Simple single-key command detection
            if crate::arch::keyboard::keyboard::has_key() {
                if let Some(k) = crate::arch::keyboard::keyboard::read() {
                    if let Some(c) = crate::arch::keyboard::keyboard::to_ascii(k) {
                        // Echo character
                        unsafe {
                            crate::arch::vga::print(core::str::from_utf8_unchecked(
                                core::slice::from_raw_parts(&c as *const char as *const u8, 1),
                            ));
                        }

                        // Handle Enter key
                        if c == '\n' {
                            self.println("");
                            self.handle_command();
                            self.reset_buffer();
                        }
                        // Handle backspace
                        else if c == '\x08' && self.buf_pos > 0 {
                            self.buf_pos -= 1;
                            self.buf[self.buf_pos] = 0;
                        }
                        // Add to buffer
                        else if self.buf_pos < 63 && c != '\x00' {
                            self.buf[self.buf_pos] = c as u8;
                            self.buf_pos += 1;
                        }
                    }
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

            match cmd_str {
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
            self.println("  cd <dir> - Change directory");
            self.println("  pwd      - Print working directory");
            self.println("  mkdir    - Create directory");
            self.println("  touch    - Create file");
            self.println("  cat <file> - Display file");
            self.println("  exec <file> - Execute program");
            self.println("  run <file>  - Execute program");
            self.println("  date     - Show current date/time");
            self.println("  clear    - Clear screen");
            self.println("  echo     - Echo text");
            self.println("  version  - Show OS version");
            self.println("  cpu      - Show CPU info");
            self.println("  mem      - Show memory info");
            self.println("  uptime   - Show system uptime");
            self.println("  exit     - Exit shell");
            self.println("  reboot   - Reboot system");
            self.println("  halt     - Halt system");
            self.println("  ps       - List processes");
            self.println("  kill <pid> - Kill a process");
            self.println("  cmd1 | cmd2 - Pipe output of cmd1 to cmd2");
        }

        fn cmd_ls(&self) {
            let mut has_files = false;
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
            let ticks = crate::kernel::time::get_ticks();
            let secs = ticks / 100;
            self.print("Uptime: ");
            self.print(u64_to_str(secs));
            self.println(" seconds");
        }

        fn cmd_clear(&self) {
            unsafe {
                crate::arch::vga::clear();
            }
        }

        fn cmd_echo(&self) {
            let msg = core::str::from_utf8(&self.buf[5..self.buf_pos]).unwrap_or("");
            self.println(msg);
        }

        fn cmd_reboot(&self) {
            self.println("Rebooting...");
            unsafe {
                crate::arch::cpu::reboot();
            }
        }

        fn cmd_halt(&self) {
            self.println("System halted.");
            loop {
                unsafe {
                    core::arch::asm!("hlt");
                }
            }
        }

        fn cmd_ps(&self) {
            self.println("PID  STATE    NAME");
            for i in 0..crate::kernel::process::MAX_PROCESSES {
                if let Some(p) = crate::kernel::process::get_process_by_index(i) {
                    let pid_str = u64_to_str(p.pid as u64);
                    let state_str = match p.state {
                        crate::kernel::process::ProcessState::Running => "RUNNING",
                        crate::kernel::process::ProcessState::Sleeping => "SLEEP",
                        crate::kernel::process::ProcessState::Stopped => "STOP",
                        crate::kernel::process::ProcessState::Zombie => "ZOMBIE",
                        crate::kernel::process::ProcessState::Created => "CREATED",
                    };
                    let name_len = p.name.iter().position(|&c| c == 0).unwrap_or(64);
                    let name_str = unsafe { core::str::from_utf8_unchecked(&p.name[..name_len]) };

                    self.print(pid_str);
                    self.print("    ");
                    self.print(state_str);
                    self.print("  ");
                    self.println(name_str);
                }
            }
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

            if crate::kernel::process::kill_process(pid, 9) {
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
            let ticks = crate::kernel::time::get_ticks();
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
                    crate::kernel::ramfs::find_file(parent_name)
                        .map(|i| i.inode_num)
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

            // Look up the name
            match crate::kernel::ramfs::find_file(lookup) {
                Some(inode) => {
                    // Verify it's a directory
                    if inode.file_type != crate::kernel::vfs::FileType::Directory {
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

                    self.cwd_inode = inode.inode_num;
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
            if let Some(inode) = crate::kernel::ramfs::find_file(parent) {
                if inode.file_type == crate::kernel::vfs::FileType::Directory {
                    return Ok(());
                } else {
                    return Err("Not a directory");
                }
            }
            // Try without leading '/' (for init-created dirs like "bin", "tmp")
            if parent.starts_with('/') {
                let stripped = &parent[1..];
                if let Some(inode) = crate::kernel::ramfs::find_file(stripped) {
                    if inode.file_type == crate::kernel::vfs::FileType::Directory {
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
            if crate::kernel::ramfs::find_file(trimmed).is_some() {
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

            // Create directory in RAMFS
            match crate::kernel::ramfs::create_dir(trimmed) {
                Some(_) => {
                    /* success, silent by convention */
                }
                None => {
                    self.print("mkdir: cannot create directory '");
                    self.print(path);
                    self.println("': No space left or resource busy");
                }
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
            if crate::kernel::ramfs::find_file(trimmed).is_some() {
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

            // Create file in RAMFS with empty content
            match crate::kernel::ramfs::create_file(trimmed, b"") {
                Some(_) => {
                    /* success, silent by convention */
                }
                None => {
                    self.print("touch: cannot touch '");
                    self.print(path);
                    self.println("': No space left or resource busy");
                }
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
            if let Some(inode) = crate::kernel::ramfs::find_file(path) {
                if inode.file_type == crate::kernel::vfs::FileType::Directory {
                    self.print("cat: ");
                    self.print(path);
                    self.println(": Is a directory");
                    return;
                }
            }

            // Try to read file from RAMFS
            if let Some((start, end)) = crate::kernel::ramfs::read_file_by_name(path) {
                if let Some(data) = crate::kernel::ramfs::get_file_data(start, end) {
                    // Print the file content as a string
                    let content = core::str::from_utf8(data).unwrap_or("<binary data>");
                    self.print(content);
                    // Add trailing newline if file doesn't end with one
                    if !content.is_empty() && !content.ends_with('\n') {
                        self.print("\n");
                    }
                    return;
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

            // Call execve syscall
            let result = unsafe {
                let path_bytes = path.as_bytes();
                let mut path_buf = [0u8; 256];
                path_buf[..path_bytes.len()].copy_from_slice(path_bytes);

                let argv: [*const u8; 1] = [path_buf.as_ptr()];
                let envp: [*const u8; 1] = [core::ptr::null()];

                crate::kernel::syscall::do_execve(path_buf.as_ptr(), argv.as_ptr(), envp.as_ptr())
            };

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
                let ticks = crate::kernel::time::get_ticks();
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
                if let Some((start, end)) = crate::kernel::ramfs::read_file_by_name(path) {
                    if let Some(data) = crate::kernel::ramfs::get_file_data(start, end) {
                        let len = data.len().min(255);
                        self.pipe_buf[..len].copy_from_slice(&data[..len]);
                        self.pipe_len = len;
                        return;
                    }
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
                            unsafe {
                                crate::arch::vga::print(core::str::from_utf8_unchecked(
                                    core::slice::from_raw_parts(&b as *const u8 as *const u8, 1),
                                ));
                            }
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

    impl Default for Shell {
        fn default() -> Self {
            Self::new()
        }
    }
}

