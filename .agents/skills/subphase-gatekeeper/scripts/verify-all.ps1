<#
.SYNOPSIS
    Unified verification gate runner for Universal Media Hub (UMH) subphases.
.EXAMPLE
    .\.agents\skills\subphase-gatekeeper\scripts\verify-all.ps1
    .\.agents\skills\subphase-gatekeeper\scripts\verify-all.ps1 -SkipFlutter
#>
param(
    [switch]$SkipRust = $false,
    [switch]$SkipWeb = $false,
    [switch]$SkipFlutter = $false,
    [switch]$IncludeSecurityAudit = $false
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path "$PSScriptRoot\..\..\..\..").Path
Set-Location $root

if (-not $SkipRust) {
    Write-Host "=== [1/3] Rust Verification Gate ===" -ForegroundColor Cyan
    cargo fmt --all -- --check
    if ($LASTEXITCODE -ne 0) { throw "cargo fmt failed" }

    cargo clippy --workspace --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw "cargo clippy failed" }

    cargo test --workspace --all-targets
    if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }

    if ($IncludeSecurityAudit) {
        if (Get-Command cargo-deny -ErrorAction SilentlyContinue) {
            cargo deny check
            if ($LASTEXITCODE -ne 0) { throw "cargo deny check failed" }
        }
        if (Get-Command cargo-audit -ErrorAction SilentlyContinue) {
            cargo audit
            if ($LASTEXITCODE -ne 0) { throw "cargo audit failed" }
        }
    }
}

if (-not $SkipWeb) {
    Write-Host "=== [2/3] Web SPA Verification Gate (apps/web) ===" -ForegroundColor Cyan
    Push-Location "$root\apps\web"
    try {
        npm run check
        if ($LASTEXITCODE -ne 0) { throw "npm run check failed" }
        npm run test
        if ($LASTEXITCODE -ne 0) { throw "npm run test failed" }
        npm run build
        if ($LASTEXITCODE -ne 0) { throw "npm run build failed" }
    } finally {
        Pop-Location
    }
}

if (-not $SkipFlutter) {
    Write-Host "=== [3/3] Flutter Client Suite Gate ===" -ForegroundColor Cyan
    $flutterCmd = Get-Command flutter -ErrorAction SilentlyContinue
    if (-not $flutterCmd -and (Test-Path "C:\flutter\bin\flutter.bat")) {
        $flutterExe = "C:\flutter\bin\flutter.bat"
    } elseif ($flutterCmd) {
        $flutterExe = $flutterCmd.Source
    } else {
        Write-Warning "Flutter SDK not found in PATH; skipping local Flutter gate (verify via GitHub Flutter CI)."
        $flutterExe = $null
    }

    if ($flutterExe) {
        foreach ($pkg in @("packages\client_core", "apps\desktop", "apps\mobile", "apps\tv")) {
            Write-Host "  -> Checking $pkg ..." -ForegroundColor Gray
            Push-Location "$root\$pkg"
            try {
                & $flutterExe analyze
                if ($LASTEXITCODE -ne 0) { throw "flutter analyze failed in $pkg" }
                & $flutterExe test
                if ($LASTEXITCODE -ne 0) { throw "flutter test failed in $pkg" }
            } finally {
                Pop-Location
            }
        }
    }
}

Write-Host "All requested UMH verification gates passed!" -ForegroundColor Green
