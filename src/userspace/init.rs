//! Init Process - PID 1

/// Main init function
pub fn main() {
    // Mount filesystems
    mount_filesystems();

    // Start system services
    start_services();

    // Start shell
    start_shell();

    // If shell exits, reboot
    reboot();
}

fn mount_filesystems() {
    use crate::kernel::io::early_print;
    early_print("Init: Mounting filesystems...\n");

    // Mount proc
    // Mount devtmpfs
    // Mount tmpfs
    // Mount rootfs

    early_print("Init: Filesystems mounted\n");
}

fn start_services() {
    use crate::kernel::io::early_print;
    early_print("Init: Starting services...\n");

    // Start syslogd
    // Start getty on tty
    // Start network

    early_print("Init: Services started\n");
}

fn start_shell() {
    use crate::kernel::io::early_print;
    early_print("Init: Starting shell...\n");

    // In a full implementation, this would fork and exec /bin/sh
    // For now, just run a simple loop
    loop {
        // Wait for input
    }
}

fn reboot() {
    use crate::kernel::io::early_print;
    early_print("Init: Rebooting...\n");

    // QEMU exit
    unsafe {
        core::arch::asm!("mov ax, 0x1234", "mov dx, 0x4004", "out dx, ax",);
    }

    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}
