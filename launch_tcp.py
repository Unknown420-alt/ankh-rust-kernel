"""Launch ANKH OS QEMU with serial TCP for PowerShell interaction + screenshot."""
import socket, time, subprocess, os

SER_PORT = 7560

# Launch QEMU with serial TCP (server mode - we connect to it)
proc = subprocess.Popen([
    r'C:\Program Files\QEMU\qemu-system-x86_64.exe',
    '-kernel', r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh',
    '-m', '128', '-device', 'VGA', '-no-reboot', '-accel', 'tcg',
    '-serial', f'tcp:127.0.0.1:{SER_PORT},server,nowait',
    '-display', 'none',
], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

print(f"QEMU started. Serial on TCP port {SER_PORT}")
print("Boot waiting...")
time.sleep(12)

# Connect and take initial screenshot
try:
    s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    s.settimeout(3)
    s.connect(('127.0.0.1', SER_PORT))
    
    # Drain boot output
    data = b''
    try:
        while True:
            c = s.recv(65536)
            if c: data += c
            else: break
    except: pass
    
    # Send some commands to test
    s.sendall(b"ls\r\n")
    time.sleep(1)
    try:
        while True: s.recv(65536)
    except: pass
    
    s.sendall(b"cat welcome.txt\r\n")
    time.sleep(1)
    try:
        while True: s.recv(65536)
    except: pass
    
    s.close()
    print("Commands sent. QEMU is running.")
    print(f"Connect from PowerShell: (New-Object Net.Sockets.TcpClient).Connect('127.0.0.1', {SER_PORT})")
    
except Exception as e:
    print(f"Error: {e}")

# Don't terminate - leave QEMU running
print("QEMU is running in the background.")
print(f"Use PowerShell to connect: $s = New-Object System.Net.Sockets.TcpClient; $s.Connect('127.0.0.1', {SER_PORT})")
