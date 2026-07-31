"""Capture QEMU VGA screenshot via monitor TCP."""
import socket, time, subprocess, os

MON = 7580
proc = subprocess.Popen([
    r'C:\Program Files\QEMU\qemu-system-x86_64.exe',
    '-kernel', r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh',
    '-m', '128', '-device', 'VGA', '-no-reboot', '-accel', 'tcg',
    '-serial', 'none',
    '-chardev', f'socket,id=mon,host=127.0.0.1,port={MON},server=on,wait=on',
    '-monitor', 'chardev:mon', '-display', 'none',
], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

time.sleep(10)
try:
    mon = socket.socket()
    mon.settimeout(3)
    mon.connect(('127.0.0.1', MON))
    time.sleep(1)
    try: mon.recv(4096)
    except: pass
    
    # Send keyboard input via monitor's sendkey
    # But first, let's just take a screenshot of whatever state the kernel boots to
    mon.sendall(b"screendump D:\\\\kerneltest1\\\\vga_output.ppm\r\n")
    time.sleep(2)
    try: mon.recv(4096)
    except: pass
    mon.close()
    print(f"Screenshot saved")
except Exception as e:
    print(f"Error: {e}")

proc.terminate()
try: proc.wait(timeout=3)
except: proc.kill()
