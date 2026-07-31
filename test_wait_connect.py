"""Connect to QEMU serial BEFORE boot, capture everything."""
import subprocess, time, socket, sys

QEMU = r"C:\Program Files\QEMU\qemu-system-x86_64.exe"
KERNEL = r"D:\kerneltest1\target\x86_64-unknown-none\release\ankh"
PORT = 5558

# Start QEMU but it waits for serial client
proc = subprocess.Popen(
    [QEMU, "-kernel", KERNEL, "-m", "128",
     "-chardev", f"socket,id=ser0,host=127.0.0.1,port={PORT},server=on,wait=on",
     "-serial", "chardev:ser0",
     "-display", "none", "-accel", "tcg", "-no-reboot"],
    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
)
time.sleep(1)

# Now connect — QEMU will start booting
sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
sock.settimeout(2)
try:
    sock.connect(("127.0.0.1", PORT))
    print("Connected!")
except Exception as e:
    print(f"Failed: {e}")
    proc.kill()
    sys.exit(1)

def read_all(timeout=5):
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

# Read boot + demo output
boot = read_all(10).decode("utf-8", errors="replace")
print(f"Received {len(boot)} bytes during boot")
print(boot[-600:] if len(boot) > 600 else boot)

# Send command
print("\n>>> sending 'help'")
sock.sendall(b"help\n")
time.sleep(2)
resp = read_all(2).decode("utf-8", errors="replace")
print(f"Got {len(resp)} bytes back")
print(resp[:500] if resp else "(empty)")

sock.close()
proc.kill()
