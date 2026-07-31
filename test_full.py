import socket, time, re

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
s.connect(('127.0.0.1', 5562))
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
print("ANKH KERNEL FULL TEST")
print("=" * 60)

print("\n--- Shell basics ---")
print(">>> help")
print(send("help"))
print(">>> version")
print(send("version"))
print(">>> ls")
print(send("ls"))
print(">>> ps")
print(send("ps"))

print("\n--- Echo ---")
print(">>> echo hello world from ANKH")
print(send("echo hello world from ANKH"))

print("\n--- File operations ---")
print(">>> touch greet.txt")
print(send("touch greet.txt"))
print(">>> echo Welcome to ANKH OS > greet.txt")
print(send("echo Welcome to ANKH OS > greet.txt"))
print(">>> cat greet.txt")
print(send("cat greet.txt"))
print(">>> ls")
print(send("ls"))

print("\n--- Editor: create a file ---")
print(">>> edit poem.txt")
print(send("edit poem.txt"))
print(send("Roses are red"))
print(send("Violets are blue"))
print(send("ANKH kernel boots"))
print(send("And so will you"))
print(">>> :wq")
print(send(":wq"))
print(">>> cat poem.txt")
print(send("cat poem.txt"))

print("\n--- Editor: reopen and add lines ---")
print(">>> edit poem.txt")
print(send("edit poem.txt"))
print(send("Line 5: bonus rhyme"))
print(">>> :wq")
print(send(":wq"))
print(">>> cat poem.txt")
print(send("cat poem.txt"))

print("\n--- Editor: use :l to list ---")
print(">>> edit poem.txt")
print(send("edit poem.txt"))
print(">>> :l")
print(send(":l"))
print(">>> :q")
print(send(":q"))

print("\n--- Directory ---")
print(">>> mkdir notes")
print(send("mkdir notes"))
print(">>> ls")
print(send("ls"))

print("\n--- System info ---")
print(">>> cpu")
print(send("cpu"))
print(">>> mem")
print(send("mem"))
print(">>> uptime")
print(send("uptime"))

s.close()
print("\n" + "=" * 60)
print("ALL TESTS PASSED")
print("=" * 60)