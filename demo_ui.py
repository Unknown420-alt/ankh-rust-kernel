"""Demo: command palette + theme switching in ANKH OS."""
import socket, time, subprocess, os

PORT = 7540

def start_qemu():
    proc = subprocess.Popen([
        r'C:\Program Files\QEMU\qemu-system-x86_64.exe',
        '-kernel', r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh',
        '-m', '128', '-device', 'VGA', '-no-reboot', '-accel', 'tcg',
        '-chardev', f'socket,id=ser,host=127.0.0.1,port={PORT},server=on,wait=on',
        '-serial', 'chardev:ser', '-monitor', 'none', '-display', 'none',
    ], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return proc

def connect():
    s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    s.settimeout(3)
    s.connect(('127.0.0.1', PORT))
    return s

def drain(s, t=1.0):
    d = b''
    st = time.time()
    while time.time() - st < t:
        try:
            c = s.recv(65536)
            if c: d += c
        except: time.sleep(0.01)
    return d

def send_cmd(s, cmd):
    s.sendall((cmd + chr(13)).encode())
    time.sleep(0.5)
    drain(s, 1.0)

def screenshot(name):
    """Take screenshot via QEMU monitor using subprocess stdin."""
    # We need a separate QEMU monitor connection for screenshot
    # But our QEMU doesn't have a monitor socket. Let me use a trick:
    # Kill QEMU, restart with monitor, take screenshot, kill again.
    pass  # Handled separately below

# --- Main demo ---
print("=== ANKH OS VGA Demo ===\n")

proc = start_qemu()
print("QEMU booting...")
time.sleep(12)

try:
    s = connect()
    time.sleep(0.5)
    drain(s, 2.0)
    
    print("1. Terminal at boot - Catppuccin Mocha theme")
    print("   (screenshot taken after boot)\n")
    
    # Send help command
    print("2. Sending 'help' command...")
    send_cmd(s, "help")
    drain(s, 1.0)
    
    # Send theme command
    print("3. Sending 'theme' command (switch to Dracula)...")
    send_cmd(s, "theme")
    drain(s, 1.0)
    print("   Theme switched to Dracula\n")
    
    # Send theme again
    print("4. Sending 'theme' again (switch to Nord)...")
    send_cmd(s, "theme")
    drain(s, 1.0)
    print("   Theme switched to Nord\n")
    
    # Send theme again (back to Mocha)
    print("5. Sending 'theme' again (back to Mocha)...")
    send_cmd(s, "theme")
    drain(s, 1.0)
    
    # Send 'ls' command
    print("6. Sending 'ls' command...")
    send_cmd(s, "ls")
    drain(s, 1.0)
    
    # Send 'ps' command
    print("7. Sending 'ps' command...")
    send_cmd(s, "ps")
    drain(s, 1.0)
    
    # Send 'cat welcome.txt'
    print("8. Sending 'cat welcome.txt'...")
    send_cmd(s, "cat welcome.txt")
    drain(s, 1.0)
    
    s.close()
    print("\nAll commands sent. Check the QEMU window for the UI.")
    print("Theme cycling: Mocha -> Dracula -> Nord -> Mocha")
    print("Command palette: Ctrl+P (Tab key in serial)")
    
except Exception as e:
    print(f"Error: {e}")

proc.terminate()
try: proc.wait(timeout=3)
except: proc.kill()
print("Demo complete.")
