#!/usr/bin/env python3
"""Test exec /bin/user_test from the shell."""
import subprocess
import time
import threading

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
                        if any(k in line for k in ['PASS', 'FAIL', 'EXEC', 'exec', 'Hello', 'Syscalls', 'SHELL', 'user_test', 'ELF', 'Loaded', 'Entering']):
                            print(f"  >> {line}")
                    buf = b""
        except:
            break

def main():
    global running

    print("=== Exec Test ===\n")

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

    print("Waiting for boot (20s)...")
    time.sleep(20)

    shell_ready = any('[SHELL] ready' in line for line in output_lines)
    print(f"Shell ready: {shell_ready}")

    if not shell_ready:
        print("Shell not ready, sending command anyway...")

    print("\n>>> exec /bin/user_test\n")

    # Send command
    cmd = "exec /bin/user_test"
    for ch in cmd:
        try:
            proc.stdin.write(ch.encode())
            proc.stdin.flush()
        except:
            pass
        time.sleep(0.05)
    try:
        proc.stdin.write(b"\r\n")
        proc.stdin.flush()
    except:
        pass

    # Wait for exec to process
    print("Waiting for exec result (8s)...")
    time.sleep(8)

    # Print all output
    print("\n=== Exec Output ===\n")
    for line in output_lines:
        if not line:
            continue
        if '\x1b' in line or 'GNU GRUB' in line or 'SeaBIOS' in line or 'iPXE' in line:
            continue
        if line.startswith('Booting'):
            continue
        print(f"  {line}")

    # Summary
    exec_lines = [l for l in output_lines if 'EXEC' in l or 'exec' in l.lower()]
    hello_lines = [l for l in output_lines if 'Hello from userspace' in l]
    syscall_lines = [l for l in output_lines if 'Syscalls work' in l]

    print(f"\n=== Summary ===")
    print(f"  EXEC messages: {len(exec_lines)}")
    print(f"  'Hello from userspace' seen: {len(hello_lines) > 0}")
    print(f"  'Syscalls work from ring 3' seen: {len(syscall_lines) > 0}")

    if len(hello_lines) > 0 and len(syscall_lines) > 0:
        print(f"\n=== USERSPACE PROGRAM RAN SUCCESSFULLY ===")
        print(f"  sys_write and sys_exit work from ring 3!")

    running = False
    proc.kill()
    print("QEMU terminated.")

if __name__ == "__main__":
    main()
