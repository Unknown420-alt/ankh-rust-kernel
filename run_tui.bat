@echo off
echo ============================================
echo  ANKH Kernel TUI - Direct Serial Mode
echo ============================================
echo  The TUI will appear in the SDL window.
echo  Type commands in THIS terminal window.
echo  Press Ctrl+C to exit.
echo ============================================
echo.
"C:\Program Files\QEMU\qemu-system-x86_64.exe" -kernel E:\vmtest\kerneltest1\ankh.bin -m 256 -display sdl -vga virtio -serial stdio -monitor none -no-reboot -no-shutdown
pause
