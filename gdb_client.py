"""Minimal GDB Remote Serial Protocol client for QEMU debugging."""
import socket, struct, time, sys

def checksum(data):
    return sum(data) & 0xFF

def send_packet(sock, packet):
    c = checksum(packet.encode())
    msg = f"${packet}#{c:02x}"
    sock.sendall(msg.encode())

def recv_packet(sock, timeout=5):
    sock.settimeout(timeout)
    buf = b""
    while True:
        try:
            ch = sock.recv(1)
            if not ch:
                return None
            if ch == b'$':
                buf = b""
                continue
            if ch == b'#':
                # Read checksum
                cs = sock.recv(2)
                return buf.decode('ascii', errors='replace')
            buf += ch
        except socket.timeout:
            return None

def g_read_reg(sock, reg_num):
    """Read register by number."""
    send_packet(sock, f"p{reg_num:x}")
    resp = recv_packet(sock)
    if resp and resp.startswith(''):
        return int(resp, 16) if resp else 0
    return None

def g_read_regs(sock):
    """Read all registers."""
    send_packet(sock, "g")
    resp = recv_packet(sock)
    if not resp:
        return None
    # Parse register values (8 bytes each, little-endian hex)
    vals = []
    for i in range(0, min(len(resp), 256), 16):
        chunk = resp[i:i+16]
        if len(chunk) == 16:
            vals.append(int.from_bytes(bytes.fromhex(chunk), 'little'))
        else:
            break
    return vals

def g_step(sock):
    """Single step."""
    send_packet(sock, "s")
    resp = recv_packet(sock)
    # Read registers after step
    send_packet(sock, "g")
    resp = recv_packet(sock)
    return resp

def g_continue(sock):
    """Continue execution."""
    send_packet(sock, "c")
    # Don't wait for response — target runs until breakpoint

def g_set_breakpoint(sock, addr):
    """Set software breakpoint at addr."""
    send_packet(sock, f"Z0,{addr:x},1")

def g_remove_breakpoint(sock, addr):
    """Remove breakpoint."""
    send_packet(sock, f"z0,{addr:x},1")

def main():
    sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    sock.settimeout(5)
    
    print("Connecting to QEMU GDB server on port 1234...")
    sock.connect(('127.0.0.1', 1234))
    
    # Send initial query
    send_packet(sock, "?")
    resp = recv_packet(sock)
    print(f"Target status: {resp}")
    
    # Set architecture
    send_packet(sock, "qSupported:multiprocess+;xmlRegisters=i386")
    resp = recv_packet(sock)
    print(f"Supported: {resp[:80] if resp else 'None'}")
    
    # Read registers to verify connection
    regs = g_read_regs(sock)
    if regs:
        # x86_64: RAX=0, RBX=1, RCX=2, RDX=3, RSI=4, RDI=5, RBP=6, RSP=7, RIP=8
        rip = regs[8] if len(regs) > 8 else 0
        rsp = regs[7] if len(regs) > 7 else 0
        print(f"RIP=0x{rip:x} RSP=0x{rsp:x}")
    
    # Continue boot
    print("\nContinuing boot (QEMU was paused with -S)...")
    g_continue(sock)
    time.sleep(8)  # Wait for kernel to boot
    
    # Stop and read state
    print("\nSending interrupt to stop...")
    # Send interrupt character
    sock.sendall(b"\x03")
    time.sleep(1)
    resp = recv_packet(sock)
    
    # Read registers
    regs = g_read_regs(sock)
    if regs:
        names = ['RAX','RBX','RCX','RDX','RSI','RDI','RBP','RSP','RIP','RFLAGS']
        for i, name in enumerate(names[:min(len(regs), 10)]):
            print(f"  {name}=0x{regs[i]:016x}")
    
    print("\nDone. QEMU still running for further debugging.")
    print(f"Serial chardev on port 6630")
    
    sock.close()

if __name__ == "__main__":
    main()
