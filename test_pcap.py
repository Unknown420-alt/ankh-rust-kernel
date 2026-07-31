import socket, time, threading

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for attempt in range(10):
    try: s.connect(('127.0.0.1', 5621)); break
    except: time.sleep(1)
else: print("FAIL"); exit(1)
s.settimeout(0.5)
s.sendall(b'tcpserver\r')
time.sleep(1)
s.recv(4096)

def host_connect():
    time.sleep(2)
    try:
        tcps = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        tcps.settimeout(5)
        tcps.connect(('127.0.0.1', 7000))
        tcps.sendall(b'PING\n')
        time.sleep(3)
        resp = tcps.recv(1024)
        print(f"HOST: {resp.decode().strip()}")
        tcps.close()
    except Exception as e:
        print(f"HOST: {e}")

t = threading.Thread(target=host_connect)
t.start()
time.sleep(8)
t.join(timeout=10)
s.close()