@echo off
title ANKH Kernel
echo.
echo  ANKH Kernel - Interactive Shell
echo  ================================
echo  Wait for GRUB countdown (5s) then kernel boot.
echo  Type commands at the / $ prompt.
echo  Type 'help' to see available commands.
echo.
"C:\Program Files\qemu\qemu-system-x86_64.exe" -cdrom D:\kerneltest1\ankh_boot3.iso -m 128 -nographic -serial stdio -display none -no-reboot -no-shutdown
pause
