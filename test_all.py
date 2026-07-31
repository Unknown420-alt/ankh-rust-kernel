import socket, time, re, threading

# Connect to serial
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for attempt in range(10):
    try:
        s.connect(('127.0.0.1', 5590))
        break
    except:
        time.sleep(1)
else:
    print("FAIL: Cannot connect"); exit(1)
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
    time.sleep(1.2)
    return clean(drain(0.8))

passed = 0
failed = 0
def check(label, output, expect):
    global passed, failed
    if expect in output:
        passed += 1
        print(f"  PASS  {label}")
    else:
        failed += 1
        print(f"  FAIL  {label} — expected '{expect}' in output")

print("=" * 60)
print("ANKH KERNEL COMPREHENSIVE TEST")
print("=" * 60)

print("\n--- Shell Basics ---")
r = send("version")
check("version", r, "ANKH OS v0.1.0")
r = send("echo hello world")
check("echo", r, "hello world")
r = send("ls")
check("ls", r, "welcome.txt")
r = send("cpu")
check("cpu", r, "CPU")
r = send("mem")
check("mem", r, "Memory")
r = send("ps")
check("ps", r, "init")

print("\n--- Filesystem ---")
r = send("touch test.txt")
check("touch", r, "$")
r = send("echo ANKH works > test.txt")
check("echo redirect", r, "wrote")
r = send("cat test.txt")
check("cat read", r, "ANKH works")
r = send("mkdir mydir")
check("mkdir", r, "$")

print("\n--- Subdirectory Paths ---")
r = send("echo subdir content > mydir/sub.txt")
check("write subdir", r, "wrote")
r = send("cat mydir/sub.txt")
check("read subdir", r, "subdir content")

print("\n--- Editor ---")
r = send("edit poem.txt")
check("editor opens", r, "new file")
r = send("Line 1: roses are red")
check("type line 1", r, ">")
r = send("Line 2: violets are blue")
check("type line 2", r, ">")
r = send(":h")
check("editor help", r, "Editor commands")
r = send(":wq")
check("save+quit", r, "Saved")
r = send("cat poem.txt")
check("cat poem", r, "roses are red")
r = send("edit poem.txt")
check("reopen shows lines", r, "1:")
r = send(":q")
check("quit discard", r, "$")

print("\n--- Network ---")
r = send("ifconfig")
check("ifconfig IP", r, "10.0.2.15")
r = send("ifconfig MAC", r, "52:54:00:12:34:56")
r = send("tcpserver")
check("tcpserver", r, "Echo server")
r = send("netpoll")
check("netpoll", r, "$")

print("\n--- TCP from Host ---")
host_result = ["timeout"]
def host_connect():
    time.sleep(1)
    try:
        tcps = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        tcps.settimeout(5)
        tcps.connect(('127.0.0.1', 7000))
        tcps.sendall(b'PING\n')
        time.sleep(2)
        resp = tcps.recv(1024)
        host_result[0] = resp.decode().strip()
        tcps.close()
    except Exception as e:
        host_result[0] = f"error: {e}"

t = threading.Thread(target=host_connect)
t.start()
# Poll during host connection
for i in range(10):
    time.sleep(0.5)
    send("netpoll")
t.join(timeout=10)
check("host TCP echo", host_result[0], "PING")

print("\n--- Editor Reopen with Line Numbers ---")
r = send("edit poem.txt")
check("reopen shows 2 lines", r, "2:")
r = send("Line 3: added later")
r = send(":wq")
r = send("cat poem.txt")
check("3 lines in file", r, "violets are blue")

print("\n--- System ---")
r = send("uptime")
check("uptime", r, "uptime")
r = send("date")
check("date", r, "$")
r = send("help")
check("help shows edit", r, "edit")

s.close()
print("\n" + "=" * 60)
print(f"RESULTS: {passed} passed, {failed} failed")
print("=" * 60)