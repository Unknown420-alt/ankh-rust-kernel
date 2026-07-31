"""Test with QEMU TCP serial and Python socket."""
import subprocess, time, socket, sys

QEMU = r"C:\Program Files\QEMU\qemu-system-x86_64.exe"
KERNEL = r"D:\kerneltest1\target\x86_64-unknown-none\release\ankh"
PORT = 5555

# Start QEMU with serial on TCP socket
proc = subprocess.Popen(
    [QEMU, "-kernel", KERNEL, "-m", "128", "-nographic",
     "-serial", f"tcp:127.0.0.1:{PORT},server=on,wait=off",
     "-display", "none", "-accel", "tcg", "-no-reboot"],
    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
)

time.sleep(3)

# Connect to the serial socket
sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
sock.settimeout(3)
try:
    sock.connect(("127.0.0.1", PORT))
    print("Connected to serial!")
except Exception as e:
    print(f"Connection failed: {e}")
    proc.kill()
    sys.exit(1)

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

# Read boot output
boot = read_all(8).decode("utf-8", errors="replace")
print(f"Boot output: {len(boot)} bytes")
# Show last portion
if len(boot) > 500:
    print("..." + boot[-500:])
else:
    print(boot)

# Wait a moment then send a command
time.sleep(1)
print("\nSending 'help'...")
sock.sendall(b"help\n")
time.sleep(2)
resp = read_all(2).decode("utf-8", errors="replace")
print(f"Response ({len(resp)} bytes):")
print(resp[:800] if resp else "(empty)")

# Send another command
print("\nSending 'uptime'...")
sock.sendall(b"uptime\n")
time.sleep(2)
resp2 = read_all(2).decode("utf-8", errors="replace")
print(f"Response ({len(resp2)} bytes):")
print(resp2[:400] if resp2 else "(empty)")

sock.close()
proc.kill()
print("\nDone.")
