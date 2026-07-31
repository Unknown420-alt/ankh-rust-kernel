import socket, time, re, threading

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
s.connect(('127.0.0.1', 5575))
s.settimeout(0.5)

def drain(timeout=2.0):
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

print(">>> tcpserver")
print(send("tcpserver"))

# Poll in background
done = [False]
def poller():
    for i in range(20):
        if done[0]: break
        r = send("netpoll")
        s_out = r.strip()
        # Show only lines with [NET]
        for line in s_out.split('\n'):
            if '[NET]' in line or 'TCP' in line.lower():
                print(f"  poll[{i}] {line.strip()}")
        time.sleep(0.3)

def host_connect():
    time.sleep(1)
    try:
        tcps = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        tcps.settimeout(5)
        tcps.connect(('127.0.0.1', 7000))
        tcps.sendall(b'Hello!\n')
        time.sleep(3)
        resp = tcps.recv(1024)
        print(f"HOST RECEIVED: {resp.decode()}")
        tcps.close()
    except Exception as e:
        print(f"HOST ERROR: {e}")

t1 = threading.Thread(target=poller)
t2 = threading.Thread(target=host_connect)
t1.start()
t2.start()
t1.join(timeout=15)
t2.join(timeout=10)
done[0] = True
s.close()