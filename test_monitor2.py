import socket, time, re

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
s.connect(('127.0.0.1', 5569))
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

# Start TCP server
print(send("tcpserver"))

# Try internal test
print("\n>>> tcptest")
print(send("tcptest"))

# Use QEMU monitor to check virtio status
s.close()

# Connect to QEMU monitor
m = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
m.settimeout(3)
m.connect(('127.0.0.1', 4446))
time.sleep(1)
m.recv(4096)  # consume prompt

def mon(cmd):
    m.sendall((cmd + '\n').encode())
    time.sleep(0.5)
    try:
        return m.recv(4096).decode()
    except:
        return ""

print("\n--- QEMU Monitor ---")
print(mon("info network"))
print(mon("info virtio"))
print(mon("info qtree"))

m.close()