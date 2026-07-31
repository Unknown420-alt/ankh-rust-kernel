import socket, time, re

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for a in range(10):
    try: s.connect(('127.0.0.1', 5910)); break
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
    return clean(drain(0.3))

time.sleep(4)
drain(3.0)

p = 0; f = 0
def ck(label, got, expect):
    global p, f
    if expect in got: p += 1; print(f"  OK   {label}")
    else: f += 1; print(f"  FAIL {label}: expected '{expect}', got '{got.strip()[:80]}'")

print("=== LS DIRECTORY FILTERING ===\n")

# Setup: create directories and files
send("mkdir d1")
send("mkdir d2")
send("echo AA > d1/a.txt")
send("echo BB > d1/b.txt")
send("echo CC > d2/c.txt")
send("echo DD > root.txt")
time.sleep(0.5)

# Test 1: ls (root) — should show dirs and root.txt
out = send("ls")
ck("ls (root)", out, "d1/")
ck("ls (root) has d2", out, "d2/")
ck("ls (root) has root.txt", out, "root.txt")

# Test 2: ls d1 — should show only a.txt, b.txt
out = send("ls d1")
ck("ls d1 has a.txt", out, "a.txt")
ck("ls d1 has b.txt", out, "b.txt")
# Should NOT show c.txt or root.txt
has_c = "c.txt" in out.strip().split('$')[0]
has_root = "root.txt" in out.strip().split('$')[0]
if not has_c and not has_root:
    p += 1; print("  OK   ls d1 excludes other files")
else:
    f += 1; print(f"  FAIL ls d1 leaked: c={has_c} root={has_root}")

# Test 3: ls d2 — should show only c.txt
out = send("ls d2")
ck("ls d2 has c.txt", out, "c.txt")
has_a = "a.txt" in out.strip().split('$')[0]
if not has_a:
    p += 1; print("  OK   ls d2 excludes a.txt")
else:
    f += 1; print("  FAIL ls d2 leaked a.txt")

# Test 4: ls nonexistent — (no files)
out = send("ls nosuchdir")
ck("ls nosuchdir", out, "(no files)")

print(f"\n=== RESULTS: {p}/{p+f} PASS ===")
s.close()