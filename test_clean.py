#!/usr/bin/env python3
"""Clean shell test - send commands slowly with proper timing."""
import subprocess
import time

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
ISO = r"E:\vmtest\kerneltest1\ankh_new.iso"

def main():
    print("=== ANKH Clean Shell Test ===\n")

    proc = subprocess.Popen(
        [QEMU, "-cdrom", ISO, "-m", "128M", "-nographic",
         "-serial", "stdio", "-no-reboot", "-machine", "q35"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )

    print(f"QEMU started (PID: {proc.pid})")
    print("Waiting for shell...\n")

    # Wait for shell ready
    boot_text = ""
    start = time.time()
    while time.time() - start < 20:
        try:
            chunk = proc.stdout.read1(4096)
            if chunk:
                text = chunk.decode('utf-8', errors='replace')
                boot_text += text
                if '[SHELL] ready' in boot_text:
                    break
        except:
            pass
        time.sleep(0.1)

    print("Shell ready!\n")

    def send_and_read(cmd, wait=2.0):
        """Send a command and read the response."""
        print(f">>> {cmd}")
        try:
            proc.stdin.write((cmd + "\n").encode())
            proc.stdin.flush()
        except:
            return ""

        time.sleep(wait)

        response = ""
        try:
            while True:
                chunk = proc.stdout.read1(4096)
                if not chunk:
                    break
                text = chunk.decode('utf-8', errors='replace')
                response += text
        except:
            pass

        # Clean and print
        for line in response.split('\n'):
            s = line.strip()
            # Skip empty, GRUB, and QEMU monitor lines
            if not s or s.startswith('(qemu)') or 'GNU GRUB' in s:
                continue
            # Skip escape sequences
            if '\x1b' in s:
                continue
            print(f"  {s}")
        return response

    # Test commands with longer wait
    cmds = ["help", "ls", "uname", "version"]
    for cmd in cmds:
        resp = send_and_read(cmd, wait=2.5)
        time.sleep(1.0)  # Extra delay between commands

    print("\n=== Test complete ===")
    proc.kill()
    print("QEMU terminated.")

if __name__ == "__main__":
    main()
