import socket, time, re, threading

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for a in range(10):
    try: s.connect(('127.0.0.1', 5940)); break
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

time.sleep(4)
boot = clean(drain(3.0))

# Check for preemption and background task messages
print("=== BOOT CHECK ===")
if "Netpoll background task started" in boot:
    print("OK: Background netpoll task launched")
elif "TASK" in boot:
    print("OK: Task system active")
else:
    print(f"Boot: {boot[:200]}")

# Check for shell still working
def send(cmd):
    s.sendall((cmd + '\r').encode())
    time.sleep(0.5)
    return clean(drain(0.5))

p = 0; f = 0
def ck(label, got, expect):
    global p, f
    if expect in got: p += 1; print(f"  OK   {label}")
    else: f += 1; print(f"  FAIL {label}: expected '{expect}', got '{got.strip()[:80]}'")

ck("help", send("help"), "edit")
ck("echo", send("echo hello"), "hello")
ck("ls", send("ls"), "$")
ck("ps", send("ps"), "VIRT")

# TCP echo still works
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

send("tcpserver")
t = threading.Thread(target=host_connect)
t.start()
for i in range(25):
    time.sleep(0.5)
    send("netpoll")
t.join(timeout=14)
ck("TCP echo", host_result[0], "PING")

s.close()
print(f"\n=== RESULT: {p}/{p+f} PASS ===")