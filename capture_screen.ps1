# ANKH Kernel Screen Capture & Test Script
# Uses raw TCP to QEMU HMP monitor (no blocking ReadToEnd)

$hostName = "127.0.0.1"
$port = 4444
$dir = "E:\vmtest\kerneltest1"

function Send-QemuCmd {
    param([string]$cmd, [int]$waitMs = 2000)
    try {
        $sock = New-Object System.Net.Sockets.TcpClient
        $sock.ConnectAsync($hostName, $port).Wait(3000) | Out-Null
        if (-not $sock.Connected) { return $null }
        $stream = $sock.GetStream()
        $writer = New-Object System.IO.StreamWriter($stream)
        $writer.AutoFlush = $true
        Start-Sleep -Milliseconds 100
        $writer.WriteLine($cmd)
        $writer.Flush()
        Start-Sleep -Milliseconds $waitMs
        # Read available bytes (non-blocking)
        $buf = New-Object byte[] 4096
        $all = [byte[]]@()
        while ($stream.DataAvailable) {
            $n = $stream.Read($buf, 0, $buf.Length)
            if ($n -gt 0) { $all = $all + $buf[0..($n-1)] }
        }
        $sock.Close()
        if ($all.Length -gt 0) { return [System.Text.Encoding]::ASCII.GetString($all) }
        return ""
    } catch { return "ERR: $_" }
}

Write-Host "=== ANKH Kernel Capture & Test ===" -ForegroundColor Cyan

# 1. VGA memsave
Write-Host "`n[1/5] VGA buffer..." -NoNewline
Send-QemuCmd "memsave 0xB8000 4000 $dir\vga_buf.bin" 2000 | Out-Null
if (Test-Path "$dir\vga_buf.bin") { Write-Host " OK ($((Get-Item "$dir\vga_buf.bin").Length) bytes)" -ForegroundColor Green }
else { Write-Host " FAIL" -ForegroundColor Red }

# 2. Screenshot
Write-Host "[2/5] Screenshot..." -NoNewline
Send-QemuCmd "screendump $dir\ankh_screen.ppm" 2000 | Out-Null
if (Test-Path "$dir\ankh_screen.ppm") { Write-Host " OK ($((Get-Item "$dir\ankh_screen.ppm").Length) bytes)" -ForegroundColor Green }
else { Write-Host " FAIL" -ForegroundColor Red }

# 3. Send 'help' then 'mem'
Write-Host "[3/5] Test keyboard (help command)..." -ForegroundColor Yellow
Send-QemuCmd "sendkey h" 200 | Out-Null
Send-QemuCmd "sendkey e" 200 | Out-Null
Send-QemuCmd "sendkey l" 200 | Out-Null
Send-QemuCmd "sendkey p" 200 | Out-Null
Send-QemuCmd "sendkey ret" 500 | Out-Null
Start-Sleep -Seconds 1
Send-QemuCmd "screendump $dir\cmd_help.ppm" 2000 | Out-Null
if (Test-Path "$dir\cmd_help.ppm") { Write-Host "  help screen: OK ($((Get-Item "$dir\cmd_help.ppm").Length) bytes)" -ForegroundColor Green }

Write-Host "[4/5] Test mem command..." -ForegroundColor Yellow
Send-QemuCmd "sendkey m" 200 | Out-Null
Send-QemuCmd "sendkey e" 200 | Out-Null
Send-QemuCmd "sendkey m" 200 | Out-Null
Send-QemuCmd "sendkey ret" 500 | Out-Null
Start-Sleep -Seconds 1
Send-QemuCmd "screendump $dir\cmd_mem.ppm" 2000 | Out-Null
if (Test-Path "$dir\cmd_mem.ppm") { Write-Host "  mem screen: OK ($((Get-Item "$dir\cmd_mem.ppm").Length) bytes)" -ForegroundColor Green }

# 5. Serial log
Write-Host "[5/5] Serial log tail..." -ForegroundColor Yellow
if (Test-Path "$dir\serial.txt") {
    Get-Content "$dir\serial.txt" -Tail 30 | ForEach-Object { Write-Host "  $_" }
}

# 6. VGA buffer decode
Write-Host "`n[6] VGA text buffer contents:" -ForegroundColor Yellow
if (Test-Path "$dir\vga_buf.bin") {
    $buf = [System.IO.File]::ReadAllBytes("$dir\vga_buf.bin")
    if ($buf.Length -ge 4000) {
        for ($r = 0; $r -lt 25; $r++) {
            $line = ""
            for ($c = 0; $c -lt 80; $c++) {
                $idx = ($r * 80 + $c) * 2
                $ch = $buf[$idx]
                if ($ch -eq 0) { $ch = 32 }
                $line += [char]$ch
            }
            if ($line.Trim()) { Write-Host "  Row $r : $line" }
        }
    }
}

# 7. Files generated
Write-Host "`n=== Files ===" -ForegroundColor Cyan
Get-ChildItem "$dir\ankh_screen.ppm", "$dir\cmd_help.ppm", "$dir\cmd_mem.ppm", "$dir\vga_buf.bin" -ErrorAction SilentlyContinue | ForEach-Object {
    Write-Host "  $($_.Name) - $($_.Length) bytes" -ForegroundColor Gray
}
Write-Host "`nDone!" -ForegroundColor Green
