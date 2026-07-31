import socket, time, re, threading

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
s.connect(('127.0.0.1', 5571))
s.settimeout(0.5)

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
    return re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', b.decode('utf-8', errors='replace'))

time.sleep(8)
drain(1.0)

def send(cmd):
    s.sendall((cmd + '\r').encode())
    time.sleep(1.0)
    return clean(drain(0.5))

# Check initial state
r = send("netpoll")
print("Before host connect:", r.strip()[:200])

# Host connects in background
def host_connect():
    time.sleep(1)
    try:
        tcps = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        tcps.settimeout(5)
        tcps.connect(('127.0.0.1', 7000))
        tcps.sendall(b'Hello!\n')
        time.sleep(2)
        resp = tcps.recv(1024)
        print(f"HOST RECEIVED: {resp.decode()}")
        tcps.close()
    except Exception as e:
        print(f"HOST ERROR: {e}")

t = threading.Thread(target=host_connect)
t.start()

time.sleep(1)
for i in range(15):
    r = send("netpoll")
    stripped = r.strip()
    if stripped and stripped != '$':
        print(f"  [{i}] {stripped[:300]}")
    time.sleep(0.5)

t.join(timeout=10)
s.close()