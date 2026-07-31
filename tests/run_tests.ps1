<#
.SYNOPSIS
    ANKH Kernel QEMU Test Runner (Windows PowerShell)

.DESCRIPTION
    Builds the ANKH kernel and runs the QEMU test harness.
    Supports selecting individual test scripts or running all tests.

.PARAMETER Build
    Build the kernel before running tests (cargo build --release).

.PARAMETER QemuPath
    Path to qemu-system-x86_64.exe if not on PATH.

.PARAMETER Timeout
    Boot timeout in seconds (default: 45).

.PARAMETER Test
    Run a specific test script (e.g., test_boot.py, test_commands.py).
    If omitted, runs the full harness.

.PARAMETER List
    List available test scripts.

.PARAMETER BuildOnly
    Build the kernel only, skip tests.

.EXAMPLE
    .\tests\run_tests.ps1 -Build

.EXAMPLE
    .\tests\run_tests.ps1 -Build -Test test_boot.py

.EXAMPLE
    .\tests\run_tests.ps1 -QemuPath "C:\Program Files\QEMU\qemu-system-x86_64.exe"

.EXAMPLE
    .\tests\run_tests.ps1 -List
#>

param(
    [switch]$Build,
    [string]$QemuPath = "",
    [int]$Timeout = 0,
    [string]$Test = "",
    [switch]$List,
    [switch]$BuildOnly
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent $PSScriptRoot
$PythonCmd = "python"

# Check Python is available
$pythonCheck = Get-Command "python" -ErrorAction SilentlyContinue
if (-not $pythonCheck) {
    $pythonCheck = Get-Command "python3" -ErrorAction SilentlyContinue
    if ($pythonCheck) {
        $PythonCmd = "python3"
    } else {
        Write-Host "ERROR: Python not found. Install Python 3." -ForegroundColor Red
        exit 1
    }
}

Write-Host "========================================" -ForegroundColor Cyan
Write-Host "  ANKH Kernel QEMU Test Runner" -ForegroundColor Cyan
Write-Host "========================================" -ForegroundColor Cyan
Write-Host ""

# Check QEMU
if ($QemuPath -and (Test-Path $QemuPath)) {
    Write-Host "[OK] QEMU: $QemuPath" -ForegroundColor Green
} else {
    $defaultQemu = Join-Path $env:ProgramFiles "QEMU\qemu-system-x86_64.exe"
    if (Test-Path $defaultQemu) {
        Write-Host "[OK] QEMU: $defaultQemu" -ForegroundColor Green
        $QemuPath = $defaultQemu
    } else {
        $qemuOnPath = Get-Command "qemu-system-x86_64.exe" -ErrorAction SilentlyContinue
        if ($qemuOnPath) {
            Write-Host "[OK] QEMU found on PATH" -ForegroundColor Green
        } else {
            Write-Host "WARNING: QEMU not found. Install from https://www.qemu.org/download/#windows" -ForegroundColor Yellow
            Write-Host "        Or specify with -QemuPath parameter" -ForegroundColor Yellow
            Write-Host ""
        }
    }
}

# List tests
if ($List) {
    Write-Host "Available test scripts:" -ForegroundColor Cyan
    Get-ChildItem -Path $PSScriptRoot -Filter "test_*.py" | ForEach-Object {
        Write-Host "  $($_.Name)"
    }
    exit 0
}

# Build kernel
if ($Build -or $BuildOnly) {
    Write-Host "[STEP 1/2] Building kernel..." -ForegroundColor Yellow
    Set-Location -Path $ProjectRoot
    cargo build --release
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[FAIL] Kernel build failed" -ForegroundColor Red
        exit 1
    }
    Write-Host "[OK] Kernel build succeeded" -ForegroundColor Green
    Write-Host ""

    if ($BuildOnly) {
        Write-Host "[DONE] Build only mode - exiting" -ForegroundColor Green
        exit 0
    }
}

# Build QEMU path argument
$qemuArg = ""
if ($QemuPath) {
    $qemuArg = "--qemu-path `"$QemuPath`""
}

# Build timeout argument
$timeoutArg = ""
if ($Timeout -gt 0) {
    $timeoutArg = "--timeout $Timeout"
}

# Run tests
if ($Test) {
    # Run specific test script
    $testPath = Join-Path $PSScriptRoot $Test
    if (-not (Test-Path $testPath)) {
        Write-Host "[FAIL] Test script not found: $testPath" -ForegroundColor Red
        exit 1
    }
    Write-Host "[RUN] Running $Test..." -ForegroundColor Yellow
    & $PythonCmd $testPath $qemuArg $timeoutArg
    exit $LASTEXITCODE
} else {
    # Run full harness
    $buildArg = if ($Build) { "--build" } else { "" }
    Write-Host "[RUN] Running full test harness..." -ForegroundColor Yellow
    & $PythonCmd (Join-Path $PSScriptRoot "qemu_harness.py") $buildArg $qemuArg $timeoutArg
    exit $LASTEXITCODE
}