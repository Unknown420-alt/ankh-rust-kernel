"""Boot ANKH OS, type commands via QEMU monitor sendkey, capture screenshot."""
import socket, time, subprocess, os

MON_PORT = 7585
proc = subprocess.Popen([
    r'C:\Program Files\QEMU\qemu-system-x86_64.exe',
    '-kernel', r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh',
    '-m', '128', '-device', 'VGA', '-no-reboot', '-accel', 'tcg',
    '-serial', 'none',
    '-chardev', f'socket,id=mon,host=127.0.0.1,port={MON_PORT},server=on,wait=on',
    '-monitor', 'chardev:mon', '-display', 'none',
], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

time.sleep(10)

try:
    mon = socket.socket()
    mon.settimeout(5)
    mon.connect(('127.0.0.1', MON_PORT))
    time.sleep(0.5)
    try: mon.recv(4096)
    except: pass

    def send_key(key):
        mon.sendall(f"sendkey {key}\r\n".encode())
        time.sleep(0.15)
        try: mon.recv(4096)
        except: pass

    def send_text(text):
        for ch in text:
            if ch == ' ':
                send_key('spc')
            elif ch == '\r':
                send_key('ret')
            else:
                send_key(ch)
            time.sleep(0.05)

    # Type "echo hello world"
    print("Typing: echo hello world")
    send_text("echo hello world")
    time.sleep(0.3)
    send_key('ret')
    time.sleep(1)

    # Type "ls"
    print("Typing: ls")
    send_text("ls")
    time.sleep(0.3)
    send_key('ret')
    time.sleep(1)

    # Type "cat welcome.txt"
    print("Typing: cat welcome.txt")
    send_text("cat welcome.txt")
    time.sleep(0.3)
    send_key('ret')
    time.sleep(1)

    # Screenshot
    mon.sendall(b"screendump D:\\\\kerneltest1\\\\hello_output.ppm\r\n")
    time.sleep(2)
    try: mon.recv(4096)
    except: pass
    mon.close()
    print("Screenshot saved: hello_output.ppm")

except Exception as e:
    print(f"Error: {e}")

proc.terminate()
try: proc.wait(timeout=3)
except: proc.kill()
