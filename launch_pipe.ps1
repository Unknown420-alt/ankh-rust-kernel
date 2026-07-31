# Launch QEMU with named pipe serial
$proc = Start-Process -FilePath "C:\Program Files\QEMU\qemu-system-x86_64.exe" -ArgumentList "-kernel E:\vmtest\kerneltest1\ankh.bin -m 256 -display sdl -vga virtio -serial pipe:ankh_serial -monitor none -no-reboot -no-shutdown" -PassThru
Write-Host "QEMU started (PID: $($proc.Id))" -ForegroundColor Green
Start-Sleep -Seconds 6

# Connect to named pipe
Write-Host "Connecting to named pipe \\.\pipe\ankh_serial..." -ForegroundColor Cyan
$pipe = New-Object System.IO.Pipes.NamedPipeClientStream(".", "ankh_serial", [System.IO.Pipes.PipeDirection]::InOut)
$pipe.Connect(5000)
$reader = New-Object System.IO.StreamReader($pipe)
$writer = New-Object System.IO.StreamWriter($pipe)
$writer.AutoFlush = $true
$pipe.ReadTimeout = 100

Write-Host "Connected! TUI in SDL window. Type commands here." -ForegroundColor Green
Write-Host ""

Start-Sleep -Seconds 1
$buf = New-Object byte[] 8192
while ($pipe.IsConnected -and $pipe.DataAvailable) {
    $n = $reader.Read($buf, 0, 8192)
    if ($n -gt 0) { Write-Host -NoNewline ([System.Text.Encoding]::ASCII.GetString($buf, 0, $n)) }
}

while ($pipe.IsConnected) {
    try { while ($pipe.DataAvailable) { $n = $reader.Read($buf, 0, 8192); if ($n -gt 0) { Write-Host -NoNewline ([System.Text.Encoding]::ASCII.GetString($buf, 0, $n)) } } } catch {}
    $cmd = Read-Host
    if ($cmd -eq "exit") { break }
    if ($cmd) { try { $writer.Write($cmd + "`n") } catch { break } }
    Start-Sleep -Milliseconds 100
}

$writer.Close(); $reader.Close(); $pipe.Close()
Write-Host "Done." -ForegroundColor Yellow
