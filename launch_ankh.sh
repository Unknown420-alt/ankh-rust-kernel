#!/bin/bash
echo 'Launching ANKH kernel with serial stdio...'
echo 'Type commands at the / $ prompt'
echo 'Press Ctrl+A then X to quit QEMU'
echo ''
qemu-system-x86_64 -kernel /mnt/d/kerneltest1/ankh.bin -m 128 -serial stdio -no-reboot -display none
