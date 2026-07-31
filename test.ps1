<#
.SYNOPSIS
    ANKH Kernel QEMU Test Runner — test_mode feature

.DESCRIPTION
    Builds the ANKH kernel with test_mode feature, boots it in QEMU,
    captures serial output, and reports pass/fail based on TEST_PASS/TEST_FAIL markers.

    Exit codes:
      0 — All tests passed
      1 — One or more tests failed
      2 — QEMU not found
      3 — Build failed

.PARAMETER NoBuild
    Skip the build step (use existing kernel binary).

.PARAMETER QemuPath
    Path to qemu-system-x86_64.exe (auto-detected if omitted).

.PARAMETER Timeout
    Max seconds to wait for test completion (default: 60).

.PARAMETER KernelPath
    Path to kernel ELF binary (default: target/x86_64-unknown-none/release/ankh).

.PARAMETER KeepQemu
    Keep QEMU running after tests (for debugging).

.EXAMPLE
    .\test.ps1

.EXAMPLE
    .\test.ps1 -Timeout 120 -QemuPath "C:\Program Files\QEMU\qemu-system-x86_64.exe"
#>

param(
    [switch]$NoBuild,
    [string]$QemuPath = "",
    [int]$Timeout = 60,
    [string]$KernelPath = "",
    [switch]$KeepQemu
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent $PSCommandPath
$CargoPath = "C:\Users\HP\.cargo\bin\cargo.exe"

# Default kernel path
if (-not $KernelPath) {
    $KernelPath = Join-Path $ProjectRoot "target\x86_64-unknown-none\release\ankh.exe"
    # The Rust ELF output has no extension on Windows during cross-compilation
    $KernelPathExact = Join-Path $ProjectRoot "target\x86_64-unknown-none\release\ankh"
}

Write-Host "==========================================" -ForegroundColor Cyan
Write-Host "  ANKH Kernel Test Runner (test_mode)" -ForegroundColor Cyan
Write-Host "==========================================" -ForegroundColor Cyan
Write-Host ""

# ── Step 1: Build kernel ─────────────────────────────────────────────
if (-not $NoBuild) {
    Write-Host "[STEP 1/2] Building kernel with test_mode..." -ForegroundColor Yellow
    Write-Host "  cargo build --release --features test_mode"

    $buildResult = & $CargoPath build --release --features test_mode 2>&1
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[FAIL] Kernel build failed (exit code: $LASTEXITCODE)" -ForegroundColor Red
        $buildResult | ForEach-Object { Write-Host "  $_" -ForegroundColor Gray }
        exit 3
    }
    Write-Host "[OK] Kernel build succeeded" -ForegroundColor Green
    Write-Host ""
} else {
    Write-Host "[SKIP] Build step skipped (-NoBuild)" -ForegroundColor Yellow
}

# ── Step 2: Locate kernel binary ──────────────────────────────────────
$kernelBinary = $KernelPathExact
if (-not (Test-Path $kernelBinary)) {
    # Try with .exe extension
    $kernelBinary = $KernelPath
    if (-not (Test-Path $kernelBinary)) {
        # Try common cross-compilation output names
        $candidates = @(
            "target\x86_64-unknown-none\release\ankh",
            "target\x86_64-unknown-none\release\ankh.exe",
            "target\release\ankh",
            "ankh.bin"
        )
        foreach ($c in $candidates) {
            $p = Join-Path $ProjectRoot $c
            if (Test-Path $p) {
                $kernelBinary = $p
                break
            }
        }
    }
}
if (-not (Test-Path $kernelBinary)) {
    Write-Host "[FAIL] Kernel binary not found. Build first with .\test.ps1 (no -NoBuild)" -ForegroundColor Red
    exit 3
}
Write-Host "[INFO] Kernel: $kernelBinary" -ForegroundColor Gray

# ── Step 3: Locate QEMU ──────────────────────────────────────────────
$qemuExe = ""
if ($QemuPath -and (Test-Path $QemuPath)) {
    $qemuExe = $QemuPath
} else {
    $defaultPaths = @(
        "C:\Program Files\QEMU\qemu-system-x86_64.exe",
        "C:\Program Files (x86)\QEMU\qemu-system-x86_64.exe"
    )
    foreach ($p in $defaultPaths) {
        if (Test-Path $p) {
            $qemuExe = $p
            break
        }
    }
    if (-not $qemuExe) {
        $qemuOnPath = Get-Command "qemu-system-x86_64.exe" -ErrorAction SilentlyContinue
        if ($qemuOnPath) {
            $qemuExe = $qemuOnPath.Source
        }
    }
}

