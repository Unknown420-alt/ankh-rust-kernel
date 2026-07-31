"""Minimal test: send bytes to QEMU serial and check response."""
import subprocess, time, select, sys, os

QEMU = r"C:\Program Files\QEMU\qemu-system-x86_64.exe"
KERNEL = r"D:\kerneltest1\target\x86_64-unknown-none\release\ankh"

proc = subprocess.Popen(
    [QEMU, "-kernel", KERNEL, "-m", "128", "-nographic",
     "-serial", "mon:stdio", "-display", "none", "-accel", "tcg", "-no-reboot"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
    bufsize=0
)

# Read everything available with a short timeout
import threading
output = []
def reader():
    while proc.poll() is None:
        chunk = os.read(proc.stdout.fileno(), 4096)
        if chunk:
            output.append(chunk)
        else:
            break

t = threading.Thread(target=reader, daemon=True)
t.start()

# Wait for boot + demo
time.sleep(10)

# Count prompts seen so far
full = b"".join(output).decode("utf-8", errors="replace")
prompt_count = full.count("/ $ ")
print(f"After boot: {prompt_count} prompts seen")
print(f"Last 200 chars: {repr(full[-200:])}")

# Send a single character: 'h'
print("\nSending 'help\\n'...")
proc.stdin.write(b"help\n")
proc.stdin.flush()

time.sleep(3)

full2 = b"".join(output).decode("utf-8", errors="replace")
new_part = full2[len(full):]
print(f"New output after send ({len(new_part)} chars):")
print(new_part[:500] if new_part else "(nothing new)")

proc.kill()
