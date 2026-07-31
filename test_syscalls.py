#!/usr/bin/env python3
"""Test ANKH kernel syscalls via serial console."""
import subprocess
import time
import threading

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
ISO = r"E:\vmtest\kerneltest1\ankh_new.iso"

collected = []
running = True

def reader(proc):
    global collected, running
    while running:
        try:
            byte = proc.stdout.read(1)
            if byte:
                collected.append(byte)
        except:
            break

def main():
    global running, collected

    print("=== ANKH Syscall Interface Test ===\n")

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

    boot_text = b''.join(collected).decode('utf-8', errors='replace')
    shell_ready = '[SHELL] ready' in boot_text

    if not shell_ready:
        print("Shell not ready!")
        running = False
        proc.kill()
        return

    print("Shell ready! Sending test_syscalls command...\n")

    # Clear buffer position
    before = len(collected)

    # Send the test command
    try:
        proc.stdin.write(b"test_syscalls\r\n")
        proc.stdin.flush()
    except:
        print("Failed to write command")
        running = False
        proc.kill()
        return

    # Wait for response
    print("Waiting for test output (10s)...")
    time.sleep(10)

    # Get new output
    after = collected[before:]
    response = b''.join(after).decode('utf-8', errors='replace')

    # Print clean output
    print("=== SYSCALL TEST OUTPUT ===\n")
    for line in response.split('\n'):
        s = line.strip()
        if not s:
            continue
        # Skip escape sequences and noise
        if '\x1b' in s:
            continue
        if 'GNU GRUB' in s or '(qemu)' in s or 'SeaBIOS' in s or 'iPXE' in s:
            continue
        if s.startswith('Booting from'):
            continue
        print(f"  {s}")

    # Check results
    pass_count = response.count('PASS')
    fail_count = response.count('FAIL')
    total = pass_count + fail_count

    print(f"\n=== RESULTS ===")
    print(f"  Tests passed: {pass_count}")
    print(f"  Tests failed: {fail_count}")
    print(f"  Total tests: {total}")

    # Check for specific syscall validation
    if 'pointer validation works' in response:
        print(f"  Pointer validation: VERIFIED")
    if 'EINVAL' in response:
        print(f"  EINVAL error code: VERIFIED")

    if fail_count == 0 and pass_count > 0:
        print(f"\n=== ALL SYSCALL TESTS PASSED ===")

    running = False
    proc.kill()
    print("QEMU terminated.")

if __name__ == "__main__":
    main()
