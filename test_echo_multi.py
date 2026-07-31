import socket, time, re, threading, sys

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for a in range(10):
    try: s.connect(('127.0.0.1', 5901)); break
    except: time.sleep(1)
else:
    print("FAIL: Cannot connect to serial"); sys.exit(1)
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

# Wait for boot
time.sleep(4)
boot = clean(drain(3.0))
print("=== BOOT OK ===")

# Start tcpserver
print("\n[1] Starting TCP echo server...")
out = send("tcpserver")
print(f"    {out.strip()}")

# Poll to init network
for i in range(3):
    send("netpoll")
    time.sleep(0.3)

# Background netpoll thread
np_running = [True]
def netpoll_loop():
    while np_running[0]:
        try:
            s.sendall(b'netpoll\r')
            time.sleep(0.3)
            drain(0.15)
        except: break

np = threading.Thread(target=netpoll_loop, daemon=True)
np.start()

results = []

def echo_test(test_num, payload):
    """Single echo test: connect, send, recv echo, close"""
    try:
        tcps = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        tcps.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        tcps.settimeout(8)
        tcps.connect(('127.0.0.1', 7000))
        tcps.sendall(payload.encode())
        time.sleep(3)
        resp = b""
        try:
            while True:
                chunk = tcps.recv(4096)
                if not chunk: break
                resp += chunk
        except socket.timeout:
            pass
        tcps.close()
        resp_str = resp.decode('utf-8', errors='replace')
        ok = (resp_str == payload)
        results.append(ok)
        status = "PASS" if ok else "FAIL"
        print(f"    Test {test_num}: {status} sent={repr(payload)} got={repr(resp_str)}")
        return ok
    except Exception as e:
        results.append(False)
        print(f"    Test {test_num}: ERROR {e}")
        return False

print("\n[2] Running sequential echo tests...")
time.sleep(2)
echo_test(1, "PING\n")
time.sleep(2)
echo_test(2, "HELLO\n")
time.sleep(2)
echo_test(3, "A")
time.sleep(2)
echo_test(4, "TEST 12345\n")

np_running[0] = False
np.join(timeout=3)

out = clean(drain(1.0))
if out.strip():
    print(f"\n    Serial: {out.strip()[:200]}")

print(f"\n=== RESULTS: {sum(results)}/{len(results)} PASS ===")
s.close()