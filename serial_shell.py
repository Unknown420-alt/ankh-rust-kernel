"""Interactive serial bridge for ANKH kernel via QEMU TCP serial."""
import socket, sys, threading, time

PORT = 4444

def reader(sock):
    """Read from QEMU serial and print to terminal."""
    while True:
        try:
            data = sock.recv(4096)
            if not data:
                break
            sys.stdout.buffer.write(data)
            sys.stdout.flush()
        except:
            break

print(f"Connecting to ANKH kernel on port {PORT}...")
sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
sock.settimeout(10)
try:
    sock.connect(("127.0.0.1", PORT))
except Exception as e:
    print(f"Connection failed: {e}")
    print("Make sure QEMU is running with: -serial tcp:127.0.0.1:4444,server=on,wait=off")
    sys.exit(1)

print("Connected! Type commands at the prompt.")
print("(Press Ctrl+C to exit)\n")

# Start reader thread
t = threading.Thread(target=reader, args=(sock,), daemon=True)
t.start()

# Main loop: read keyboard input and send to QEMU
try:
    while True:
        line = sys.stdin.readline()
        if not line:
            break
        sock.sendall(line.encode())
except KeyboardInterrupt:
    print("\nDisconnected.")
finally:
    sock.close()
