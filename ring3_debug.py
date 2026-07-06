"""GDB RSP client that traces ring 3 syscall dispatch.
Connects to QEMU, boots kernel, waits for ring3 command via serial,
then traces the syscall path."""
import socket, time, subprocess, os, sys, threading

def gdb_connect(port=1234):
    s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    s.settimeout(10)
    s.connect(('127.0.0.1', port))
    return s

def rsp_send_recv(sock, packet):
    c = sum(packet.encode()) & 0xFF
    sock.sendall(f"${packet}#{c:02x}".encode())
    sock.settimeout(5)
    buf = b""
    while True:
        try:
            ch = sock.recv(1)
            if ch == b'$':
                buf = b""
                continue
            if ch == b'#':
                cs = sock.recv(2)
                return buf.decode('ascii', errors='replace')
            buf += ch
        except socket.timeout:
            return None

def read_regs(sock):
    resp = rsp_send_recv(sock, "g")
    if not resp:
        return {}
    names = ['rax','rbx','rcx','rdx','rsi','rdi','rbp','rsp','rip','r8','r9','r10','r11','r12','r13','r14','r15']
    regs = {}
    for i, name in enumerate(names):
        start = i * 16
        if start + 16 <= len(resp):
            regs[name] = int(resp[start:start+16], 16)
    # RFLAGS is at index 17 (after the 16 GPRs in x86_64)
    if len(resp) > 17*16+8:
        regs['rflags'] = int(resp[17*16+8:17*16+16], 16)
    return regs

def read_mem(sock, addr, length):
    resp = rsp_send_recv(sock, f"m{addr:x},{length:x}")
    if not resp:
        return None
    return bytes.fromhex(resp)

def main():
    print("=== ANKH Ring 3 Debug Session ===")
    print()
    
    # Start QEMU with GDB server
    qemu = r"C:\Program Files\QEMU\qemu-system-x86_64.exe"
    ankh = r"D:\kerneltest1\ankh.bin"
    serial_log = r"D:\kerneltest1\ring3_trace.log"
    
    # Kill any existing QEMU
    os.system("taskkill /f /im qemu-system-x86_64.exe >nul 2>&1")
    time.sleep(1)
    
    # Launch QEMU with GDB server and file-based serial
    qemu_args = [
        qemu, "-kernel", ankh,
        "-m", "128", "-nographic", "-no-reboot", "-display", "none",
        "-accel", "tcg",
        "-netdev", "user,id=net0,hostfwd=tcp::7000-:7",
        "-device", "virtio-net-pci,netdev=net0,disable-legacy=off,disable-modern=on",
        "-serial", f"file:{serial_log}",
        "-monitor", "none",
        "-gdb", "tcp::1234,server=on",
        "-S"
    ]
    
    print(f"Starting QEMU with GDB on port 1234 (paused)...")
    proc = subprocess.Popen(qemu_args)
    time.sleep(3)
    
    # Connect GDB
    print("Connecting GDB client...")
    try:
        sock = gdb_connect(1234)
    except Exception as e:
        print(f"GDB connect failed: {e}")
        proc.kill()
        return
    
    # Verify connection
    resp = rsp_send_recv(sock, "?")
    print(f"Target: {resp}")
    
    # Read initial registers
    regs = read_regs(sock)
    print(f"Initial RIP: 0x{regs.get('rip', 0):x}")
    
    # Continue boot
    print("\nContinuing boot (10 seconds)...")
    rsp_send_recv(sock, "c")
    time.sleep(10)
    
    # Stop execution
    print("Stopping CPU...")
    # Send 'c' was async, need to interrupt
    sock.sendall(b"\x03")
    time.sleep(1)
    resp = rsp_send_recv(sock, "?")
    print(f"Stopped: {resp}")
    
    # Read registers after boot
    regs = read_regs(sock)
    rip = regs.get('rip', 0)
    print(f"RIP after boot: 0x{rip:x}")
    
    # Check if we can read the shell code at 0x390000
    print("\nChecking shell code at 0x390000...")
    code = read_mem(sock, 0x390000, 16)
    if code:
        print(f"  First 16 bytes: {code.hex()}")
    else:
        print("  Could not read memory")
    
    # Now I need to type 'ring3' into the serial port
    # The serial is file-based so I can't type directly
    # Instead, let me use QEMU's monitor to send serial data
    
    print("\n=== Need to type 'ring3' in serial to trigger the transition ===")
    print("Since serial is file-based, switching to chardev approach...")
    
    # Kill this QEMU and restart with interactive serial
    proc.kill()
    time.sleep(1)
    sock.close()
    
    print("\nRelaunching QEMU with interactive serial + GDB...")
    # Use a TCP chardev for serial that we can write to
    qemu_args2 = [
        qemu, "-kernel", ankh,
        "-m", "128", "-nographic", "-no-reboot", "-display", "none",
        "-accel", "tcg",
        "-netdev", "user,id=net0,hostfwd=tcp::7000-:7",
        "-device", "virtio-net-pci,netdev=net0,disable-legacy=off,disable-modern=on",
        "-serial", "tcp:127.0.0.1:6670,server=on,wait=off",
        "-monitor", "none",
        "-S"
    ]
    
    proc2 = subprocess.Popen(qemu_args2)
    time.sleep(3)
    
    # Connect to serial
    serial = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    serial.settimeout(3)
    serial.connect(('127.0.0.1', 6670))
    
    # Let kernel boot
    print("Booting kernel...")
    time.sleep(8)
    
    # Drain boot output
    boot = b""
    for _ in range(50):
        try:
            boot += serial.recv(4096)
        except:
            break
        time.sleep(0.05)
    
    decoded = boot.decode('utf-8', errors='replace')
    # Check for ring3 in help
    if 'ring3' in decoded:
        print("Kernel booted, ring3 command available")
    
    # Send ring3 command
    print("Sending 'ring3' command...")
    serial.sendall(b'ring3\r')
    time.sleep(3)
    
    # Capture output
    resp = b""
    for _ in range(50):
        try:
            resp += serial.recv(4096)
        except:
            break
        time.sleep(0.05)
    
    decoded2 = resp.decode('utf-8', errors='replace')
    cleaned = re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', decoded2)
    print("\n=== Ring 3 output ===")
    for line in cleaned.split('\n'):
        if line.strip():
            print(f"  {line.strip()}")
    
    # Now stop CPU and check state
    print("\n=== Attaching GDB to check CPU state ===")
    # QEMU has no GDB server in this mode, so let's check the serial trace
    
    proc2.kill()
    serial.close()
    
    print("\nDone.")

import re
if __name__ == "__main__":
    main()
