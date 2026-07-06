# ANKH Kernel - QEMU Launch Guide for Interactive Serial Input
#
# Option 1: Launch QEMU directly in a new console window
#   This connects serial to the terminal - type commands directly.
#
# Option 2: Use the Python wrapper script for automated command testing

# === OPTION 1: Direct terminal launch ===
# Run this from any cmd/PowerShell window:
#
#   "C:\Program Files\qemu\qemu-system-x86_64.exe" ^
#     -cdrom D:\kerneltest1\ankh_boot3.iso ^
#     -m 128 -nographic -serial stdio -display none ^
#     -no-reboot -no-shutdown
#
# Then type commands at the / $ prompt.
# If -serial stdio fails, use Option 2.

# === OPTION 2: Python wrapper with QMP loopback ===
# Run: python D:\kerneltest1\ankh_interactive.py
