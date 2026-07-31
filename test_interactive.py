#!/usr/bin/env python3
"""Test ANKH kernel shell interactively via QEMU serial pipe."""
import subprocess
import time
import sys
import os
import select

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
ISO = r"E:\vmtest\kerneltest1\ankh_new.iso"

def main():
    print("=== ANKH Interactive Shell Test ===\n")

    proc = subprocess.Popen(
        [QEMU, "-cdrom", ISO, "-m", "128M", "-nographic",
         "-serial", "stdio", "-no-reboot", "-machine", "q35"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )

    print(f"QEMU started (PID: {proc.pid})")
    print("Waiting for boot...\n")

    # Wait for shell to be ready by reading output
    boot_output = ""
    shell_ready = False
    start = time.time()

    while time.time() - start < 20:
        try:
            # Read available output
            import msvcrt
            if msvcrt.kbhit():
                ch = msvcrt.getwch()
                if ch == '\x03':  # Ctrl+C
                    break
        except:
            pass

        # Read from stdout
        try:
            chunk = proc.stdout.read1(4096) if hasattr(proc.stdout, 'read1') else b''
            if chunk:
                text = chunk.decode('utf-8', errors='replace')
                boot_output += text
                # Print only kernel messages (skip GRUB noise)
                for line in text.split('\n'):
                    stripped = line.strip()
                    if stripped and not stripped.startswith('[') == False:
                        if '[OK]' in stripped or '[SHELL]' in stripped or 'ERROR' in stripped or 'PANIC' in stripped:
                            print(f"  {stripped}")
                if '[SHELL] ready' in boot_output:
                    shell_ready = True
                    break
        except Exception as e:
            pass

        time.sleep(0.1)

    if not shell_ready:
        print("Shell did not become ready within timeout")
        # Print what we got
        for line in boot_output.split('\n'):
            s = line.strip()
            if s and ('[OK]' in s or '[SHELL]' in s or 'ERROR' in s or 'PANIC' in s):
                print(f"  {s}")

    print("\n=== Shell Ready! Testing commands ===\n")

    # Send commands
    commands = ["help", "ls", "uname", "whoami", "version", "mem", "ps"]

    for cmd in commands:
        print(f">>> {cmd}")
        try:
            proc.stdin.write((cmd + "\r\n").encode())
            proc.stdin.flush()
        except:
            pass

        time.sleep(1.0)

        # Read response
        try:
            chunk = proc.stdout.read1(8192) if hasattr(proc.stdout, 'read1') else b''
            if chunk:
                text = chunk.decode('utf-8', errors='replace')
                for line in text.split('\n'):
                    s = line.strip()
                    if s:
                        print(f"  {s}")
        except:
            pass

    print("\n=== Test complete ===")
    proc.kill()
    print("QEMU terminated.")

if __name__ == "__main__":
    main()
