import socket, time, re
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
s.connect(('127.0.0.1', 5565))
s.settimeout(0.5)
def drain(timeout=1.5):
    data = b""; start = time.time()
    while time.time() - start < timeout:
        try:
            chunk = s.recv(4096)
            if chunk: data += chunk
        except: time.sleep(0.01)
    return data
def clean(b):
    t = b.decode('utf-8', errors='replace')
    return re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', t)
time.sleep(8); drain(1.0)
def send(cmd):
    s.sendall((cmd + '\r').encode()); time.sleep(1.5)
    return clean(drain(1.0))

print(send("mkdir mydir"))
print("--- ls after mkdir ---")
print(send("ls"))
print("--- stat test ---")
print(send("echo test"))
print("--- try touch without subpath ---")
print(send("touch bare.txt"))
print("--- try touch in subpath ---")
print(send("touch mydir/child.txt"))
print("--- try echo redirect ---")
print(send("echo content > mydir/child.txt"))
print("--- cat ---")
print(send("cat mydir/child.txt"))
s.close()