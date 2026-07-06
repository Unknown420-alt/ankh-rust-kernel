Start-Sleep -Seconds 25
$tcp = New-Object System.Net.Sockets.TcpClient
$tcp.Connect('127.0.0.1', 4444)
$stream = $tcp.GetStream()
$stream.ReadTimeout = 3000
Start-Sleep -Seconds 2
$buf = New-Object byte[] 8192
$output = ""
if ($stream.DataAvailable) {
    $n = $stream.Read($buf, 0, 8192)
    $output = [System.Text.Encoding]::ASCII.GetString($buf, 0, $n)
}
Write-Output "=== Before ==="
Write-Output $output
$cmd = [System.Text.Encoding]::ASCII.GetBytes("help`n")
$stream.Write($cmd, 0, $cmd.Length)
Start-Sleep -Seconds 3
$output2 = ""
if ($stream.DataAvailable) {
    $n = $stream.Read($buf, 0, 8192)
    $output2 = [System.Text.Encoding]::ASCII.GetString($buf, 0, $n)
}
Write-Output ""
Write-Output "=== After help ==="
Write-Output $output2
$tcp.Close()
