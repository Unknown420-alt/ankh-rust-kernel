#!/usr/bin/env python3
"""Launch ring3_syscall test via QEMU stdin/stdout."""
import subprocess
import time
import threading
import sys

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
ISO = r"E:\vmtest\kerneltest1\ankh_new.iso"

output_lines = []
running = True

def reader(proc):
    global running
    buf = b""
    while running:
        try:
            byte = proc.stdout.read(1)
            if byte:
                buf += byte
                if byte == b'\n' or byte == b'\r':
                    line = buf.decode('utf-8', errors='replace').strip()
                    if line:
                        output_lines.append(line)
                        # Print interesting lines in real-time
                        if any(k in line for k in ['PASS', 'FAIL', 'R3_SYSCALL', 'ring3', 'COMPLETE', 'PANIC', 'entering ring', 'blob']):
                            print(f"  >> {line}")
                    buf = b""
        except:
            break

def main():
    global running

    print("=== Ring-3 Syscall Test ===\n")

    proc = subprocess.Popen(
        [QEMU, "-cdrom", ISO, "-m", "128M", "-nographic",
         "-serial", "stdio", "-no-reboot", "-machine", "q35"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
    )

    print(f"QEMU started (PID: {proc.pid})")

    t = threading.Thread(target=reader, args=(proc,), daemon=True)
    t.start()

    print("Waiting for boot (15s)...")
    time.sleep(15)

    # Check if shell is ready
    shell_ready = any('[SHELL] ready' in line for line in output_lines)
    if not shell_ready:
        print("Shell not ready!")
        for line in output_lines[-10:]:
            print(f"  {line}")
        running = False
        proc.kill()
        return

    print("Shell ready! Sending ring3_syscall command...\n")

    # Send command character by character
    cmd = "ring3_syscall"
    for ch in cmd:
        try:
            proc.stdin.write(ch.encode())
            proc.stdin.flush()
        except:
            pass
        time.sleep(0.05)
    # Send Enter
    try:
        proc.stdin.write(b"\r\n")
        proc.stdin.flush()
    except:
        pass

    # Wait for ring-3 test to complete
    print("Waiting for ring-3 test (10s)...")
    time.sleep(10)

    # Print all captured output
    print("\n=== Full Ring-3 Test Output ===\n")
    for line in output_lines:
        if not line:
            continue
        # Filter noise
        if any(skip in line for skip in ['GNU GRUB', 'SeaBIOS', 'iPXE', 'Booting from', 'press Ctrl']):
            continue
        if '\x1b' in line:
            continue
        print(f"  {line}")

    # Summary
    pass_count = sum(1 for l in output_lines if 'PASS' in l)
    fail_count = sum(1 for l in output_lines if 'FAIL' in l)
    complete = any('COMPLETE' in l for l in output_lines)

    print(f"\n=== Summary ===")
    print(f"  PASS: {pass_count}")
    print(f"  FAIL: {fail_count}")
    print(f"  Completed: {complete}")

    if pass_count > 0 and fail_count == 0 and complete:
        print(f"\n=== RING-3 SYSCALL TEST PASSED ===")

    running = False
    proc.kill()
    print("QEMU terminated.")

if __name__ == "__main__":
    main()
