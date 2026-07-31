# Launch QEMU in background with SDL display + TCP serial
$proc = Start-Process -FilePath "C:\Program Files\QEMU\qemu-system-x86_64.exe" -ArgumentList "-kernel E:\vmtest\kerneltest1\ankh.bin -m 256 -display sdl -vga virtio -serial tcp::1234,server,nowait -monitor none -no-reboot -no-shutdown" -PassThru
Write-Host "QEMU started (PID: $($proc.Id)) - TUI in SDL window" -ForegroundColor Green

# Wait for kernel to boot
Start-Sleep -Seconds 8

# Connect via TCP
Write-Host "Connecting to serial on port 1234..." -ForegroundColor Cyan
$tcp = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 1234)
$stream = $tcp.GetStream()
$writer = New-Object System.IO.StreamWriter($stream)
$reader = New-Object System.IO.StreamReader($stream)
$writer.AutoFlush = $true
$stream.ReadTimeout = 100

Write-Host "Connected! Type commands below." -ForegroundColor Green
Write-Host "Type 'exit' to quit." -ForegroundColor Yellow
Write-Host ""

# Read boot output
Start-Sleep -Seconds 1
$buf = New-Object byte[] 8192
while ($stream.DataAvailable) {
    $n = $reader.Read($buf, 0, 8192)
    if ($n -gt 0) {
        Write-Host -NoNewline ([System.Text.Encoding]::ASCII.GetString($buf, 0, $n))
    }
}

# Main loop
while ($true) {
    # Read output (non-blocking)
    try {
        while ($stream.DataAvailable) {
            $n = $reader.Read($buf, 0, 8192)
            if ($n -gt 0) {
                Write-Host -NoNewline ([System.Text.Encoding]::ASCII.GetString($buf, 0, $n))
            }
        }
    } catch {}

    # Send input
    $cmd = Read-Host
    if ($cmd -eq "exit") { break }
    if ($cmd) {
        try {
            $writer.Write($cmd + "`n")
        } catch {
            Write-Host "Send error: $_" -ForegroundColor Red
            break
        }
    }
    Start-Sleep -Milliseconds 100
}

# Cleanup
try { $writer.Close() } catch {}
try { $reader.Close() } catch {}
try { $stream.Close() } catch {}
try { $tcp.Close() } catch {}
Write-Host "Disconnected." -ForegroundColor Yellow
