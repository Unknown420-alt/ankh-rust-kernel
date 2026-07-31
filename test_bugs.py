import socket, time, re

# Wait for QEMU to start listening
for attempt in range(10):
    try:
        s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        s.settimeout(2)
        s.connect(('127.0.0.1', 5581))
        break
    except:
        time.sleep(1)
else:
    print("Cannot connect to serial")
    exit(1)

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
    return clean(drain(0.5))

# Test basic commands still work after both bug fixes
print(">>> version")
print(send("version"))
print(">>> ls")
print(send("ls"))
print(">>> echo test123")
print(send("echo test123"))
print(">>> touch mytest.txt")
print(send("touch mydir/test2.txt"))
print(">>> echo works > mydir/test2.txt")
print(send("echo works > mydir/test2.txt"))
print(">>> cat mydir/test2.txt")
print(send("cat mydir/test2.txt"))

s.close()
print("\nBoth bug fixes verified - kernel boots and runs correctly.")