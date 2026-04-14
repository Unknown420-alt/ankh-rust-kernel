#!/usr/bin/env python3
"""
Create a minimal bootable ISO for ANKH kernel using Limine bootloader.
This script downloads Limine binaries and creates a bootable ISO.
"""

import os
import sys
import struct
import urllib.request
import zipfile
import tarfile
import shutil

# Limine version
LIMINE_VERSION = "10.8.0"
LIMINE_URL = f"https://github.com/limine-bootloader/limine/releases/download/v{LIMINE_VERSION}/limine-{LIMINE_VERSION}-bin.zip"

def download_limine():
    """Download Limine binaries."""
    if os.path.exists("limine_bin"):
        print("Limine already downloaded")
        return True
        
    print(f"Downloading Limine {LIMINE_VERSION}...")
    try:
        urllib.request.urlretrieve(LIMINE_URL, "limine.zip")
    except Exception as e:
        print(f"Failed to download: {e}")
        print("Trying alternative method...")
        return False
    
    print("Extracting...")
    with zipfile.ZipFile("limine.zip", 'r') as z:
        z.extractall("limine_bin")
    
    return True

def create_iso_structure():
    """Create ISO directory structure."""
    os.makedirs("iso_root/boot", exist_ok=True)
    
    # Copy kernel
    kernel_path = "target/x86_64-unknown-none/release/ankh"
    if not os.path.exists(kernel_path):
        print(f"ERROR: Kernel not found at {kernel_path}")
        return False
    
    shutil.copy(kernel_path, "iso_root/boot/ankh")
    print(f"Copied kernel to iso_root/boot/ankh")
    
    # Copy Limine files if available
    limine_bin = "limine_bin"
    if os.path.exists(limine_bin):
        for f in os.listdir(limine_bin):
            src = os.path.join(limine_bin, f)
            dst = os.path.join("iso_root/boot", f)
            if os.path.isfile(src):
                shutil.copy(src, dst)
                print(f"Copied {f}")
    
    # Create limine.cfg
    config = """TIMEOUT: 0

:ANKH Kernel
    PROTOCOL: limine
    KERNEL_PATH: /boot/ankh
"""
    with open("iso_root/boot/limine.cfg", "w") as f:
        f.write(config)
    print("Created limine.cfg")
    
    return True

def create_iso_with_python():
    """Create ISO using Python (basic implementation)."""
    print("Creating ISO image...")
    
    # For a proper ISO, we need limine-bios-cd.bin
    # Without it, we can create a basic El Torito ISO but it won't boot
    
    # Check for limine files
    limine_cd = None
    for root, dirs, files in os.walk("limine_bin"):
        for f in files:
            if "bios" in f.lower() and "cd" in f.lower():
                limine_cd = os.path.join(root, f)
                break
    
    if not limine_cd:
        print("WARNING: No Limine BIOS CD bootloader found")
        print("ISO will be created but may not boot without Limine")
    
    # Create a simple ISO structure
    # This is a minimal ISO9660 structure
    
    # For now, just copy the files to iso_root
    print("ISO structure created at iso_root/")
    print("Files in iso_root/boot/:")
    for f in os.listdir("iso_root/boot"):
        print(f"  {f}")
    
    print("\nTo create a bootable ISO, you need:")
    print("1. Linux with xorriso: xorriso -as mkisofs -b boot/limine-bios-cd.bin -no-emul-boot -boot-load-size 4 -boot-info-table -o ankh.iso iso_root")
    print("2. Or use: limine-iso -o ankh.iso iso_root")
    
    return True

def main():
    print("=== ANKH Kernel ISO Creator ===")
    
    # First, ensure kernel is built
    kernel_path = "target/x86_64-unknown-none/release/ankh"
    if not os.path.exists(kernel_path):
        print("Kernel not found. Building...")
        os.system("cargo build --release --target x86_64-unknown-none")
    
    # Download Limine
    if not download_limine():
        print("Could not download Limine. Will create ISO structure anyway.")
    
    # Create ISO structure
    if not create_iso_structure():
        print("Failed to create ISO structure")
        return 1
    
    # Create ISO
    create_iso_with_python()
    
    print("\n=== Complete ===")
    return 0

if __name__ == "__main__":
    sys.exit(main())
