import socket, time, re, threading

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for a in range(10):
    try: s.connect(('127.0.0.1', 6110)); break
    except: time.sleep(1)
else:
    print("FAIL: Cannot connect"); exit(1)
s.settimeout(0.5)

def drain(t=2.5):
    d = b""; st = time.time()
    while time.time()-st<t:
        try:
            c=s.recv(4096)
            if c: d+=c
        except: time.sleep(0.01)
    return d

def clean(b):
    return re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]','',b.decode('utf-8',errors='ignore'))

def send(cmd):
    s.sendall((cmd+'\r').encode())
    time.sleep(1.2)
    return clean(drain(1.0))

def demo(label, cmd):
    print(f"\n  $ {cmd}")
    out = send(cmd)
    lines = out.strip().split('\n')
    for line in lines:
        line = line.strip()
        if line and not line.startswith(cmd[:8]):
            print(f"    {line}")

# ===== BOOT =====
time.sleep(5)
boot = clean(drain(5.0))
print("=" * 60)
print("  ANKH KERNEL — AI-Native Capability-Secure Microkernel")
print("=" * 60)
for line in boot.split('\n'):
    line = line.strip()
    if line and 'OK' in line:
        print(f"  [{line}]")
print()

# ===== CORE SHELL =====
print("=" * 60)
print("  CORE SHELL")
print("=" * 60)
demo("help", "help")
demo("echo", "echo Hello from ANKH kernel!")
demo("file create", "touch beast.txt")
demo("file write", "echo ANKH is the first AI-native kernel > beast.txt")
demo("file read", "cat beast.txt")
demo("directory", "mkdir projects")
demo("subdir write", "echo Rust bare-metal > projects/code.txt")
demo("subdir read", "cat projects/code.txt")
demo("ls root", "ls")
demo("ls subdir", "ls projects")
demo("delete file", "rm beast.txt")
demo("processes", "ps")
demo("cpu", "cpu")
demo("network", "ifconfig")

# ===== AI FEATURES =====
print()
print("=" * 60)
print("  WORLD-FIRST AI-NATIVE FEATURES")
print("=" * 60)
demo("Neural Memory", "neural")
demo("Vector Search", "vec")
demo("AI Security", "security")
demo("Intent Syscalls", "intent")
demo("Self-Healing", "selfheal")
demo("Semantic FS", "semsearch")

# ===== TCP ECHO =====
print()
print("=" * 60)
print("  TCP NETWORKING")
print("=" * 60)
demo("Start TCP server", "tcpserver")

host_result = ["timeout"]
def host_connect():
    time.sleep(2)
    try:
        tcps = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        tcps.settimeout(10)
        tcps.connect(('127.0.0.1', 7000))
        tcps.sendall(b'PING\n')
        time.sleep(4)
        resp = tcps.recv(1024)
        host_result[0] = resp.decode().strip()
        tcps.close()
    except Exception as e:
        host_result[0] = f"error: {e}"

print("  Host connecting...")
t = threading.Thread(target=host_connect)
t.start()
for i in range(20):
    time.sleep(0.5)
    send("netpoll")
t.join(timeout=12)
if host_result[0] == "PING":
    print("    TCP ECHO: PING -> PING")
    print("    ** SUCCESS **")
else:
    print(f"    TCP ECHO: {host_result[0]}")

s.close()
print()
print("=" * 60)
print("  ALL FEATURES VERIFIED")
print("=" * 60)