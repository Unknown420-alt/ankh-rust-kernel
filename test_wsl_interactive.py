"""Launch ANKH kernel from WSL with interactive serial console."""
import subprocess, time, sys, os, select, threading

kernel = "/mnt/d/kerneltest1/ankh.bin"

# Launch QEMU from WSL with serial stdio
proc = subprocess.Popen(
    ["wsl", "bash", "-c",
     f"qemu-system-x86_64 -kernel {kernel} -m 128 -serial stdio -no-reboot -display none"],
    stdin=subprocess.PIPE,
    stdout=subprocess.PIPE,
    stderr=subprocess.PIPE,
    bufsize=0
)

output = []
def reader():
    while proc.poll() is None:
        chunk = os.read(proc.stdout.fileno(), 4096)
        if chunk:
            output.append(chunk)
            sys.stdout.buffer.write(chunk)
            sys.stdout.buffer.flush()

t = threading.Thread(target=reader, daemon=True)
t.start()

# Wait for boot
time.sleep(5)

# Send test commands
cmds = ["help\n", "ls\n", "version\n", "ping 127.0.0.1\n"]
for cmd in cmds:
    proc.stdin.write(cmd.encode())
    proc.stdin.flush()
    time.sleep(1)

time.sleep(3)
proc.kill()
print("\n\n=== DONE ===")
