# ANKH Kernel - Package Build Script (Windows)
# Builds kernel, assembles user_test.elf, applies PVH fix, creates test image

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $ProjectRoot

Write-Host "=== ANKH Kernel Build ==="
Write-Host ""

# Step 1: Assemble user_test.elf if .asm is newer
Write-Host "[1/4] Checking user_test.elf..."
$asmPath = Join-Path $ProjectRoot "user_test.asm"
$elfPath = Join-Path $ProjectRoot "user_test.elf"

$needsRebuild = $false
if (-not (Test-Path $elfPath)) {
    Write-Host "  -> user_test.elf not found, will build"
    $needsRebuild = $true
} elseif ((Get-Item $asmPath).LastWriteTime -gt (Get-Item $elfPath).LastWriteTime) {
    Write-Host "  -> user_test.asm is newer, rebuilding"
    $needsRebuild = $true
} else {
    Write-Host "  -> user_test.elf is up to date"
}

if ($needsRebuild) {
    Write-Host "  -> Assembling via WSL..."
    $wsl_asm_path = "/mnt/e/" + ($asmPath -replace ':', '' -replace '\\', '/')
    $wsl_elf_path = "/mnt/e/" + ($elfPath -replace ':', '' -replace '\\', '/')
    $wsl_out = wsl bash -c "as -64 -o /tmp/user_test.o $wsl_asm_path 2>&1 && ld -o $wsl_elf_path -Ttext=0x400000 /tmp/user_test.o 2>&1"
    if ($LASTEXITCODE -ne 0) {
        Write-Host "  -> WSL assembly FAILED: $wsl_out"
        Write-Host "  -> Using existing user_test.elf (if present)"
    } else {
        Write-Host "  -> user_test.elf assembled successfully"
    }
}

# Step 2: Build Rust kernel
Write-Host "[2/4] Building kernel..."
cargo build --release
if ($LASTEXITCODE -ne 0) {
    Write-Host "ERROR: Kernel build failed!"
    exit 1
}
Write-Host "  -> Kernel built: target\x86_64-unknown-none\release\ankh"

# Step 3: Apply PVH fix (for QEMU -kernel boot)
Write-Host "[3/4] Applying PVH fix..."
$kernelBin = Join-Path $ProjectRoot "target\x86_64-unknown-none\release\ankh"
$kernelFixed = Join-Path $ProjectRoot "target\ankh-pvh.elf"
$fixScript = Join-Path $ProjectRoot "fix_pvh_exact.py"

if (Test-Path $fixScript) {
    python $fixScript $kernelBin $kernelFixed 2>&1
    if ($LASTEXITCODE -eq 0) {
        Write-Host "  -> PVH-fixed kernel: $kernelFixed"
    } else {
        Write-Host "  -> PVH fix failed, using original binary"
        Copy-Item $kernelBin $kernelFixed -Force
    }
} else {
    Write-Host "  -> PVH fix script not found, copying original"
    Copy-Item $kernelBin $kernelFixed -Force
}

# Step 4: Create bootable image
Write-Host "[4/4] Creating bootable image..."
$imgPath = Join-Path $ProjectRoot "target\ankh_boot.img"
$isoPath = Join-Path $ProjectRoot "target\ankh.iso"

# Use create-image.ps1 if it exists
$createImgScript = Join-Path $ProjectRoot "create-image.ps1"
if (Test-Path $createImgScript) {
    & $createImgScript -KernelBin $kernelFixed -OutputImg $imgPath -OutputIso $isoPath
} else {
    Write-Host "  -> create-image.ps1 not found, creating minimal floppy image..."
    # Create 1.44MB floppy with bootloader and kernel at 0x100000
    $floppySize = 1474560
    $imgData = New-Object byte[] $floppySize
    
    # Simple bootloader: enter 32-bit protected mode and jump to 0x100000
    # (minimal stub - exits immediately)
    $bootSector = @(
        0xFA,                                           # cli
        0x31, 0xC0,                                     # xor ax,ax
        0x8E, 0xD8,                                     # mov ds,ax
        0x8E, 0xC0,                                     # mov es,ax  
        0x8E, 0xD0,                                     # mov ss,ax
        0xBC, 0x00, 0x7C,                               # mov sp,0x7C00
        0xFB,                                           # sti
        0xB8, 0x01, 0x03, 0xBB, 0x0F, 0x00,            # mov ax,0301; mov bx,0x0F
        0xB4, 0x02, 0xB0, 0x00, 0x30, 0xE4,            # int 10h setup
        0xCD, 0x10,                                     # int 10h
        # Boot message
        0xBE, 0x3E, 0x7C,                               # mov si, message
        0xAC,                                           # lodsb
        0x08, 0xC0,                                     # or al,al
        0x74, 0x06,                                     # jz done
        0xB4, 0x0E,                                     # mov ah,0x0E
        0xCD, 0x10,                                     # int 10h
        0xEB, 0xF6,                                     # jmp print loop
        # Done: halt
        0xF4,                                           # hlt
        0xEB, 0xFD,                                     # jmp $-1
        # Message
        0x0D, 0x0A, "A", "N", "K", "H", " ", "K", "e", "r", "n", "e", "l", 0x0D, 0x0A, 0x00
    )
    
    for ($i = 0; $i -lt $bootSector.Length -and $i -lt 510; $i++) {
        $imgData[$i] = $bootSector[$i]
    }
    $imgData[510] = 0x55
    $imgData[511] = 0xAA
    
    [System.IO.File]::WriteAllBytes($imgPath, $imgData)
    Write-Host "  -> Minimal boot image created: $imgPath"
}

Write-Host ""
Write-Host "=== Build Complete ==="
Write-Host "Kernel:    $kernelFixed"
Write-Host "Boot img:  $imgPath"
Write-Host ""
Write-Host "To test with QEMU:"
Write-Host "  qemu-system-x86_64 -kernel $kernelFixed -m 128 -display none -serial stdio -no-reboot"
Write-Host "  qemu-system-x86_64 -drive file=$imgPath,format=raw -m 128 -display none -serial stdio -no-reboot"
