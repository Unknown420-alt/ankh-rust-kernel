import re

trace = open(r'D:\kerneltest1\qemu_trace.log', 'r', errors='replace').read()
print(f'Trace size: {len(trace)} chars')

# Search for 0x100000-0x100050 range (our entry area)
matches = [(m.start(), m.group()) for m in re.finditer(r'0x1000[0-4][0-9a-f]:', trace)]
print(f'Found {len(matches)} instructions near 0x100000-0x10004f')
for offset, match in matches[:30]:
    line_start = trace.rfind('\n', 0, offset) + 1
    line_end = trace.find('\n', offset)
    if line_end == -1: line_end = len(trace)
    print(f'  {trace[line_start:line_end][:150]}')

# Also search for 0x1096c0 (_start64 area)
matches64 = [(m.start(), m.group()) for m in re.finditer(r'0x1096[c-f][0-9a-f]:', trace)]
print(f'\nFound {len(matches64)} instructions near _start64 (0x1096c0)')
for offset, match in matches64[:20]:
    line_start = trace.rfind('\n', 0, offset) + 1
    line_end = trace.find('\n', offset)
    if line_end == -1: line_end = len(trace)
    print(f'  {trace[line_start:line_end][:150]}')

# Search for exceptions, faults, triple faults
for pattern in ['Exception', 'triple', 'fault', 'TRIPLE', 'Resetting', 'cpu_reset']:
    matches2 = [(m.start(), m.group()) for m in re.finditer(pattern, trace, re.IGNORECASE)]
    if matches2:
        print(f'\nFound {len(matches2)} matches for "{pattern}"')
        for offset, match in matches2[:5]:
            line_start = trace.rfind('\n', 0, offset) + 1
            line_end = trace.find('\n', offset)
            if line_end == -1: line_end = len(trace)
            print(f'  {trace[line_start:line_end][:150]}')

# Show last 2000 chars of trace
print(f'\n=== LAST 2000 chars of trace ===')
print(trace[-2000:])
