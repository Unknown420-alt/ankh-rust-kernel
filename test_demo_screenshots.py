"""Take screenshots of ANKH OS UI at different states."""
import socket, time, subprocess, os

PORT_SER = 7550
PORT_MON = 7551

proc = subprocess.Popen([
    r'C:\Program Files\QEMU\qemu-system-x86_64.exe',
    '-kernel', r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh',
    '-m', '128', '-device', 'VGA', '-no-reboot', '-accel', 'tcg',
    '-chardev', f'socket,id=ser,host=127.0.0.1,port={PORT_SER},server=on,wait=on',
    '-serial', 'chardev:ser',
    '-chardev', f'socket,id=mon,host=127.0.0.1,port={PORT_MON},server=on,wait=on',
    '-monitor', 'chardev:mon', '-display', 'none',
], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

print("QEMU booting...")
time.sleep(12)

# Connect to monitor for screenshots
def take_screenshot(name):
    try:
        mon = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        mon.settimeout(3)
        mon.connect(('127.0.0.1', PORT_MON))
        time.sleep(0.5)
        try: mon.recv(4096)
        except: pass
        path = f'D:\\kerneltest1\\{name}.ppm'
        mon.sendall(f"screendump {path}\r\n".encode())
        time.sleep(1.5)
        try: mon.recv(4096)
        except: pass
        mon.close()
        print(f"  Screenshot: {name}.ppm")
    except Exception as e:
        print(f"  Screenshot failed: {e}")

# Connect to serial for commands
def send_cmd(s, cmd):
    s.sendall((cmd + chr(13)).encode())
    time.sleep(0.5)
    try:
        while True: s.recv(65536)
    except: pass

# Take boot screenshot
print("1. Boot state (Mocha theme)")
take_screenshot("demo_01_boot")

# Connect serial
ser = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
ser.settimeout(3)
ser.connect(('127.0.0.1', PORT_SER))
time.sleep(0.5)
try: ser.recv(65536)
except: pass

# Send 'help'
print("2. After 'help' command")
send_cmd(ser, "help")
take_screenshot("demo_02_help")

# Send 'ls'
print("3. After 'ls'")
send_cmd(ser, "ls")
take_screenshot("demo_03_ls")

# Send 'cat welcome.txt'
print("4. After 'cat welcome.txt'")
send_cmd(ser, "cat welcome.txt")
take_screenshot("demo_04_cat")

# Switch to Dracula
print("5. Dracula theme")
send_cmd(ser, "theme")
take_screenshot("demo_05_dracula")

# Switch to Nord
print("6. Nord theme")
send_cmd(ser, "theme")
take_screenshot("demo_06_nord")

# Switch back to Mocha
print("7. Back to Mocha")
send_cmd(ser, "theme")
take_screenshot("demo_07_mocha")

# Tab key for palette (0x09)
print("8. Command palette (Tab key)")
ser.sendall(bytes([0x09]))
time.sleep(1)
take_screenshot("demo_08_palette")

# Type filter
ser.sendall(b"hel")
time.sleep(0.5)
take_screenshot("demo_09_palette_filter")

ser.close()
proc.terminate()
try: proc.wait(timeout=3)
except: proc.kill()

print("\nAll screenshots saved to D:\\kerneltest1\\demo_*.ppm")
