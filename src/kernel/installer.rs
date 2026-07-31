//! Installer stub for ANKH OS.

use crate::kernel::io::early_print;

pub fn init() {
    early_print("[INSTALLER] Stub initialized\n");
}

pub fn show_install_wizard() {
    early_print("\n");
    early_print("=== ANKH OS Installer ===\n");
    early_print("\n");
    early_print("Step 1: Detecting disks...\n");
    early_print("  Found: ATA Primary Master\n");
    early_print("Step 2: Partitioning...\n");
    early_print("  Creating MBR partition table...\n");
    early_print("  Partition 1: 30 MB FAT32 (boot)\n");
    early_print("Step 3: Formatting FAT32...\n");
    early_print("  Formatting /dev/hda1 as FAT32...\n");
    early_print("Step 4: Installing system files...\n");
    early_print("  Copying kernel image...\n");
    early_print("  Copying shell binary...\n");
    early_print("  Copying init scripts...\n");
    early_print("Step 5: Configuring bootloader...\n");
    early_print("  Installing GRUB to /dev/hda...\n");
    early_print("\n");
    early_print("Installation complete!\n");
    early_print("System is ready to boot.\n");
}
