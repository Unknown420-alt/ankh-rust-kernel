"""
ANKH Kernel Remote Terminal
Launches QEMU and provides a clean terminal interface for sending commands.
"""
import subprocess
import sys
import time
import os

QEMU_PATH = r"C:\Program Files\QEMU\qemu-system-x86_64.exe"
KERNEL = r"E:\vmtest\kerneltest1\ankh.bin"

def main():
    print("=" * 50)
    print("  ANKH Kernel Remote Terminal")
    print("=" * 50)
    print("  Commands: help, ls, pwd, uptime, version, ps, etc.")
    print("  Type 'exit' to quit")
    print("=" * 50)
    print()

    # Launch QEMU with stdio serial
    proc = subprocess.Popen(
        [QEMU_PATH,
         "-kernel", KERNEL,
         "-m", "256",
         "-display", "sdl",
         "-vga", "virtio",
         "-serial", "stdio",
         "-monitor", "none",
         "-no-reboot", "-no-shutdown"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        bufsize=0
    )

    print("QEMU launched. TUI in SDL window.")
    print("Type commands below:\n")

    # Non-blocking read from QEMU stdout
    import threading
    def read_output():
        while proc.poll() is None:
            try:
                byte = proc.stdout.read(1)
                if byte:
                    sys.stdout.buffer.write(byte)
                    sys.stdout.buffer.flush()
            except:
                break

    reader_thread = threading.Thread(target=read_output, daemon=True)
    reader_thread.start()

    # Interactive input loop
    try:
        while proc.poll() is None:
            try:
                cmd = input()
                if cmd.strip() == "exit":
                    break
                proc.stdin.write((cmd + "\n").encode())
                proc.stdin.flush()
                time.sleep(0.1)
            except EOFError:
                break
            except KeyboardInterrupt:
                break
    except:
        pass

    proc.terminate()
    print("\nDisconnected.")

if __name__ == "__main__":
    main()
