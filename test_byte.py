"""Test stdin by sending byte-by-byte with delays."""
import subprocess, time, socket, sys

QEMU = r"C:\Program Files\QEMU\qemu-system-x86_64.exe"
KERNEL = r"D:\kerneltest1\target\x86_64-unknown-none\release\ankh"
PORT = 5559

proc = subprocess.Popen(
    [QEMU, "-kernel", KERNEL, "-m", "128",
     "-chardev", f"socket,id=ser0,host=127.0.0.1,port={PORT},server=on,wait=on",
     "-serial", "chardev:ser0",
     "-display", "none", "-accel", "tcg", "-no-reboot"],
    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
)
time.sleep(1)

sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
sock.settimeout(2)
sock.connect(("127.0.0.1", PORT))
print("Connected!")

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

# Drain boot output completely
boot = read_all(8).decode("utf-8", errors="replace")
# Find the last prompt
idx = boot.rfind("/ $ ")
if idx > 0:
    print(f"Shell ready. Boot had {len(boot)} bytes.")
    print(f"Last prompt at char {idx}")

# Send command byte by byte
cmd = "help\n"
print(f"\nSending '{cmd.strip()}' byte by byte...")
for ch in cmd:
    sock.sendall(ch.encode())
    time.sleep(0.1)

# Wait and collect response
time.sleep(3)
resp = read_all(2).decode("utf-8", errors="replace")
print(f"Response: {len(resp)} bytes")
if resp:
    print(resp[:800])
else:
    # Try reading with longer timeout
    print("Trying longer wait...")
    resp2 = read_all(5).decode("utf-8", errors="replace")
    print(f"Late response: {len(resp2)} bytes")
    if resp2:
        print(resp2[:800])

sock.close()
proc.kill()
