# ANKH Kernel - Create Bootable Disk Image
# Creates a floppy disk image with embedded bootloader

param(
    [string]$KernelBin = "target\x86_64-unknown-none\release\ankh",
    [string]$OutputImg = "target\ankh.img",
    [string]$OutputIso = "target\ankh.iso"
)

$ErrorActionPreference = "Stop"

# Bootloader code (16-bit, 512 bytes)
$bootSector = @(
    # Boot sector code
    0xB4, 0x03, 0x30, 0xE4, 0xCD, 0x10,   # mov ah,3; xor al,al; int 10h - clear screen
    0xB8, 0x01, 0x03, 0xBB, 0x0F, 0x00,   # mov ax,0301; mov bx,000F; - setup
    0xB4, 0x02, 0xB0, 0x00, 0x30, 0xE4,   # mov ah,02; mov al,00
    0xCD, 0x10,                             # int 10h
    0xB8, 0x00, 0x00, 0x8E, 0xD0,         # mov ax,0000; mov ss,ax
    0xBC, 0x00, 0x7C,                       # mov sp,7C00
    0xFB,                                   # sti
    0xB8, 0x00, 0x00, 0x8E, 0xD8,         # mov ax,0000; mov ds,ax
    0xB8, 0x88, 0xE5, 0x8E, 0xC0,         # mov ax,E588; mov es,ax
    0xBE, 0x80, 0x00, 0xAC, 0x28, 0xC0,   # mov si,0080; lodsb; and al,al
    0x74, 0x06,                            # jz +6
    0xB4, 0x0E, 0xCD, 0x10,               # mov ah,0E; int 10h
    0xEB, 0xF6,                            # jmp -10
    0xBE, 0x1E, 0x01, 0xAC, 0x28, 0xC0,   # mov si,011E; lodsb; and al,al
    0x74, 0x06,                            # jz +6
    0xB4, 0x0E, 0xCD, 0x10,               # mov ah,0E; int 10h
    0xEB, 0xF6,                            # jmp -10
    0xB8, 0x00, 0x00,                     # Print "Loading..."
    0x8E, 0xD0,
    0xB8, 0x90, 0x00, 0x8E, 0xC0,
    0xBE, 0x3E, 0x01, 0xAC, 0x28, 0xC0,
    0x74, 0x06,
    0xB4, 0x0E, 0xCD, 0x10,
    0xEB, 0xF6,
    # Enable A20
    0xE4, 0x92,                            # in al,92
    0x0C, 0x02,                            # or al,02
    0xE6, 0x92,                            # out 92,al
    0xFA,                                   # cli
    # Load GDT
    0x66, 0x0F, 0x01, 0x16, 0x44, 0x7C,   # lgdt [gdt64]
    # Enable PE in CR0
    0x0F, 0x20, 0xC0,                      # mov eax,cr0
    0x66, 0x0C, 0x01,                       # or eax,1
    0x0F, 0x22, 0xC0,                      # mov cr0,eax
    # Jump to 32-bit
    0xEA, 0x20, 0x00, 0x08, 0x00,         # jmp 08:0020 (far jump)
    
    # Boot message
    0x0D, 0x0A, "A", "N", "K", "H", " ", "O", "S", " ", "v", "0", ".", "1", ".", "0", 0x0D, 0x0A, 0x00,
    "L", "o", "a", "d", "i", "n", "g", ".", ".", ".", 0x0D, 0x0A, 0x00,
    
    # GDT
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,  # null
    0xFF, 0xFF, 0x00, 0x00, 0x00, 0x9A, 0xCF, 0x00,  # code
    0xFF, 0xFF, 0x00, 0x00, 0x00, 0x92, 0xCF, 0x00,  # data
    0x00, 0x00,                               # GDT limit
    
    # 32-bit mode start
    0x90, 0x90, 0x90, 0x90,                 # nops
    0x66, 0xB8, 0x10, 0x00,                 # mov ax,10
    0x66, 0x8E, 0xD8,                       # mov ds,ax
    0x66, 0x8E, 0xC0,                       # mov es,ax
    0x66, 0x8E, 0xE0,                       # mov fs,ax
    0x66, 0x8E, 0xE8,                       # mov gs,ax
    0x66, 0x8E, 0xD0,                       # mov ss,ax
    0x66, 0xBC, 0x00, 0x10, 0x00, 0x00,     # mov esp,100000
    0x66, 0xB8, 0x00, 0x00, 0x10, 0x00,     # mov eax,100000
    0x66, 0xFF, 0xE0,                       # jmp eax
    0x00, 0x00, 0x00, 0x00                  # padding
)

Write-Host "Creating ANKH Bootable Image..."

# Create 1.44MB floppy image
$floppySize = 1474560
$imgData = New-Object byte[] $floppySize

# Copy boot sector (first 512 bytes)
for ($i = 0; $i -lt 256 -and $i -lt $bootSector.Length; $i++) {
    $imgData[$i] = $bootSector[$i]
}

# Read kernel binary
if (Test-Path $KernelBin) {
    $kernel = [System.IO.File]::ReadAllBytes($KernelBin)
    Write-Host "Kernel size: $($kernel.Length) bytes"
    
    # Copy kernel at 0x100000 (1MB)
    $kernelOffset = 0x100000
    [Array]::Copy($kernel, 0, $imgData, $kernelOffset, $kernel.Length)
} else {
    Write-Host "ERROR: Kernel not found at $KernelBin"
    exit 1
}

# Write boot signature (0xAA55 at offset 510)
$imgData[510] = 0x55
$imgData[511] = 0xAA

# Save image
[System.IO.File]::WriteAllBytes($OutputImg, $imgData)
Write-Host "Created: $OutputImg"

# Try to create ISO
Write-Host "Attempting to create ISO..."

# Check for tools
$mkisofs = Get-Command mkisofs -ErrorAction SilentlyContinue
$grub = Get-Command grub-mkrescue -ErrorAction SilentlyContinue

if ($mkisofs) {
    # Create temp directory structure
    $tempDir = "iso_build"
    if (Test-Path $tempDir) { Remove-Item $tempDir -Recurse -Force }
    New-Item -ItemType Directory -Path "$tempDir\boot" | Out-Null
    
    Copy-Item $OutputImg "$tempDir\boot\ankh.img"
    @"
set timeout=0
menuentry "ANKH OS" {
    multiboot /boot/ankh.img
    boot
}
"@ | Out-File "$tempDir\boot\grub\grub.cfg" -Encoding ASCII
    
    & mkisofs -b boot/ankh.img -no-emul-boot -o $OutputIso $tempDir 2>$null
    if (Test-Path $OutputIso) {
        Write-Host "Created: $OutputIso"
    }
    Remove-Item $tempDir -Recurse -Force -ErrorAction SilentlyContinue
} else {
    Write-Host "Note: Install mkisofs or grub-mkrescue for ISO creation"
}

Write-Host ""
Write-Host "=== BUILD COMPLETE ===" -ForegroundColor Green
Write-Host "Bootable image: $OutputImg"
if (Test-Path $OutputIso) { Write-Host "ISO image: $OutputIso" }
Write-Host ""
Write-Host "To test with QEMU:" -ForegroundColor Yellow
Write-Host "  qemu-system-x86_64 -drive format=raw,file=$OutputImg"
Write-Host "  OR"
Write-Host "  qemu-system-x86_64 -cdrom $OutputIso"
