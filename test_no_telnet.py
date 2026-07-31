"""Test without telnet negotiation."""
import subprocess, time, socket, sys

QEMU = r"C:\Program Files\QEMU\qemu-system-x86_64.exe"
KERNEL = r"D:\kerneltest1\target\x86_64-unknown-none\release\ankh"
PORT = 5561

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

# Read boot
boot = b""
sock.settimeout(10)
try:
    while True:
        chunk = sock.recv(4096)
        if not chunk:
            break
        boot += chunk
except socket.timeout:
    pass

print(f"Boot: {len(boot)} bytes")

# Now try sending and receiving
sock.settimeout(3)
print("Sending 'x'...")
sock.sendall(b"x")
time.sleep(1)
try:
    r = sock.recv(4096)
    print(f"Got: {repr(r)}")
except Exception as e:
    print(f"Recv failed: {e}")

print("Sending 'ls\\n'...")
sock.sendall(b"ls\n")
time.sleep(2)
try:
    r = sock.recv(4096)
    print(f"Got: {repr(r[:300])}")
except Exception as e:
    print(f"Recv failed: {e}")

sock.close()
proc.kill()
