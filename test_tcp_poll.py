import socket, time, re

# Connect to kernel serial
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
s.connect(('127.0.0.1', 5568))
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

# Start TCP echo server
print(">>> tcpserver")
print(send("tcpserver"))

# Poll network repeatedly while host tries to connect
print("\nPolling network while host connects...")

# Start host TCP in a thread
import threading
host_result = ["timeout"]
def host_connect():
    try:
        time.sleep(2)
        tcps = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        tcps.settimeout(5)
        tcps.connect(('127.0.0.1', 7000))
        tcps.sendall(b'Hello!\n')
        time.sleep(3)
        resp = tcps.recv(1024)
        host_result[0] = resp.decode()
        tcps.close()
    except Exception as e:
        host_result[0] = f"error: {e}"

t = threading.Thread(target=host_connect)
t.start()

# Poll netpoll many times
for i in range(20):
    r = send("netpoll")
    if r.strip():
        print(f"  netpoll[{i}]: {r.strip()[:200]}")

t.join(timeout=10)
print(f"\nHost result: {host_result[0]}")

s.close()