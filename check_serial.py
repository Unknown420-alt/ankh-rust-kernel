import sys

data = open(r'D:\kerneltest1\grub_serial.log', 'rb').read()
print(f"Total: {len(data)} bytes")

# Find last ESC[2J (1B 5B 32 4A)
last_clear = -1
for i in range(len(data)-3, -1, -1):
    if data[i:i+4] == b'\x1b[2J':
        last_clear = i
        break

print(f"Last ESC[2J at: {last_clear}")

if last_clear >= 0:
    after = data[last_clear+4:]
    print(f"After clear: {len(after)} bytes")
    if after:
        printable = ''.join(chr(b) if 32 <= b < 127 else f'[{b:02X}]' for b in after[:500])
        print(f"Content: {printable}")
else:
    print("No ESC[2J found")
    # Show last 200 bytes
    tail = data[-200:]
    printable = ''.join(chr(b) if 32 <= b < 127 else f'[{b:02X}]' for b in tail)
    print(f"Tail: {printable}")
