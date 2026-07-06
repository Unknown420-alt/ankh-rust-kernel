# Parse and dump ELF program headers
param([string]$Path = "target/x86_64-unknown-none/release/ankh")

$bytes = [System.IO.File]::ReadAllBytes((Resolve-Path $Path).Path)

Write-Host "=== ELF Header ==="
Write-Host "Magic: $($bytes[0..3] -join ' ')"
$entry = [System.BitConverter]::ToUInt64($bytes, 0x18)
Write-Host "Entry: 0x$($entry.ToString('x'))"
$phoff = [System.BitConverter]::ToUInt64($bytes, 0x20)
Write-Host "Phoff: 0x$($phoff.ToString('x'))"
$phentsize = [System.BitConverter]::ToUInt16($bytes, 0x36)
Write-Host "phentsize: $phentsize"
$phnum = [System.BitConverter]::ToUInt16($bytes, 0x38)
Write-Host "phnum: $phnum"

Write-Host ""
Write-Host "=== Program Headers ==="
for ($i = 0; $i -lt $phnum; $i++) {
    $ph_start = $phoff + ($i * $phentsize)
    $p_type_val = [System.BitConverter]::ToUInt32($bytes, $ph_start)
    $p_type_name = switch ($p_type_val) { 1 { "PT_LOAD" } 4 { "PT_NOTE" } default { "type=$p_type_val" } }
    $p_flags = [System.BitConverter]::ToUInt32($bytes, $ph_start + 4)
    $p_offset = [System.BitConverter]::ToUInt64($bytes, $ph_start + 8)
    $p_vaddr = [System.BitConverter]::ToUInt64($bytes, $ph_start + 16)
    $p_paddr = [System.BitConverter]::ToUInt64($bytes, $ph_start + 24)
    $p_filesz = [System.BitConverter]::ToUInt64($bytes, $ph_start + 32)
    $p_memsz = [System.BitConverter]::ToUInt64($bytes, $ph_start + 40)
    
    Write-Host ("PH $i : $p_type_name flags=$p_flags " + 
        "offset=0x$($p_offset.ToString('x')) " +
        "vaddr=0x$($p_vaddr.ToString('x')) " +
        "paddr=0x$($p_paddr.ToString('x')) " +
        "filesz=0x$($p_filesz.ToString('x')) " +
        "memsz=0x$($p_memsz.ToString('x'))")
}

Write-Host ""
Write-Host "=== Raw bytes at offset 0x80 (32 bytes) ==="
for ($j = 0; $j -lt 4; $j++) {
    $off = 0x80 + $j*8
    $vals = for ($k = 0; $k -lt 8; $k++) {
        if ($off + $k -lt $bytes.Length) { ("0x{0:x2}" -f $bytes[$off+$k]) } else { "??" }
    }
    Write-Host "  $($vals -join ' ')"
}

Write-Host ""
Write-Host "=== Raw bytes at offset 0xb0 (48 bytes) ==="
for ($j = 0; $j -lt 6; $j++) {
    $off = 0xb0 + $j*8
    $vals = for ($k = 0; $k -lt 8; $k++) {
        if ($off + $k -lt $bytes.Length) { ("0x{0:x2}" -f $bytes[$off+$k]) } else { "??" }
    }
    Write-Host "  $($vals -join ' ')"
}
