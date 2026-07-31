import socket, time, os

s = socket.socket()
s.settimeout(5)
s.connect(('127.0.0.1', 4444))
time.sleep(0.3)

# Read initial response
try:
    while True:
        d = s.recv(4096)
        if not d: break
except: pass

# Try sending Ctrl+Alt+Del first to reset keyboard controller
print("Sending ctrl+alt+del...")
s.sendall(b'sendkey ctrl-alt-delete\n')
time.sleep(1)
try:
    while True:
        d = s.recv(4096)
        if not d: break
except: pass

# Send 'echo hello'
print("Sending 'h'...")
s.sendall(b'sendkey h\n')
time.sleep(1.5)
try:
    while True:
        d = s.recv(4096)
        if not d: break
except: pass

print("Sending 'e'...")
s.sendall(b'sendkey e\n')
time.sleep(1)
try:
    while True:
        d = s.recv(4096)
        if not d: break
except: pass

print("Sending 'l'...")
s.sendall(b'sendkey l\n')
time.sleep(1)
try:
    while True:
        d = s.recv(4096)
        if not d: break
except: pass

print("Sending 'l'...")
s.sendall(b'sendkey l\n')
time.sleep(1)
try:
    while True:
        d = s.recv(4096)
        if not d: break
except: pass

print("Sending 'o'...")
s.sendall(b'sendkey o\n')
time.sleep(1)
try:
    while True:
        d = s.recv(4096)
        if not d: break
except: pass

print("Sending enter...")
s.sendall(b'sendkey ret\n')
time.sleep(3)

# Capture screen
print("Capturing screen...")
s.sendall(b'screendump E:\\vmtest\\kerneltest1\\cmd_test.ppm\n')
time.sleep(2)
try:
    while True:
        d = s.recv(4096)
        if not d: break
except: pass

# Now send 'help'
for ch in 'help':
    s.sendall(('sendkey ' + ch + '\n').encode())
    time.sleep(0.5)
    try:
        while True:
            d = s.recv(4096)
            if not d: break
    except: pass

s.sendall(b'sendkey ret\n')
time.sleep(3)

# Capture
s.sendall(b'screendump E:\\vmtest\\kerneltest1\\cmd_help2.ppm\n')
time.sleep(2)
try:
    while True:
        d = s.recv(4096)
        if not d: break
except: pass

# Also capture VGA buffer
s.sendall(b'memsave 0xB8000 4000 E:\\vmtest\\kerneltest1\\vga_buf2.bin\n')
time.sleep(1.5)
try:
    while True:
        d = s.recv(4096)
        if not d: break
except: pass

s.close()

# Check results
for f in ['cmd_test.ppm', 'cmd_help2.ppm', 'vga_buf2.bin']:
    path = f'E:/vmtest/kerneltest1/{f}'
    if os.path.exists(path):
        print(f'{f}: {os.path.getsize(path)} bytes OK')
    else:
        print(f'{f}: NOT FOUND')

# Check VGA buffer
path = 'E:/vmtest/kerneltest1/vga_buf2.bin'
if os.path.exists(path):
    with open(path, 'rb') as f:
        vga = f.read(4000)
    print(f'\nVGA Text Buffer after commands:')
    for r in range(25):
        line = ''
        for c in range(80):
            idx = (r * 80 + c) * 2
            ch = vga[idx]
            if ch == 0: ch = 32
            line += chr(ch)
        if line.strip():
            print(f'  Row {r:2d}: {line}')
