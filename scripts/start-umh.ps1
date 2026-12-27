<#
.SYNOPSIS
    Zero-command Windows bootstrap & launcher for Universal Media Hub (UMH).
.DESCRIPTION
    Double-click START-UMH.cmd to run automatically with zero manual commands:
      1. Finds an existing umh-host.exe (or builds/runs via Docker/Podman if missing)
      2. Ensures apps/web/build exists when building from source
      3. Runs packaging/services/windows/setup-windows.ps1 (bind, auto-start, firewall, Tailscale HTTPS)
      4. Starts umh-host in Hybrid mode (or opens UI immediately if already running)
#>
[CmdletBinding()]
param(
    [int]$Port = 8080,
    [string]$CloudflarePagesUrl = "",
    [switch]$NoBrowser,
    [switch]$InstallService
)

$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Set-Location -Path $repoRoot

Write-Host "=== Universal Media Hub - Zero-Command Launcher ===" -ForegroundColor Cyan

# Check if umh-host is already running and healthy
$existing = Get-Process -Name "umh-host" -ErrorAction SilentlyContinue
if ($existing) {
    Write-Host "umh-host is already running (PID $($existing[0].Id)). Opening Web UI..." -ForegroundColor Green
    if (-not $NoBrowser) {
        Start-Process "http://127.0.0.1:$Port"
    }
    exit 0
}

function Find-HostBinary {
    $candidates = @(
        (Join-Path $repoRoot "umh-host.exe"),
        (Join-Path $repoRoot "target\release\umh-host.exe"),
        (Join-Path $repoRoot "target\debug\umh-host.exe"),
        (Join-Path $env:ProgramFiles "Universal Media Hub\umh-host.exe"),
        (Get-Command "umh-host.exe" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -First 1)
    )
    foreach ($c in $candidates) {
        if ($c -and (Test-Path $c)) {
            return (Resolve-Path $c).Path
        }
    }
    return $null
}

$hostBin = Find-HostBinary

if (-not $hostBin) {
    $cargo = Get-Command "cargo" -ErrorAction SilentlyContinue
    if ($cargo) {
        $webIndex = Join-Path $repoRoot "apps\web\build\index.html"
        if (-not (Test-Path $webIndex)) {
            $npm = Get-Command "npm" -ErrorAction SilentlyContinue
            if ($npm) {
                Write-Host "Building Web SPA bundle (first-time setup)..." -ForegroundColor Yellow
                Push-Location (Join-Path $repoRoot "apps\web")
                try {
                    if (-not (Test-Path "node_modules")) { & npm ci }
                    & npm run build
                } finally {
                    Pop-Location
                }
            } else {
                Write-Warning "npm not found and apps/web/build/index.html is missing; backend will start without embedded SPA updates."
            }
        }
        Write-Host "Building umh-host release binary (first-time setup, may take a few minutes)..." -ForegroundColor Yellow
        & cargo build --release --bin umh-host
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release --bin umh-host failed (exit $LASTEXITCODE)."
        }
        $hostBin = Find-HostBinary
    }
}

if (-not $hostBin) {
    $composeCmd = $null
    if (Get-Command "docker" -ErrorAction SilentlyContinue) {
        $composeCmd = "docker"
    } elseif (Get-Command "podman" -ErrorAction SilentlyContinue) {
        $composeCmd = "podman"
    }

    if ($composeCmd) {
        Write-Host "No local binary found; launching UMH stack with $composeCmd compose..." -ForegroundColor Cyan
        New-Item -ItemType Directory -Force -Path (Join-Path $repoRoot "data\host"), (Join-Path $repoRoot "storage") | Out-Null
        if (-not (Test-Path (Join-Path $repoRoot ".env")) -and (Test-Path (Join-Path $repoRoot "packaging\reverse-proxy\umh.env.example"))) {
            Copy-Item (Join-Path $repoRoot "packaging\reverse-proxy\umh.env.example") (Join-Path $repoRoot ".env")
        }
        & $composeCmd compose up -d
        if ($LASTEXITCODE -ne 0) {
            throw "$composeCmd compose up -d failed (exit $LASTEXITCODE)."
        }
        if (-not $NoBrowser) {
            Start-Sleep -Seconds 3
            Start-Process "http://127.0.0.1:$Port"
        }
        exit 0
    }

    throw "Could not find umh-host.exe, cargo, docker, or podman. Download a standalone release from GitHub Releases and place umh-host.exe next to START-UMH.cmd."
}

$setupScript = Join-Path $repoRoot "packaging\services\windows\setup-windows.ps1"
$setupArgs = @{
    BinaryPath = $hostBin
    Port       = $Port
    AutoStart  = $true
}
if (-not [string]::IsNullOrWhiteSpace($CloudflarePagesUrl)) {
    $setupArgs["CloudflarePagesUrl"] = $CloudflarePagesUrl
}
if ($NoBrowser) {
    $setupArgs["NoBrowser"] = $true
}
if ($InstallService) {
    $setupArgs["InstallService"] = $true
}

Write-Host "Using host binary: $hostBin" -ForegroundColor Green
& $setupScript @setupArgs
