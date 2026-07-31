# ANKH Kernel QEMU Test with LLM Integration
# Tests the kernel with Ollama running on host

$QEMU = "C:\Program Files\qemu\qemu-system-x86_64.exe"
$KERNEL = "E:\vmtest\kerneltest1\target\x86_64-unknown-none\release\ankh"

Write-Host "============================================" -ForegroundColor Cyan
Write-Host "  ANKH Kernel QEMU Test - LLM Integration" -ForegroundColor Cyan
Write-Host "============================================" -ForegroundColor Cyan
Write-Host ""

# Check Ollama
Write-Host "Checking Ollama..." -ForegroundColor Yellow
$ollamaRunning = Get-Process ollama -ErrorAction SilentlyContinue
if ($ollamaRunning) {
    Write-Host "  Ollama is running (PID: $($ollamaRunning.Id))" -ForegroundColor Green
} else {
    Write-Host "  Starting Ollama..." -ForegroundColor Yellow
    Start-Process "C:\Users\HP\AppData\Local\Programs\Ollama\ollama.exe" -ArgumentList "serve" -WindowStyle Minimized
    Start-Sleep -Seconds 3
    Write-Host "  Ollama started" -ForegroundColor Green
}

# Check model
Write-Host "Checking models..." -ForegroundColor Yellow
$models = & "C:\Users\HP\AppData\Local\Programs\Ollama\ollama.exe" list 2>&1
Write-Host "  $models" -ForegroundColor Gray

Write-Host ""
Write-Host "Network Setup:" -ForegroundColor Yellow
Write-Host "  VM IP:     10.0.2.15 (SLIRP)" -ForegroundColor Gray
Write-Host "  Host IP:   10.0.2.2  (QEMU gateway)" -ForegroundColor Gray
Write-Host "  Ollama:    http://10.0.2.2:11434" -ForegroundColor Gray
Write-Host ""

Write-Host "Launching QEMU..." -ForegroundColor Yellow
Write-Host "  Kernel: $KERNEL" -ForegroundColor Gray
Write-Host "  Memory: 256MB" -ForegroundColor Gray
Write-Host "  Network: VirtIO with SLIRP" -ForegroundColor Gray
Write-Host ""

Write-Host "============================================" -ForegroundColor Cyan
Write-Host "  In the kernel shell, type:" -ForegroundColor Cyan
Write-Host "    ai                  # Open AI chat" -ForegroundColor White
Write-Host "    Then type a message and press Enter" -ForegroundColor White
Write-Host "============================================" -ForegroundColor Cyan
Write-Host ""

# Run QEMU
& "$QEMU" `
    -kernel "$KERNEL" `
    -m 256 `
    -serial stdio `
    -display none `
    -netdev user,id=net0,hostfwd=tcp::11434-:11434 `
    -device virtio-net-pci,netdev=net0 `
    -cpu max
