"""Interactive shell for ANKH kernel via QEMU named pipe serial."""
import sys, os, threading, time

PIPE_NAME = r"\\.\pipe\ankh"

def reader(pipe_handle):
    """Read from pipe and print to stdout."""
    while True:
        try:
            data = os.read(pipe_handle, 4096)
            if not data:
                break
            sys.stdout.buffer.write(data)
            sys.stdout.flush()
        except:
            break

print(f"Connecting to ANKH kernel via {PIPE_NAME}...")
try:
    # Open the named pipe for bidirectional communication
    # QEMU creates this pipe with -serial pipe:ankh
    pipe_handle = os.open(PIPE_NAME, os.O_RDWR | os.O_BINARY)
    print("Connected! Type commands at the prompt.\n")
except Exception as e:
    print(f"Connection failed: {e}")
    print("Make sure QEMU is running with: -serial pipe:ankh")
    sys.exit(1)

# Start reader thread
t = threading.Thread(target=reader, args=(pipe_handle,), daemon=True)
t.start()

# Main loop: read keyboard input and send to pipe
try:
    while True:
        line = sys.stdin.readline()
        if not line:
            break
        os.write(pipe_handle, line.encode())
except KeyboardInterrupt:
    print("\nDisconnected.")
finally:
    os.close(pipe_handle)
