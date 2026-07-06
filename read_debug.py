with open(r"E:\kerneltest1\qemu_debug.log", "r", errors="replace") as f:
    lines = f.readlines()

print(f"Total lines: {len(lines)}")
print(f"\n=== FIRST 80 LINES ===")
for line in lines[:80]:
    print(line.rstrip())

print(f"\n=== LINES WITH 'exception' (first 20) ===")
count = 0
for line in lines:
    if "exception" in line.lower() or "triple" in line.lower():
        print(line.rstrip())
        count += 1
        if count >= 20:
            break
