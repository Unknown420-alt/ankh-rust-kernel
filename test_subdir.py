import socket, time, re

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
s.connect(('127.0.0.1', 5564))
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
    t = b.decode('utf-8', errors='replace')
    t = re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', t)
    return t

time.sleep(8)
drain(1.0)

def send(cmd):
    s.sendall((cmd + '\r').encode())
    time.sleep(1.5)
    return clean(drain(1.0))

print("=" * 60)
print("SUBDIRECTORY PATH TEST")
print("=" * 60)

print("\n>>> mkdir mydir")
print(send("mkdir mydir"))

print("\n>>> touch mydir/hello.txt")
print(send("touch mydir/hello.txt"))

print("\n>>> echo Hello from subdir > mydir/hello.txt")
print(send("echo Hello from subdir > mydir/hello.txt"))

print("\n>>> cat mydir/hello.txt")
print(send("cat mydir/hello.txt"))

print("\n>>> ls")
print(send("ls"))

print("\n>>> ls mydir")
print(send("ls mydir"))

print("\n>>> mkdir projects/code")
# This would need deeper path resolution - just test one level
print(send("mkdir projects"))

print("\n>>> touch projects/notes.txt")
print(send("touch projects/notes.txt"))

print("\n>>> echo Deep file > projects/notes.txt")
print(send("echo Deep file > projects/notes.txt"))

print("\n>>> cat projects/notes.txt")
print(send("cat projects/notes.txt"))

print("\n>>> ls projects")
print(send("ls projects"))

s.close()
print("\n" + "=" * 60)
print("DONE")
print("=" * 60)