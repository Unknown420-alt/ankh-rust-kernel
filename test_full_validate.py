import socket, time, re, threading

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for a in range(10):
    try: s.connect(('127.0.0.1', 5930)); break
    except: time.sleep(1)
else:
    print("FAIL: Cannot connect"); exit(1)
s.settimeout(0.5)

def drain(t=1.5):
    d = b""; st = time.time()
    while time.time() - st < t:
        try:
            c = s.recv(4096)
            if c: d += c
        except: time.sleep(0.01)
    return d

def clean(b):
    return re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', b.decode('utf-8', errors='ignore'))

time.sleep(4); drain(3.0)

def send(cmd):
    s.sendall((cmd + '\r').encode())
    time.sleep(0.8)
    return clean(drain(0.5))

p = 0; f = 0
def ck(label, got, expect):
    global p, f
    if expect in got: p += 1; print(f"  OK   {label}")
    else: f += 1; print(f"  FAIL {label}: expected '{expect}', got '{got.strip()[:80]}'")

print("=== FULL VALIDATION SUITE ===\n")

ck("help", send("help"), "edit")
ck("echo", send("echo hello"), "hello")
ck("touch", send("touch t.txt"), "$")
ck("write", send("echo X > t.txt"), "wrote")
ck("cat", send("cat t.txt"), "X")
ck("mkdir", send("mkdir d"), "$")
ck("ls (root)", send("ls"), "t.txt")
ck("ls d", send("ls d"), "(no files)")
ck("ps VIRT", send("ps"), "VIRT")
ck("ifconfig", send("ifconfig"), "10.0.2.15")
ck("tcpserver", send("tcpserver"), "Echo")
ck("netpoll", send("netpoll"), "$")

# TCP echo test
host_result = ["timeout"]
def host_connect():
    time.sleep(3)
    try:
        tcps = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        tcps.settimeout(10)
        tcps.connect(('127.0.0.1', 7000))
        tcps.sendall(b'PING\n')
        time.sleep(5)
        resp = tcps.recv(1024)
        host_result[0] = resp.decode().strip()
        tcps.close()
    except Exception as e:
        host_result[0] = f"error: {e}"

t = threading.Thread(target=host_connect)
t.start()
for i in range(25):
    time.sleep(0.5)
    send("netpoll")
t.join(timeout=14)

ck("TCP echo", host_result[0], "PING")

# Nested mkdir test
ck("mkdir nested", send("mkdir a/b"), "$")
ck("ls nested", send("ls a"), "b/")

s.close()
print(f"\n=== RESULT: {p}/{p+f} PASS ===")