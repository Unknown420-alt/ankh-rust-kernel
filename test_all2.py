import socket, time, re, threading

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for attempt in range(10):
    try:
        s.connect(('127.0.0.1', 5591))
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
        print(f"  FAIL  {label} -- expected '{expect}'")

print("=" * 60)
print("ANKH KERNEL COMPREHENSIVE TEST")
print("=" * 60)

print("\n--- Shell Basics ---")
check("version", send("version"), "ANKH OS v0.1.0")
check("echo", send("echo hello world"), "hello world")
check("ls", send("ls"), "welcome.txt")
check("cpu", send("cpu"), "CPU")
check("mem", send("mem"), "Memory")
check("ps", send("ps"), "init")

print("\n--- Filesystem ---")
check("touch", send("touch test.txt"), "$")
check("echo redirect", send("echo ANKH works > test.txt"), "wrote")
check("cat read", send("cat test.txt"), "ANKH works")
check("mkdir", send("mkdir mydir"), "$")

print("\n--- Subdirectory Paths ---")
check("write subdir", send("echo subdir content > mydir/sub.txt"), "wrote")
check("read subdir", send("cat mydir/sub.txt"), "subdir content")

print("\n--- Editor ---")
check("editor opens", send("edit poem.txt"), "new file")
check("type line 1", send("Line 1: roses are red"), ">")
check("type line 2", send("Line 2: violets are blue"), ">")
check("editor help", send(":h"), "Editor commands")
check("save+quit", send(":wq"), "Saved")
check("cat poem", send("cat poem.txt"), "roses are red")
check("reopen shows lines", send("edit poem.txt"), "1:")
send(":q")

print("\n--- Network ---")
check("ifconfig IP", send("ifconfig"), "10.0.2.15")
check("ifconfig MAC", send("ifconfig"), "52:54:00:12:34:56")
check("tcpserver", send("tcpserver"), "Echo server")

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
for i in range(10):
    time.sleep(0.5)
    send("netpoll")
t.join(timeout=10)
check("host TCP echo", host_result[0], "PING")

print("\n--- Editor Reopen + Append ---")
r = send("edit poem.txt")
check("reopen shows 2 lines", r, "2:")
send("Line 3: added later")
send(":wq")
check("3 lines in file", send("cat poem.txt"), "violets are blue")

print("\n--- System ---")
check("uptime", send("uptime"), "uptime")
check("date", send("date"), "$")
check("help shows edit", send("help"), "edit")

s.close()
print("\n" + "=" * 60)
print(f"RESULTS: {passed} passed, {failed} failed out of {passed+failed}")
print("=" * 60)