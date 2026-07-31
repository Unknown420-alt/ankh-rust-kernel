"""Send commands to the ANKH kernel running in QEMU via serial port."""
import subprocess, time, sys, os

QEMU = r"C:\Program Files\QEMU\qemu-system-x86_64.exe"
KERNEL = r"D:\kerneltest1\target\x86_64-unknown-none\release\ankh"
LOG = r"D:\kerneltest1\qemu_interactive.log"

# Remove old log
if os.path.exists(LOG):
    os.remove(LOG)

# Launch QEMU with serial TCP server on port 4321
proc = subprocess.Popen(
    [QEMU, "-kernel", KERNEL, "-m", "128", "-nographic",
     "-serial", "tcp:127.0.0.1:4321,server,nowait",
     "-display", "none", "-accel", "tcg"],
    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
)
print(f"QEMU started (PID {proc.pid}), waiting for boot...")
time.sleep(3)

# Connect via TCP
import socket
sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
sock.settimeout(10)
try:
    sock.connect(("127.0.0.1", 4321))
except ConnectionRefusedError:
    print("ERROR: Cannot connect to QEMU serial")
    proc.kill()
    sys.exit(1)

def read_all(timeout=2):
    """Read all available data from socket."""
    data = b""
    sock.settimeout(timeout)
    try:
        while True:
            chunk = sock.recv(4096)
            if not chunk:
                break
            data += chunk
    except socket.timeout:
        pass
    return data

def send_cmd(cmd):
    """Send a command and read the response."""
    sock.sendall((cmd + "\n").encode())
    time.sleep(0.5)
    return read_all(2).decode("utf-8", errors="replace")

# Read initial boot output
boot = read_all(3).decode("utf-8", errors="replace")
print(boot)

# Test commands
commands = ["help", "ls", "pwd", "date", "version", "cpu", "mem", "uptime", "ps"]
for cmd in commands:
    print(f"\n--- Testing: {cmd} ---")
    resp = send_cmd(cmd)
    print(resp)

# Cleanup
sock.close()
proc.kill()
print("\nDone. QEMU terminated.")
