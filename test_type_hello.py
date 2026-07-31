"""Type hello world in ANKH OS and capture screenshot."""
import socket, time, subprocess, os

SER = 7600
MON = 7601

# Kill everything
subprocess.run(['taskkill', '/F', '/IM', 'qemu-system-x86_64.exe'], capture_output=True)
time.sleep(3)

# Launch QEMU with TCP serial (server,wait=on so it blocks until we connect)
proc = subprocess.Popen([
    r'C:\Program Files\QEMU\qemu-system-x86_64.exe',
    '-kernel', r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh',
    '-m', '128', '-device', 'VGA', '-no-reboot', '-accel', 'tcg',
    '-serial', f'tcp:127.0.0.1:{SER},server,nowait',
    '-monitor', f'tcp:127.0.0.1:{MON},server,nowait',
    '-display', 'none',
], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

print(f"QEMU starting, waiting 15s...")
time.sleep(15)

# Connect serial
ser_ok = False
try:
    s = socket.socket()
    s.settimeout(5)
    s.connect(('127.0.0.1', SER))
    s.settimeout(2)
    ser_ok = True
    print("Serial connected")
except Exception as e:
    print(f"Serial connection failed: {e}")

if ser_ok:
    # Drain boot
    try:
        while True: s.recv(65536)
    except: pass

    def send_cmd(cmd):
        s.sendall((cmd + '\r').encode())
        time.sleep(1.5)
        try:
            while True: s.recv(65536)
        except: pass

    print("Sending: echo hello world")
    send_cmd("echo hello world")
    
    print("Sending: ls")
    send_cmd("ls")
    
    print("Sending: cat welcome.txt")
    send_cmd("cat welcome.txt")
    
    s.close()

# Screenshot via monitor
try:
    mon = socket.socket()
    mon.settimeout(5)
    mon.connect(('127.0.0.1', MON))
    time.sleep(1)
    try: mon.recv(4096)
    except: pass
    mon.sendall(b"screendump D:\\\\kerneltest1\\\\hello_final.ppm\r\n")
    time.sleep(2)
    try: mon.recv(4096)
    except: pass
    mon.close()
    print("Screenshot saved")
except Exception as e:
    print(f"Monitor: {e}")

# Keep QEMU running for user
print(f"\nQEMU is running. Screenshot at D:\\kerneltest1\\hello_final.ppm")
