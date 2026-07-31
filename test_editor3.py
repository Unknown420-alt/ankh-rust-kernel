import socket, time, re

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
s.connect(('127.0.0.1', 5559))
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
    time.sleep(2.0)
    return clean(drain(1.5))

print("=" * 60)
print("EDITOR TEST")
print("=" * 60)

print("\n>>> edit note.txt")
print(send("edit note.txt"))

print("--- Type lines ---")
print(send("First line of my note"))
print(send("Second line has important info"))
print(send("Third line ends the note"))

print("--- Save :wq ---")
print(send(":wq"))

print("\n>>> cat note.txt")
print(send("cat note.txt"))

print("\n>>> edit note.txt (reopen)")
print(send("edit note.txt"))

print("--- Add line ---")
print(send("Fourth line added later"))
print("--- :wq ---")
print(send(":wq"))

print("\n>>> cat note.txt (updated)")
print(send("cat note.txt"))

print("\n>>> ls")
print(send("ls"))

s.close()
print("\nDone!")