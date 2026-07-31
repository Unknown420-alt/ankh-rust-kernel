import socket, time, re, threading, sys

# Connect to serial console
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for a in range(10):
    try: s.connect(('127.0.0.1', 5900)); break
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
print("=== BOOT OUTPUT ===")
print(boot[:500])
print()

# Start tcpserver
print("=== STARTING TCP ECHO SERVER ===")
out = send("tcpserver")
print(out)

# Poll network a few times to ensure ARP + init
for i in range(3):
    out = send("netpoll")
    if out.strip(): print(f"netpoll #{i+1}: {out.strip()[:120]}")
    time.sleep(0.3)

# === HOST CLIENT TEST ===
print()
print("=== HOST CLIENT CONNECTING TO 127.0.0.1:7000 ===")

results = []

def run_echo_test(test_num, payload):
    """Connect, send payload, wait for echo, return result"""
    try:
        tcps = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        tcps.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        tcps.settimeout(10)
        tcps.connect(('127.0.0.1', 7000))
        print(f"  Test {test_num}: Connected, sending {len(payload)} bytes: {repr(payload)}")
        tcps.sendall(payload.encode())
        time.sleep(3)  # let netpoll deliver data + echo
        
        resp = b""
        try:
            while True:
                chunk = tcps.recv(1024)
                if not chunk:
                    break
                resp += chunk
        except socket.timeout:
            pass
        
        resp_str = resp.decode('utf-8', errors='replace')
        if resp_str == payload:
            print(f"  Test {test_num}: PASS - echoed {repr(resp_str)}")
            results.append(True)
        else:
            print(f"  Test {test_num}: FAIL - sent {repr(payload)}, got {repr(resp_str)}")
            results.append(False)
        
        tcps.close()
    except Exception as e:
        print(f"  Test {test_num}: ERROR - {e}")
        results.append(False)

# We need to poll netpoll between tests to feed data to the echo server
def netpoll_loop():
    """Continuously poll netpoll while tests run"""
    end_time = time.time() + 60
    while time.time() < end_time:
        try:
            s.sendall(b'netpoll\r')
            time.sleep(0.3)
            clean(drain(0.15))
        except:
            break

# Start netpoll background thread
np_thread = threading.Thread(target=netpoll_loop, daemon=True)
np_thread.start()

# Run echo tests
run_echo_test(1, "PING\n")
time.sleep(1)
run_echo_test(2, "HELLO WORLD\n")
time.sleep(1)
run_echo_test(3, "A")
time.sleep(1)

# Also test via shell's own echo test
time.sleep(1)
out = send("netpoll")
print(f"\nFinal netpoll: {out.strip()[:200]}")

print()
passed = sum(results)
total = len(results)
print(f"=== RESULTS: {passed}/{total} PASS ===")

s.close()