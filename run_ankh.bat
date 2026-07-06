@echo off
echo ANKH Kernel - Interactive Serial Console
echo ==========================================
echo Type commands at the / $ prompt
echo Press Ctrl+C to exit
echo.
"C:\Program Files\QEMU\qemu-system-x86_64.exe" -kernel D:\kerneltest1\target\x86_64-unknown-none\release\ankh -m 128 -nographic -serial stdio -no-reboot
pause
