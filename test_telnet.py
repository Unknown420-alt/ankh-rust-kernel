"""Test ANKH shell via QEMU telnet serial."""
import subprocess, time, socket, sys

QEMU = r"C:\Program Files\QEMU\qemu-system-x86_64.exe"
KERNEL = r"D:\kerneltest1\target\x86_64-unknown-none\release\ankh"
PORT = 5557

proc = subprocess.Popen(
    [QEMU, "-kernel", KERNEL, "-m", "128",
     "-chardev", f"socket,id=ser0,host=127.0.0.1,port={PORT},server=on,wait=off,telnet=on",
     "-serial", "chardev:ser0",
     "-display", "none", "-accel", "tcg", "-no-reboot"],
    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
)
time.sleep(3)

sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
sock.settimeout(5)
try:
    sock.connect(("127.0.0.1", PORT))
except Exception as e:
    print(f"Connect failed: {e}")
    proc.kill()
    sys.exit(1)

# Telnet negotiation: suppress go-ahead, echo, binary mode
sock.sendall(b"\xff\xfb\x01\xff\xfb\x03\xff\xfd\x00")
time.sleep(0.5)
sock.recv(4096)  # drain nego responses

def read_all(timeout=3):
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
    sock.sendall((cmd + "\n").encode())
    time.sleep(1.5)
    return read_all(1).decode("utf-8", errors="replace")

# Wait for boot + demo to complete
boot = read_all(10).decode("utf-8", errors="replace")
print(f"Boot output: {len(boot)} bytes")

# Find where demo ends
lines = boot.split("\n")
for i, line in enumerate(lines):
    if "user_test" in line and "/ $" in line:
        print(f"Demo ends at line {i}")
        break

print("\n=== INTERACTIVE COMMANDS ===")
for cmd in ["help", "ls", "uptime", "cpu", "mem", "ps", "echo stdin works", "pwd"]:
    print(f"\n>>> {cmd}")
    resp = send_cmd(cmd)
    # Show response lines, skip echoes of the command itself
    for line in resp.split("\n"):
        stripped = line.strip()
        if stripped and cmd not in stripped:
            print(f"  {stripped}")

sock.close()
proc.kill()
print("\nDone.")
