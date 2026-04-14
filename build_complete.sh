#!/bin/bash
# Complete ANKH Kernel Build Script
# Run this on Linux, WSL2, or Docker

set -e

echo "=== ANKH Kernel Build with Limine ==="

# Detect OS
OS=$(uname -s)

# Install dependencies
install_deps() {
    echo "Installing dependencies..."
    if [ "$OS" = "Linux" ]; then
        if command -v apt-get &> /dev/null; then
            sudo apt-get update
            sudo apt-get install -y build-essential curl xorriso grub-common
        elif command -v pacman &> /dev/null; then
            sudo pacman -Sy --noconfirm base-devel curl xorriso
        elif command -v dnf &> /dev/null; then
            sudo dnf install -y @development-tools curl xorriso
        fi
    fi
}

# Build kernel
build_kernel() {
    echo "Building kernel..."
    cargo build --release --target x86_64-unknown-none
    echo "Kernel built: target/x86_64-unknown-none/release/ankh"
}

# Download and setup Limine
setup_limine() {
    echo "Setting up Limine..."
    mkdir -p iso/boot
    
    # Download Limine binary release
    curl -L -o limine.zip "https://github.com/limine-bootloader/limine/releases/download/v10.8.0/limine-10.8.0-bin.zip" || true
    
    if [ -f limine.zip ]; then
        unzip -o limine.zip -d limine_bin/ 2>/dev/null || true
    fi
    
    # Check for limine-iso or create config
    cat > iso/boot/limine.cfg << 'EOF'
TIMEOUT: 0

:ANKH Kernel
    PROTOCOL: limine
    KERNEL_PATH: /boot/ankh
EOF
    
    # Copy kernel
    cp target/x86_64-unknown-none/release/ankh iso/boot/ankh
    
    # Copy limine files if available
    if [ -d limine_bin ]; then
        cp limine_bin/* iso/boot/ 2>/dev/null || true
    fi
}

# Create ISO
create_iso() {
    echo "Creating ISO..."
    
    # Try limine-iso first
    if [ -f iso/boot/limine-iso ] || [ -f iso/boot/limine ]; then
        limine_iso=$(find iso/boot -name "limine-iso*" -o -name "limine" | head -1)
        if [ -n "$limine_iso" ]; then
            $limine_iso -o ankh.iso iso/
            if [ $? -eq 0 ]; then
                echo "Created ankh.iso with Limine"
                return
            fi
        fi
    fi
    
    # Fallback: use xorriso
    if command -v xorriso &> /dev/null; then
        # Find limine bios boot image
        limine_bios=$(find iso/boot -name "*bios*cd*" -o -name "*bios*" | head -1)
        
        if [ -n "$limine_bios" ]; then
            xorriso -as mkisofs \
                -b "boot/$(basename $limine_bios)" \
                -no-emul-boot \
                -boot-load-size 4 \
                -boot-info-table \
                -eltorito-alt-boot \
                -e "boot/BOOTX64.EFI" \
                -no-emul-boot \
                -o ankh.iso \
                iso/ 2>/dev/null || true
        fi
        
        # If that didn't work, try simpler version
        if [ ! -f ankh.iso ] || [ ! -s ankh.iso ]; then
            xorriso -as mkisofs -o ankh.iso iso/
        fi
    fi
    
    # Final fallback: grub-mkrescue
    if [ ! -f ankh.iso ]; then
        if command -v grub-mkrescue &> /dev/null; then
            mkdir -p iso/boot/grub
            cp iso/boot/limine.cfg iso/boot/grub/grub.cfg 2>/dev/null || true
            cat > iso/boot/grub/grub.cfg << 'EOF'
set timeout=0
menuentry "ANKH Kernel" {
    multiboot2 /boot/ankh
    boot
}
EOF
            grub-mkrescue -o ankh.iso iso/
        fi
    fi
    
    if [ -f ankh.iso ]; then
        echo "Created: ankh.iso ($(stat -c%s ankh.iso) bytes)"
    else
        echo "Could not create ISO. Files prepared in iso/ directory."
    fi
}

# Run
install_deps
build_kernel
setup_limine
create_iso

echo ""
echo "=== Complete ==="
echo "Files:"
ls -lh target/x86_64-unknown-none/release/ankh ankh.iso 2>/dev/null || true
echo ""
echo "To test:"
echo "  qemu-system-x86_64 -cdrom ankh.iso -m 256M -nographic"
echo ""
echo "Or with raw kernel (requires bootloader):"
echo "  qemu-system-x86_64 -kernel target/x86_64-unknown-none/release/ankh -m 256M"
