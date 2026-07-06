import subprocess, time, socket, re

# Start QEMU with serial on TCP port 4321 (telnet mode)
proc = subprocess.Popen(
    [r"C:\Program Files\qemu\qemu-system-x86_64.exe",
     "-cdrom", r"D:\kerneltest1\ankh_boot.iso",
     "-m", "128",
     "-chardev", "socket,id=ser0,host=127.0.0.1,port=4321,server=on,wait=off",
     "-serial", "chardev:ser0",
     "-display", "none",
     "-no-reboot", "-no-shutdown"],
    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
)

print("Waiting 30s for kernel boot...")
time.sleep(30)

# Connect to QEMU's telnet serial socket
sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
sock.settimeout(3)
sock.connect(('127.0.0.1', 4321))
time.sleep(1)

# Telnet negotiation - discard any telnet option bytes
data = b""
try:
    data = sock.recv(4096)
except socket.timeout:
    pass

# Try to read boot output
all_output = data
time.sleep(3)
try:
    while True:
        chunk = sock.recv(4096)
        if not chunk:
            break
        all_output += chunk
except socket.timeout:
    pass

text = all_output.decode("utf-8", errors="replace")
clean = re.sub(r'\x1b\[[0-9;]*[A-Za-z]', '', text)
clean = re.sub(r'\x1b\[\?25[hl]', '', clean)
clean = re.sub(r'\x1b\[2J', '', clean)
clean = re.sub(r'\x1b\[[0-9;]*H', '', clean)
clean = re.sub(r'\x1b\[[0-9;]*m', '', clean)
clean = re.sub(r'[\x00-\x08\x0e-\x1f\x7f-\x9f]', '', clean)

idx = clean.find("Running!")
if idx >= 0:
    print(clean[idx:])
else:
    print(f"Got {len(all_output)} bytes, no Running found")
    print(clean[-500:] if len(clean) > 500 else clean)

# Send help command
print("\n--- Sending help ---")
sock.sendall(b"help\n")
time.sleep(5)

resp = b""
try:
    while True:
        chunk = sock.recv(4096)
        if not chunk:
            break
        resp += chunk
except socket.timeout:
    pass

text2 = resp.decode("utf-8", errors="replace")
clean2 = re.sub(r'\x1b\[[0-9;]*[A-Za-z]', '', text2)
clean2 = re.sub(r'\x1b\[\?25[hl]', '', clean2)
clean2 = re.sub(r'\x1b\[2J', '', clean2)
clean2 = re.sub(r'\x1b\[[0-9;]*H', '', clean2)
clean2 = re.sub(r'\x1b\[[0-9;]*m', '', clean2)
clean2 = re.sub(r'[\x00-\x08\x0e-\x1f\x7f-\x9f]', '', clean2)

print(f"Response: {len(resp)} bytes")
print(clean2)

sock.close()
proc.terminate()
proc.wait(timeout=5)
