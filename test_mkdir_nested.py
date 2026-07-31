import socket, time, re

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for a in range(10):
    try: s.connect(('127.0.0.1', 5911)); break
    except: time.sleep(1)
else:
    print("FAIL"); exit(1)
s.settimeout(0.5)

def drain(t=2.0):
    d = b""; st = time.time()
    while time.time() - st < t:
        try:
            c = s.recv(4096)
            if c: d += c
        except: time.sleep(0.01)
    return d

def clean(b):
    return re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', b.decode('utf-8', errors='ignore'))

def send(cmd):
    s.sendall((cmd + '\r').encode())
    time.sleep(0.5)
    return clean(drain(0.5))

time.sleep(4); drain(3.0)

print("=== NESTED MKDIR TEST ===\n")

# Test single mkdir (already works)
out = send("mkdir projects")
print(f"mkdir projects: {out.strip()[:80]}")

# Test nested mkdir
out = send("mkdir projects/code")
print(f"mkdir projects/code: {out.strip()[:80]}")

# Verify
out = send("ls projects")
print(f"ls projects: {out.strip()[:80]}")

out = send("ls projects/code")
print(f"ls projects/code: {out.strip()[:80]}")

# Test write into nested dir
out = send("echo hello > projects/code/note.txt")
print(f"echo > projects/code/note.txt: {out.strip()[:80]}")

out = send("cat projects/code/note.txt")
print(f"cat projects/code/note.txt: {out.strip()[:80]}")

s.close()