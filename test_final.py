#!/usr/bin/env python3
"""Final shell test using threading for non-blocking reads."""
import subprocess
import time
import threading
import sys

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
ISO = r"E:\vmtest\kerneltest1\ankh_new.iso"

collected = []
running = True

def reader(proc):
    """Read stdout in background thread."""
    while running:
        try:
            byte = proc.stdout.read(1)
            if byte:
                collected.append(byte)
        except:
            break

def main():
    global running, collected

    print("=== ANKH Final Shell Test ===\n")

    proc = subprocess.Popen(
        [QEMU, "-cdrom", ISO, "-m", "128M", "-nographic",
         "-serial", "stdio", "-no-reboot", "-machine", "q35"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
    )

    print(f"QEMU started (PID: {proc.pid})")

    # Start reader thread
    t = threading.Thread(target=reader, args=(proc,), daemon=True)
    t.start()

    print("Waiting for boot (15s)...")
    time.sleep(15)

    # Check what we've collected so far
    boot_text = b''.join(collected).decode('utf-8', errors='replace')

    # Count subsystem initializations
    ok_count = boot_text.count('[OK]')
    shell_ready = '[SHELL] ready' in boot_text
    has_panic = 'PANIC' in boot_text

    print(f"\n=== Boot Results ===")
    print(f"  Subsystem [OK] messages: {ok_count}")
    print(f"  Shell ready: {shell_ready}")
    print(f"  PANIC detected: {has_panic}")

    if shell_ready:
        print(f"\n=== Shell is operational! Sending commands... ===\n")

        # Send commands one at a time with delay
        cmds = ["help", "ls", "uname", "version", "mem", "ps"]

        for cmd in cmds:
            # Clear buffer
            before = len(collected)

            print(f">>> {cmd}")
            try:
                proc.stdin.write((cmd + "\r\n").encode())
                proc.stdin.flush()
            except:
                print("  [write failed]")
                continue

            time.sleep(2.0)

            # Get new output
            after = collected[before:]
            new_text = b''.join(after).decode('utf-8', errors='replace')

            # Print meaningful lines
            for line in new_text.split('\n'):
                s = line.strip()
                if not s:
                    continue
                # Skip escape sequences and QEMU noise
                if '\x1b' in s or 'GNU GRUB' in s or '(qemu)' in s:
                    continue
                print(f"  {s}")

            time.sleep(0.5)

    # Summary
    full_log = b''.join(collected).decode('utf-8', errors='replace')
    total_lines = len([l for l in full_log.split('\n') if l.strip()])

    print(f"\n=== Final Summary ===")
    print(f"  Total output lines: {total_lines}")
    print(f"  Subsystems initialized: {ok_count}")
    print(f"  Shell functional: {shell_ready}")
    print(f"  No crashes/PANIC: {not has_panic}")

    if ok_count >= 15 and shell_ready and not has_panic:
        print(f"\n=== ALL VERIFICATION PASSED ===")

    running = False
    proc.kill()
    print("QEMU terminated.")

if __name__ == "__main__":
    main()