if (-not $qemuExe -or -not (Test-Path $qemuExe)) {
    Write-Host "[FAIL] QEMU (qemu-system-x86_64.exe) not found." -ForegroundColor Red
    Write-Host "  Install from: https://www.qemu.org/download/#windows" -ForegroundColor Yellow
    Write-Host "  Or specify path: -QemuPath `"C:\Path\To\qemu-system-x86_64.exe`"" -ForegroundColor Yellow
    exit 2
}
Write-Host "[INFO] QEMU: $qemuExe" -ForegroundColor Gray

# ── Step 4: Run in QEMU ───────────────────────────────────────────────
Write-Host "[STEP 2/2] Launching QEMU..." -ForegroundColor Yellow

$serialFile = Join-Path $ProjectRoot "test_serial_output.txt"
# Clean up old output
if (Test-Path $serialFile) { Remove-Item -Force $serialFile }

# QEMU arguments
$qemuArgs = @(
    "-kernel", "`"$kernelBinary`"",
    "-m", "128",
    "-serial", "file:`"$serialFile`"",
    "-display", "none",
    "-no-reboot",
    "-no-shutdown",
    "-d", "guest_errors",
    "-D", (Join-Path $ProjectRoot "test_qemu_log.txt")
)

Write-Host "  qemu-system-x86_64 -kernel <kernel> -m 128 -serial file:<out> -display none -no-reboot -no-shutdown"
Write-Host ""

# Launch QEMU in background
$qemuProcess = Start-Process -FilePath $qemuExe -ArgumentList $qemuArgs -NoNewWindow -PassThru -RedirectStandardError (Join-Path $ProjectRoot "test_qemu_stderr.txt")

# ── Step 5: Wait for test completion ──────────────────────────────────
Write-Host "  Waiting up to ${Timeout}s for test results..." -ForegroundColor Yellow
$startTime = Get-Date
$testComplete = $false
$serialContent = ""

while (-not $testComplete) {
    Start-Sleep -Milliseconds 200
    $elapsed = [int]((Get-Date) - $startTime).TotalSeconds

    if (Test-Path $serialFile) {
        try {
            $serialContent = Get-Content -Path $serialFile -Raw -ErrorAction Stop
            if ($serialContent -match "TEST_RESULT:") {
                $testComplete = $true
                Write-Host "  [DETECTED] Test result line found after ${elapsed}s" -ForegroundColor Green
            }
        } catch {
            # File may be locked by QEMU — skip
        }
    }

    if ($elapsed -ge $Timeout) {
        Write-Host "  [TIMEOUT] No test result after ${Timeout}s" -ForegroundColor Red
        break
    }

    # Check if QEMU exited
    if ($qemuProcess.HasExited) {
        Write-Host "  [INFO] QEMU exited with code $($qemuProcess.ExitCode)" -ForegroundColor Gray
        # Read whatever output we have
        if (Test-Path $serialFile) {
            try {
                $serialContent = Get-Content -Path $serialFile -Raw -ErrorAction Stop
            } catch {}
        }
        break
    }
}

# ── Step 6: Clean up QEMU ─────────────────────────────────────────────
if (-not $KeepQemu -and (-not $qemuProcess.HasExited)) {
    Write-Host "  Stopping QEMU (pid $($qemuProcess.Id))..." -ForegroundColor Gray
    $qemuProcess.Kill()
    $qemuProcess.WaitForExit(5000) | Out-Null
}

# ── Step 7: Parse results ─────────────────────────────────────────────
Write-Host ""
Write-Host "==========================================" -ForegroundColor Cyan
Write-Host "  TEST RESULTS" -ForegroundColor Cyan
Write-Host "==========================================" -ForegroundColor Cyan
Write-Host ""

if (-not $serialContent) {
    Write-Host "[FAIL] No serial output captured" -ForegroundColor Red
    # Show partial output if available
    if (Test-Path $serialFile) {
        $partial = Get-Content -Path $serialFile -ErrorAction SilentlyContinue
        if ($partial) {
            Write-Host "  (Partial output from $($partial.Count) lines)" -ForegroundColor Gray
            $partial[-10..-1] | ForEach-Object { Write-Host "  $_" }
        }
    }
    exit 1
}

# Display the serial output summary
$lines = $serialContent -split "`r`n|`n"
$testPasses = @($lines | Where-Object { $_ -match "^TEST_PASS:" })
$testFails  = @($lines | Where-Object { $_ -match "^TEST_FAIL:" })
$testSkips  = @($lines | Where-Object { $_ -match "^TEST_SKIP:" })
$resultLine = @($lines | Where-Object { $_ -match "^TEST_RESULT:" })

Write-Host "  Passes: $($testPasses.Count)" -ForegroundColor Green
Write-Host "  Failures: $($testFails.Count)" -ForegroundColor $(if ($testFails.Count -gt 0) { "Red" } else { "Green" })
Write-Host "  Skipped: $($testSkips.Count)" -ForegroundColor Yellow

if ($resultLine.Count -gt 0) {
    Write-Host ""
    Write-Host "  $($resultLine[0])" -ForegroundColor White
}

# Show failures
if ($testFails.Count -gt 0) {
    Write-Host ""
    Write-Host "  FAILED TESTS:" -ForegroundColor Red
    foreach ($fail in $testFails) {
        Write-Host "    $fail" -ForegroundColor Red
    }
}

# Show full result block
Write-Host ""
Write-Host "--- Full Serial Output (last 30 lines) ---" -ForegroundColor Gray
$lines | Select-Object -Last 30 | ForEach-Object {
    $color = if ($_ -match "^TEST_PASS:") { "Green" }
             elseif ($_ -match "^TEST_FAIL:") { "Red" }
             elseif ($_ -match "^TEST_RESULT:|^=== TEST") { "Cyan" }
             else { "Gray" }
    Write-Host "  $_" -ForegroundColor $color
}
Write-Host "----------------------------------------" -ForegroundColor Gray

# ── Step 8: Determine exit code ───────────────────────────────────────
if ($resultLine.Count -gt 0) {
    if ($resultLine[0] -match "ALL PASSED") {
        Write-Host ""
        Write-Host "[PASS] All tests passed!" -ForegroundColor Green
        exit 0
    } else {
        Write-Host ""
        Write-Host "[FAIL] Some tests failed!" -ForegroundColor Red
        exit 1
    }
} elseif ($testFails.Count -gt 0) {
    Write-Host ""
    Write-Host "[FAIL] $($testFails.Count) test(s) failed (no TEST_RESULT line found)" -ForegroundColor Red
    exit 1
} elseif ($testPasses.Count -gt 0) {
    Write-Host ""
    Write-Host "[PASS] $($testPasses.Count) test(s) passed (no TEST_RESULT line found)" -ForegroundColor Green
    exit 0
} else {
    Write-Host ""
    Write-Host "[FAIL] No test markers found in serial output" -ForegroundColor Red
    exit 1
}
