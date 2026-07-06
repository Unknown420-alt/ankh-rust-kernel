import re

trace = open(r'D:\kerneltest1\qemu_trace.log', 'r', errors='replace').read()

# Search for our kernel range 0x00100000-0x00100fff
matches = list(re.finditer(r'0x00100[0-9a-f]{3}:', trace))
print(f'Found {len(matches)} instructions in 0x00100000-0x00100fff')

seen_addrs = set()
for m in matches:
    addr_text = m.group()
    addr = int(addr_text.rstrip(':'), 16)
    if addr not in seen_addrs:
        seen_addrs.add(addr)
        line_start = trace.rfind('\n', 0, m.start()) + 1
        line_end = trace.find('\n', m.start())
        if line_end == -1: line_end = len(trace)
        line = trace[line_start:line_end]
        # Only show our code area
        if 0x100000 <= addr <= 0x100200:
            print(f'  {line[:150]}')

# Search for our _start64 area
matches64 = list(re.finditer(r'0x001096[c-f][0-9a-f]:', trace))
print(f'\nFound {len(matches64)} instructions near _start64 (0x1096c0)')
for m in matches64[:20]:
    addr_text = m.group()
    line_start = trace.rfind('\n', 0, m.start()) + 1
    line_end = trace.find('\n', m.start())
    if line_end == -1: line_end = len(trace)
    print(f'  {trace[line_start:line_end][:150]}')

# Find what happens AFTER 0x001000f8 (our ds reload) 
print('\n=== What happens after ds reload at 0x001000f8 ===')
idx = trace.find('0x001000f8:')
if idx >= 0:
    # Find next IN: block after this
    next_in = trace.find('\nIN:', idx + 50)
    if next_in >= 0:
        end = trace.find('\nIN:', next_in + 10)
        if end == -1: end = next_in + 500
        print(trace[next_in:end][:500])

# Also search for the LAST instruction in our range
if matches:
    last_match = matches[-1]
    addr = int(last_match.group().rstrip(':'), 16)
    line_start = trace.rfind('\n', 0, last_match.start()) + 1
    line_end = trace.find('\n', last_match.start())
    print(f'\nLast instruction in our range: {trace[line_start:line_end][:150]}')
    
    # Show what follows
    next_in = trace.find('\nIN:', last_match.end())
    if next_in >= 0:
        end = trace.find('\nIN:', next_in + 10)
        if end == -1: end = next_in + 500
        print(f'After it: {trace[next_in:end][:500]}')
