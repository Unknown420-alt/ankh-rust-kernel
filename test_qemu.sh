#!/bin/bash
# QEMU test script for ANKH kernel

cd "E:/kerneltest1"

# Run QEMU and capture output
"C:/Program Files/qemu/qemu-system-x86_64.exe" \
  -drive file=ankh_boot.img,format=raw \
  -m 128 \
  -display none \
  -serial file:qemu_output.txt \
  -no-reboot \
  -monitor none \
  2>&1 &

QEMU_PID=$!
sleep 5
kill -9 $QEMU_PID 2>/dev/null

# Show output
echo "=== QEMU Output ==="
cat qemu_output.txt 2>/dev/null || echo "No output file created"
echo "=== End ==="
