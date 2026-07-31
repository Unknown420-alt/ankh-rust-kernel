@echo off
title ANKH Kernel TUI
echo.
echo  ========================================
echo   ANKH Kernel TUI
echo  ========================================
echo   SDL window = the TUI graphics
echo   This window = type commands here
echo   Press Enter after each command
echo  ========================================
echo.
"C:\Program Files\QEMU\qemu-system-x86_64.exe" -kernel E:\vmtest\kerneltest1\ankh.bin -m 256 -display sdl -vga virtio -serial stdio -monitor none -no-reboot -no-shutdown
pause
