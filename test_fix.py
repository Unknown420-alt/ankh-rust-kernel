import socket, time, re
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
s.connect(('127.0.0.1', 5566))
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
    return re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', b.decode('utf-8', errors='replace'))
time.sleep(8); drain(1.0)
def send(cmd):
    s.sendall((cmd + '\r').encode()); time.sleep(1.5); return clean(drain(1.0))

print(">>> mkdir mydir")
print(send("mkdir mydir"))
print(">>> touch mydir/child.txt")
print(send("touch mydir/child.txt"))
print(">>> echo Hello subdirs > mydir/child.txt")
print(send("echo Hello subdirs > mydir/child.txt"))
print(">>> cat mydir/child.txt")
print(send("cat mydir/child.txt"))
print(">>> ls mydir")
print(send("ls mydir"))
print(">>> mkdir projects")
print(send("mkdir projects"))
print(">>> touch projects/notes.txt")
print(send("touch projects/notes.txt"))
print(">>> echo notes content > projects/notes.txt")
print(send("echo notes content > projects/notes.txt"))
print(">>> cat projects/notes.txt")
print(send("cat projects/notes.txt"))
print(">>> ls")
print(send("ls"))
s.close()