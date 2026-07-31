import sys
with open('E:/vmtest/kerneltest1/src/arch/context.rs', 'r', encoding='utf-8') as f:
    content = f.read()

old = '        // Load user data segments (NOT SS \u2014 iretq handles that)\n        "mov ax, 0x23",'
new = '        // Set argc=0 (RDI) and argv=NULL (RSI) for C ABI\n        "xor edi, edi",\n        "xor esi, esi",\n\n        // Load user data segments (NOT SS \u2014 iretq handles that)\n        "mov ax, 0x23",'

count = content.count(old)
sys.stdout.write(f'Found {count} occurrences\n')

if count > 0:
    content = content.replace(old, new, 1)
    with open('E:/vmtest/kerneltest1/src/arch/context.rs', 'w', encoding='utf-8') as f:
        f.write(content)
    sys.stdout.write('H10 applied: argc=0, argv=NULL\n')
else:
    sys.stdout.write('ERROR: pattern not found\n')
    idx = content.find('user data')
    if idx >= 0:
        sys.stdout.write(f'Context around "user data": {repr(content[idx:idx+160])}\n')
