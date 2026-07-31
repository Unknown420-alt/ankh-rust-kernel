# Test keyboard input via HMP monitor
$port = 4444
$proc = Start-Process -FilePath "C:\Program Files\qemu\qemu-system-x86_64.exe" `
    -ArgumentList @(
        "-cdrom", "E:\vmtest\kerneltest1\ankh_gp_fix.iso",
        "-m", "128",
        "-serial", "file:E:\vmtest\kerneltest1\test_serial.log",
        "-display", "none",
        "-no-reboot",
        "-monitor", "telnet:127.0.0.1:$port,server,nowait"
    ) -PassThru -NoNewWindow

Write-Host "QEMU started (PID: $($proc.Id)). Waiting 8s for boot..."
Start-Sleep -Seconds 8

# Read boot log
$bootLog = Get-Content "E:\vmtest\kerneltest1\test_serial.log" -ErrorAction SilentlyContinue
Write-Host "=== BOOT LOG (last 5 lines) ==="
$bootLog | Select-Object -Last 5

# Connect to HMP monitor
Write-Host "`n=== CONNECTING TO HMP MONITOR ==="
try {
    $tcp = New-Object System.Net.Sockets.TcpClient("127.0.0.1", $port)
    $stream = $tcp.GetStream()
    $reader = New-Object System.IO.StreamReader($stream)
    $writer = New-Object System.IO.StreamWriter($stream)
    $writer.AutoFlush = $true

    Start-Sleep -Milliseconds 500
    # Read QEMU banner
    $banner = $reader.ReadLine()
    Write-Host "Monitor: $banner"
    $banner2 = $reader.ReadLine()
    Write-Host "Monitor: $banner2"

    function Send-Key($key) {
        $cmd = "sendkey $key 50"
        $writer.WriteLine($cmd)
        Start-Sleep -Milliseconds 80
    }

    function Show-Serial {
        Start-Sleep -Milliseconds 500
        $log = Get-Content "E:\vmtest\kerneltest1\test_serial.log" -ErrorAction SilentlyContinue
        $log | Select-Object -Last 15
    }

    # === Test 1: type "help" ===
    Write-Host "`n=== TEST 1: 'help' ==="
    Send-Key "h"
    Send-Key "e"
    Send-Key "l"
    Send-Key "p"
    Send-Key "ret"
    Show-Serial

    # === Test 2: type "uptime" ===
    Write-Host "`n=== TEST 2: 'uptime' ==="
    Send-Key "u"
    Send-Key "p"
    Send-Key "t"
    Send-Key "i"
    Send-Key "m"
    Send-Key "e"
    Send-Key "ret"
    Show-Serial

    # === Test 3: type "version" ===
    Write-Host "`n=== TEST 3: 'version' ==="
    Send-Key "v"
    Send-Key "e"
    Send-Key "r"
    Send-Key "s"
    Send-Key "i"
    Send-Key "o"
    Send-Key "n"
    Send-Key "ret"
    Show-Serial

    # === Test 4: type "ps" ===
    Write-Host "`n=== TEST 4: 'ps' ==="
    Send-Key "p"
    Send-Key "s"
    Send-Key "ret"
    Show-Serial

    # === Test 5: type "mem" ===
    Write-Host "`n=== TEST 5: 'mem' ==="
    Send-Key "m"
    Send-Key "e"
    Send-Key "m"
    Send-Key "ret"
    Show-Serial

    $tcp.Close()
} catch {
    Write-Host "Monitor connection failed: $_"
}

Write-Host "`n=== CLEANUP ==="
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
Write-Host "Done."
