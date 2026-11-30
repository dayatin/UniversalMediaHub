<#
.SYNOPSIS
    Universal Media Hub (UMH) -- Local Verification & Pre-Commit Check Script (PowerShell)

.DESCRIPTION
    Runs the complete set of automated gates required by CI:
      1. Code Formatting (cargo fmt --all -- --check)
      2. Linter & Static Analysis (cargo clippy --workspace --all-targets -- -D warnings)
      3. Unit & Integration Tests (cargo test --workspace --all-targets)
      4. License, Bans & Supply Chain Audit (cargo deny check licenses bans sources)

.EXAMPLE
    .\scripts\check.ps1
#>

[CmdletBinding()]
param(
    [switch]$SkipDeny = $false
)

$ErrorActionPreference = 'Stop'

# Navigate to repo root
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot '..')
Set-Location $RepoRoot

Write-Host '=================================================================' -ForegroundColor Cyan
Write-Host ' Universal Media Hub (UMH) -- Local CI / Pre-Commit Verification ' -ForegroundColor Cyan
Write-Host " Repository Root: $RepoRoot" -ForegroundColor Cyan
Write-Host '=================================================================' -ForegroundColor Cyan

$OverallStopwatch = [System.Diagnostics.Stopwatch]::StartNew()
$FailedSteps = @()

function Run-Step {
    param(
        [string]$StepName,
        [scriptblock]$Action
    )

    Write-Host "`n>>> Running: $StepName..." -ForegroundColor Yellow
    $StepStopwatch = [System.Diagnostics.Stopwatch]::StartNew()

    try {
        & $Action
        $StepStopwatch.Stop()
        $elapsed = $StepStopwatch.Elapsed.TotalSeconds.ToString('0.00')
        Write-Host "[PASS] $StepName (Elapsed: ${elapsed}s)" -ForegroundColor Green
    }
    catch {
        $StepStopwatch.Stop()
        $elapsed = $StepStopwatch.Elapsed.TotalSeconds.ToString('0.00')
        Write-Host "[FAIL] $StepName (Elapsed: ${elapsed}s)" -ForegroundColor Red
        Write-Host "Error details: $_" -ForegroundColor Red
        $script:FailedSteps += $StepName
    }
}

# 1. Formatting
Run-Step -StepName 'Code Formatting (cargo fmt)' -Action {
    $proc = Start-Process -FilePath 'cargo' -ArgumentList 'fmt', '--all', '--', '--check' -NoNewWindow -PassThru -Wait
    if ($proc.ExitCode -ne 0) {
        throw "cargo fmt check failed with exit code $($proc.ExitCode). Run 'cargo fmt' to fix."
    }
}

# 2. Clippy
Run-Step -StepName 'Static Analysis (cargo clippy)' -Action {
    $proc = Start-Process -FilePath 'cargo' -ArgumentList 'clippy', '--workspace', '--all-targets', '--', '-D', 'warnings' -NoNewWindow -PassThru -Wait
    if ($proc.ExitCode -ne 0) {
        throw "cargo clippy check failed with exit code $($proc.ExitCode)."
    }
}

# 3. Tests
Run-Step -StepName 'Workspace Tests (cargo test)' -Action {
    $proc = Start-Process -FilePath 'cargo' -ArgumentList 'test', '--workspace', '--all-targets' -NoNewWindow -PassThru -Wait
    if ($proc.ExitCode -ne 0) {
        throw "cargo test failed with exit code $($proc.ExitCode)."
    }
}

# 4. Cargo Deny
if (-not $SkipDeny) {
    Run-Step -StepName 'License and Supply Chain Audit (cargo deny)' -Action {
        $denyCmd = Get-Command 'cargo-deny' -ErrorAction SilentlyContinue
        if (-not $denyCmd) {
            Write-Host 'WARNING: cargo-deny is not installed. To install: cargo install --locked cargo-deny' -ForegroundColor DarkYellow
            throw 'cargo-deny binary not found on PATH.'
        }
        $proc = Start-Process -FilePath 'cargo' -ArgumentList 'deny', 'check', 'licenses', 'bans', 'sources' -NoNewWindow -PassThru -Wait
        if ($proc.ExitCode -ne 0) {
            throw "cargo deny check failed with exit code $($proc.ExitCode)."
        }
    }
}
else {
    Write-Host "`n[SKIPPED] License and Supply Chain Audit (cargo deny) [-SkipDeny flag specified]" -ForegroundColor DarkGray
}

$OverallStopwatch.Stop()
Write-Host "`n=================================================================" -ForegroundColor Cyan

if ($FailedSteps.Count -eq 0) {
    $totalElapsed = $OverallStopwatch.Elapsed.TotalSeconds.ToString('0.00')
    Write-Host " ALL CHECKS PASSED in ${totalElapsed}s" -ForegroundColor Green
    Write-Host ' Workspace is clean and ready for commit / push.' -ForegroundColor Green
    Write-Host '=================================================================' -ForegroundColor Cyan
    exit 0
}
else {
    $totalElapsed = $OverallStopwatch.Elapsed.TotalSeconds.ToString('0.00')
    Write-Host " FAILED: The following $($FailedSteps.Count) check(s) did not pass:" -ForegroundColor Red
    foreach ($step in $FailedSteps) {
        Write-Host "  - $step" -ForegroundColor Red
    }
    Write-Host " Total elapsed time: ${totalElapsed}s" -ForegroundColor Red
    Write-Host '=================================================================' -ForegroundColor Cyan
    exit 1
}
