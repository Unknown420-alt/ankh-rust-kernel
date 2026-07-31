import socket, time, re

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
s.connect(('127.0.0.1', 5557))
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
print("EDITOR TEST")
print("=" * 60)

# Create a file with the editor
print("\n>>> edit note.txt")
r = send("edit note.txt")
print(r)

# Type some lines
print("--- Typing 3 lines ---")
r = send("First line of my note")
print(r)
r = send("Second line with important info")
print(r)
r = send("Third line ends the note")
print(r)

# Save and quit
print("--- :wq ---")
r = send(":wq")
print(r)

# Read the file back
print("\n>>> cat note.txt")
r = send("cat note.txt")
print(r)

# Edit existing file, add more lines
print("\n>>> edit note.txt")
r = send("edit note.txt")
print(r)

r = send("Fourth line added later")
print(r)
r = send(":wq")
print(r)

# Read updated file
print("\n>>> cat note.txt")
r = send("cat note.txt")
print(r)

# List files
print("\n>>> ls")
r = send("ls")
print(r)

s.close()
print("\n" + "=" * 60)
print("ALL EDITOR TESTS COMPLETE")
print("=" * 60)