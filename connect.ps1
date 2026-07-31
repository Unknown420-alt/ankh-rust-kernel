# ANKH Kernel TCP Serial Connector - Robust Version
# Run this in a SEPARATE PowerShell window

param(
    [int]$Port = 1234,
    [string]$ServerHost = "127.0.0.1"
)

Write-Host "Connecting to ANKH kernel on ${ServerHost}:${Port}..." -ForegroundColor Cyan

$tcp = $null
$stream = $null
$reader = $null
$writer = $null

try {
    $tcp = New-Object System.Net.Sockets.TcpClient($ServerHost, $Port)
    $stream = $tcp.GetStream()
    $reader = New-Object System.IO.StreamReader($stream)
    $writer = New-Object System.IO.StreamWriter($stream)
    $stream.ReadTimeout = 200
    $stream.WriteTimeout = 200

    Write-Host "Connected! Type commands and press Enter." -ForegroundColor Green
    Write-Host "Type 'exit' to disconnect." -ForegroundColor Yellow
    Write-Host ""

    # Read any boot output
    Start-Sleep -Seconds 2
    while ($stream.DataAvailable) {
        $buf = New-Object byte[] 4096
        $n = $reader.Read($buf, 0, 4096)
        if ($n -gt 0) {
            Write-Host -NoNewline ([System.Text.Encoding]::ASCII.GetString($buf, 0, $n))
        }
    }

    # Interactive loop
    while ($tcp.Connected) {
        # Read any available output (non-blocking)
        try {
            while ($stream.DataAvailable) {
                $buf = New-Object byte[] 4096
                $n = $reader.Read($buf, 0, 4096)
                if ($n -gt 0) {
                    Write-Host -NoNewline ([System.Text.Encoding]::ASCII.GetString($buf, 0, $n))
                }
            }
        } catch {
            # Ignore read errors
        }

        # Send input
        try {
            $cmd = Read-Host
            if ($cmd -eq "exit") { break }
            if ($cmd) {
                $writer.Write($cmd + "`n")
                $writer.Flush()
                Start-Sleep -Milliseconds 300
            }
        } catch {
            Write-Host "Input error: $_" -ForegroundColor Red
            break
        }
    }
} catch {
    Write-Host "Connection error: $_" -ForegroundColor Red
} finally {
    if ($writer) { $writer.Close() }
    if ($reader) { $reader.Close() }
    if ($stream) { $stream.Close() }
    if ($tcp) { $tcp.Close() }
    Write-Host "Disconnected." -ForegroundColor Yellow
}
