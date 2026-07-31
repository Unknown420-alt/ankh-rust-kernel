import socket, time, re

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
s.connect(('127.0.0.1', 5556))
s.settimeout(0.5)

time.sleep(8)

def drain(timeout=1.5):
    data = b""
    start = time.time()
    while time.time() - start < timeout:
        try:
            chunk = s.recv(4096)
            if chunk: data += chunk
        except:
            time.sleep(0.01)
    return data

def clean(b):
    t = b.decode('utf-8', errors='replace')
    t = re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', t)
    return t

# Drain boot
boot = clean(drain(1.0))
print("Boot captured")

def send(cmd):
    s.sendall((cmd + '\r').encode())
    time.sleep(2.0)
    return clean(drain(1.5))

print("\n" + "=" * 60)
print("TCP SERIAL TEST")
print("=" * 60)

for cmd in [
    "echo hello world from ANKH",
    "touch note.txt",
    "echo ANKH kernel works great > note.txt",
    "cat note.txt",
    "ls",
    "mkdir mydir",
    "ls",
    "help",
]:
    print(f"\n>>> {cmd}")
    r = send(cmd)
    for l in r.split('\n'):
        l = l.strip()
        if l: print(f"  {l}")

s.close()
print("\nDone.")