Start-Sleep -Seconds 28
$tcp = New-Object System.Net.Sockets.TcpClient
$tcp.Connect('127.0.0.1', 4444)
$ns = $tcp.GetStream()
Start-Sleep -Seconds 2
$buf = New-Object byte[] 16384
$got = ""
while ($ns.DataAvailable) {
    $n = $ns.Read($buf, 0, 16384)
    $got += [System.Text.Encoding]::ASCII.GetString($buf, 0, $n)
}
Write-Output "Received $($got.Length) bytes"
$i = $got.IndexOf('Running!')
if ($i -ge 0) { Write-Output $got.Substring($i) } else { Write-Output "Last 300: $($got.Substring([Math]::Max(0, $got.Length - 300)))" }
$cmd = [System.Text.Encoding]::ASCII.GetBytes("help`n")
$ns.Write($cmd, 0, $cmd.Length)
Start-Sleep -Seconds 3
$resp = ""
while ($ns.DataAvailable) {
    $n = $ns.Read($buf, 0, 16384)
    $resp += [System.Text.Encoding]::ASCII.GetString($buf, 0, $n)
}
Write-Output "=== RESPONSE ==="
Write-Output $resp
$tcp.Close()
