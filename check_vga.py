with open('E:/vmtest/kerneltest1/qemu_fb.ppm', 'rb') as f:
    f.readline()  # P6
    w, h = map(int, f.readline().split())  # 720 400
    f.readline()  # 255
    data = f.read()

print(f'Image: {w}x{h}')
rows_total = h // 16  # each VGA char row = 16 pixels

# Build a grid of 80x25 sampling first pixel of each char cell
chars_read = 0
for row in range(min(25, rows_total)):
    line = ''
    for col in range(min(80, w // 9)):
        # Center of char cell
        px = col * 9 + 4
        py = row * 16 + 8
        offset = (py * w + px) * 3
        if offset + 2 < len(data):
            r, g, b = data[offset], data[offset+1], data[offset+2]
            if r == 0 and g == 0 and b == 0:
                ch = '.'
            elif r == 255 and g == 255 and b == 255:
                ch = '#'
            elif r > 200 and g > 200 and b > 200:
                ch = '+'
            elif r > 100 and g > 100 and b > 100:
                ch = '*'
            else:
                ch = '?'
            line += ch
            chars_read += 1
    if line.strip('.'):
        print(f'Row {row:2d}: {line}')

print(f'\nTotal char cells checked: {chars_read}')
print(f'Non-empty rows shown above')
