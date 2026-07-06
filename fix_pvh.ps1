# PVH Verify Script — verifies the kernel ELF has a correct PVH note
# The linker now resolves xen_start32 at link time, so no patching needed.

param(
    [string]$KernelPath = "target/x86_64-unknown-none/release/ankh"
)

$KernelPath = (Resolve-Path $KernelPath).Path
Write-Host "[PVH] Verifying kernel at: $KernelPath"

$bytes = [System.IO.File]::ReadAllBytes($KernelPath)
if ($bytes.Length -lt 64) { Write-Host "[PVH] ERROR: File too small"; exit 1 }

# Read ELF header
$entry = [System.BitConverter]::ToUInt64($bytes, 0x18)
$phoff = [System.BitConverter]::ToUInt64($bytes, 0x20)
$phentsize = [System.BitConverter]::ToUInt16($bytes, 0x36)
$phnum = [System.BitConverter]::ToUInt16($bytes, 0x38)

Write-Host "[PVH] ELF entry: 0x$($entry.ToString('x'))"
Write-Host "[PVH] Program headers at 0x$($phoff.ToString('x')) count=$phnum"

# Find PVH note and PT_NOTE
$pvh_found = $false
$note_offset = -1

for ($i = 0; $i -lt $bytes.Length - 36; $i++) {
    if ($bytes[$i] -eq 5 -and $bytes[$i+4] -eq 16 -and $bytes[$i+8] -eq 0 -and $bytes[$i+9] -eq 2) {
        $name = [System.Text.Encoding]::ASCII.GetString($bytes[($i+12)..($i+19)])
        if ($name -like "Linux*") {
            $note_offset = $i
            $pvh_found = $true
            break
        }
    }
}

if (-not $pvh_found) {
    Write-Host "[PVH] ERROR: No PVH note found!"
    exit 1
}

$desc_entry = [System.BitConverter]::ToUInt64($bytes, $note_offset + 20)
Write-Host "[PVH] PVH note at file offset 0x$($note_offset.ToString('x'))"
Write-Host "[PVH] PVH entry: 0x$($desc_entry.ToString('x')) (ELF entry: 0x$($entry.ToString('x')))"

if ($desc_entry -ne $entry) {
    Write-Host "[PVH] WARNING: PVH entry (0x$($desc_entry.ToString('x'))) differs from ELF entry (0x$($entry.ToString('x')))"
    Write-Host "[PVH] This is normal if xen_start32 != kernel_main."
}

# Check PT_NOTE program header
$pvh_segments = @()
for ($i = 0; $i -lt $phnum; $i++) {
    $ph_start = $phoff + ($i * $phentsize)
    $p_type = [System.BitConverter]::ToUInt32($bytes, $ph_start)
    $p_offset = [System.BitConverter]::ToUInt64($bytes, $ph_start + 8)
    $p_vaddr = [System.BitConverter]::ToUInt64($bytes, $ph_start + 16)
    $p_filesz = [System.BitConverter]::ToUInt64($bytes, $ph_start + 32)
    
    if ($p_type -eq 4) {  # PT_NOTE
        Write-Host "[PVH] PT_NOTE: offset=0x$($p_offset.ToString('x')) vaddr=0x$($p_vaddr.ToString('x')) filesz=0x$($p_filesz.ToString('x'))"
        if ($p_offset -eq $note_offset) {
            Write-Host "[PVH]   -> Note data found at PT_NOTE p_offset ✓"
        } else {
            Write-Host "[PVH]   -> WARNING: Note at 0x$($note_offset.ToString('x')) but PT_NOTE points to 0x$($p_offset.ToString('x'))"
        }
    }
    
    if ($p_type -eq 1) {  # PT_LOAD
        Write-Host "[PVH] PT_LOAD: offset=0x$($p_offset.ToString('x')) vaddr=0x$($p_vaddr.ToString('x')) filesz=0x$($p_filesz.ToString('x'))"
        if ($note_offset -ge $p_offset -and $note_offset -lt ($p_offset + $p_filesz)) {
            Write-Host "[PVH]   -> Note IS within PT_LOAD range ✓"
        } else {
            Write-Host "[PVH]   -> ERROR: Note at 0x$($note_offset.ToString('x')) is OUTSIDE PT_LOAD (0x$($p_offset.ToString('x'))-0x$(($p_offset+$p_filesz).ToString('x')))"
        }
    }
}

Write-Host "[PVH] Verification complete!"
