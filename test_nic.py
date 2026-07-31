import socket, time, re

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
s.connect(('127.0.0.1', 5567))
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
    time.sleep(1.5)
    return clean(drain(1.0))

print(">>> ifconfig")
print(send("ifconfig"))

print("\n>>> netpoll")
print(send("netpoll"))

# Now try TCP from host
print("\n>>> tcptest (internal)")
print(send("tcptest"))

s.close()

# Now try TCP from host
print("\n--- Host TCP test ---")
try:
    tcps = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    tcps.settimeout(5)
    tcps.connect(('127.0.0.1', 7000))
    tcps.sendall(b'Hello from host!\n')
    time.sleep(2)
    resp = tcps.recv(1024)
    print(f"Host received: {resp.decode()}")
    tcps.close()
except Exception as e:
    print(f"Host TCP error: {e}")

print("\nDone.")