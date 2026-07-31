import socket, time, re, threading

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for attempt in range(10):
    try:
        s.connect(('127.0.0.1', 5593))
        break
    except:
        time.sleep(1)
else:
    print("FAIL: Cannot connect"); exit(1)
s.settimeout(0.5)

def drain(timeout=2.0):
    data = b""; start = time.time()
    while time.time() - start < timeout:
        try:
            chunk = s.recv(4096)
            if chunk: data += chunk
        except: time.sleep(0.01)
    return data

def clean(b):
    return re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', b.decode('utf-8', errors='replace'))

time.sleep(3)
drain(1.0)

def send(cmd):
    s.sendall((cmd + '\r').encode())
    time.sleep(1.0)
    return clean(drain(0.8))

print(">>> tcpserver")
print(send("tcpserver"))

host_result = ["timeout"]
def host_connect():
    time.sleep(2)
    try:
        tcps = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        tcps.settimeout(5)
        tcps.connect(('127.0.0.1', 7000))
        tcps.sendall(b'PING\n')
        time.sleep(2)
        resp = tcps.recv(1024)
        host_result[0] = resp.decode().strip()
        tcps.close()
    except Exception as e:
        host_result[0] = f"error: {e}"

t = threading.Thread(target=host_connect)
t.start()
for i in range(15):
    time.sleep(0.5)
    r = send("netpoll")
    for line in r.split('\n'):
        l = line.strip()
        if '[NET]' in l or '[TCP]' in l:
            print(f"  [{i}] {l}")
t.join(timeout=10)

if host_result[0] == "PING":
    print(f"\n*** TCP ECHO SUCCESS: {host_result[0]} ***")
else:
    print(f"\nHOST: {host_result[0]}")

s.close()