@echo off
REM ANKH Kernel Build Script for Windows

echo ========================================
echo Building ANKH Kernel
echo ========================================

REM Check for Rust
where rustc >nul 2>nul
if %ERRORLEVEL% NEQ 0 (
    echo ERROR: Rust not found. Please install Rust.
    exit /b 1
)

REM Add x86_64-unknown-none target if not installed
rustup target list | findstr x86_64-unknown-none >nul
if %ERRORLEVEL% NEQ 0 (
    echo Installing x86_64-unknown-none target...
    rustup target add x86_64-unknown-none
)

REM Build the kernel
echo.
echo Building kernel...
cargo build --release --target x86_64-unknown-none 2>&1

if %ERRORLEVEL% NEQ 0 (
    echo.
    echo ERROR: Build failed!
    exit /b 1
)

echo.
echo Build successful!

REM Create ISO structure
echo.
echo Creating bootable ISO structure...

REM Create directories
if not exist "iso\boot\grub" mkdir "iso\boot\grub"
if not exist "iso\boot" mkdir "iso\boot"

REM Copy kernel to boot directory
copy "target\x86_64-unknown-none\release\ankh" "iso\boot\ankh" >nul

REM Copy GRUB config (create default if not exists)
if not exist "iso\boot\grub\grub.cfg" (
    echo set timeout=0 > "iso\boot\grub\grub.cfg"
    echo menuentry "ANKH OS" { >> "iso\boot\grub\grub.cfg"
    echo     multiboot2 /boot/ankh >> "iso\boot\grub\grub.cfg"
    echo     boot >> "iso\boot\grub\grub.cfg"
    echo } >> "iso\boot\grub\grub.cfg"
)

REM Check for tools to create ISO
where grub-mkrescue >nul 2>nul
if %ERRORLEVEL% EQU 0 (
    echo Creating ISO with GRUB...
    grub-mkrescue -o target\ankh.iso iso 2>nul
    if %ERRORLEVEL% EQU 0 (
        echo Bootable ISO created: target\ankh.iso
    ) else (
        echo WARNING: Could not create ISO (grub-mkrescue failed)
    )
) else (
    where mkisofs >nul 2>nul
    if %ERRORLEVEL% EQU 0 (
        echo Creating ISO with mkisofs...
        mkisofs -quiet -boot-load-size 4 -boot-info-table -b boot/ankh -no-emul-boot -o target\ankh.iso iso
        if exist target\ankh.iso (
            echo Bootable ISO created: target\ankh.iso
        )
    ) else (
        echo WARNING: No ISO creation tools found (grub-mkrescue or mkisofs)
        echo Kernel binary is ready at: target\x86_64-unknown-none\release\ankh
    )
)

echo.
echo ========================================
echo Build Complete!
echo ========================================
echo.
echo Output files:
if exist "target\x86_64-unknown-none\release\ankh" echo   - target\x86_64-unknown-none\release\ankh (ELF)
if exist "iso\boot\ankh" echo   - iso\boot\ankh (for ISO)
if exist "target\ankh.iso" echo   - target\ankh.iso (bootable)

echo.
echo To test in QEMU:
echo   qemu-system-x86_64 -cdrom target\ankh.iso
echo   OR
echo   qemu-system-x86_64 -kernel target\x86_64-unknown-none\release\ankh -serial stdio
