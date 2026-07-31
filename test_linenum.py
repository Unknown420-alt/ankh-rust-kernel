import socket, time, re

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
s.connect(('127.0.0.1', 5561))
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
print("EDITOR WITH LINE NUMBERS TEST")
print("=" * 60)

# Create file first
print("\n>>> echo ANKH > test.txt")
print(send("echo ANKH kernel works > test.txt"))

# Open it in editor — should show line number
print("\n>>> edit test.txt")
print(send("edit test.txt"))

# Add more lines
print("--- Add lines ---")
print(send("Second line"))
print(send("Third line"))

# List with line numbers
print("--- :l list ---")
print(send(":l"))

# Save and reopen to see line numbers on load
print("--- :wq ---")
print(send(":wq"))

print("\n>>> edit test.txt")
print(send("edit test.txt"))

print("--- :wq (just reopen to see line numbers) ---")
print(send(":wq"))

print("\n>>> cat test.txt")
print(send("cat test.txt"))

s.close()
print("\nDone!")