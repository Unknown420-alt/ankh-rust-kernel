with open(r"E:\kerneltest1\qemu_debug.log", "r", errors="replace") as f:
    content = f.read()

# Find first exception
idx = content.find("check_exception")
if idx >= 0:
    # Get 500 chars before first exception
    start = max(0, idx - 1000)
    snippet = content[start:idx + 200]
    print("=== CONTEXT AROUND FIRST EXCEPTION ===")
    print(snippet)
