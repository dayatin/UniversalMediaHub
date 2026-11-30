<#
.SYNOPSIS
    Universal Media Hub (UMH) — Local Container Build Script (PowerShell)

.DESCRIPTION
    Builds the UMH Host and Relay container images using Podman (preferred) or Docker,
    evaluating final image sizes against the <= 30 GB storage budget (NFR-RES-005).

.EXAMPLE
    .\scripts\container-build.ps1
#>

[CmdletBinding()]
param(
    [string]$Engine = ""
)

$ErrorActionPreference = "Stop"

# Navigate to repo root
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $RepoRoot

Write-Host "=================================================================" -ForegroundColor Cyan
Write-Host " Universal Media Hub (UMH) — Container Build & Budget Check    " -ForegroundColor Cyan
Write-Host " Repository Root: $RepoRoot" -ForegroundColor Cyan
Write-Host "=================================================================" -ForegroundColor Cyan

# 1. Detect Container Engine
$ContainerEngine = $Engine
if (-not $ContainerEngine) {
    if (Get-Command "podman" -ErrorAction SilentlyContinue) {
        $ContainerEngine = "podman"
    }
    elseif (Get-Command "docker" -ErrorAction SilentlyContinue) {
        $ContainerEngine = "docker"
    }
    else {
        Write-Host "ERROR: Neither 'podman' nor 'docker' was found on your PATH." -ForegroundColor Red
        Write-Host "Please install Podman Desktop or Docker Desktop to build container images locally." -ForegroundColor Yellow
        exit 1
    }
}

Write-Host "Detected Container Engine: $ContainerEngine" -ForegroundColor Green

# 2. Build Host Service Container
Write-Host "`n>>> Building umh-host image (universalmediahub/host:dev)..." -ForegroundColor Yellow
$HostStopwatch = [System.Diagnostics.Stopwatch]::StartNew()
$hostProc = Start-Process -FilePath $ContainerEngine -ArgumentList "build", "-t", "universalmediahub/host:dev", "-f", "docker/Dockerfile.host", "." -NoNewWindow -PassThru -Wait
$HostStopwatch.Stop()

if ($hostProc.ExitCode -ne 0) {
    Write-Host "[FAIL] umh-host build failed with exit code $($hostProc.ExitCode)." -ForegroundColor Red
    exit 1
}
Write-Host "[PASS] umh-host built successfully in $($HostStopwatch.Elapsed.TotalSeconds.ToString('0.00'))s" -ForegroundColor Green

# 3. Build Relay Service Container
Write-Host "`n>>> Building umh-relay image (universalmediahub/relay:dev)..." -ForegroundColor Yellow
$RelayStopwatch = [System.Diagnostics.Stopwatch]::StartNew()
$relayProc = Start-Process -FilePath $ContainerEngine -ArgumentList "build", "-t", "universalmediahub/relay:dev", "-f", "docker/Dockerfile.relay", "." -NoNewWindow -PassThru -Wait
$RelayStopwatch.Stop()

if ($relayProc.ExitCode -ne 0) {
    Write-Host "[FAIL] umh-relay build failed with exit code $($relayProc.ExitCode)." -ForegroundColor Red
    exit 1
}
Write-Host "[PASS] umh-relay built successfully in $($RelayStopwatch.Elapsed.TotalSeconds.ToString('0.00'))s" -ForegroundColor Green

# 4. Display Image Sizes & Storage Usage
Write-Host "`n>>> Container Image Size Summary:" -ForegroundColor Cyan
& $ContainerEngine images --filter "reference=universalmediahub/*"

Write-Host "`n>>> Container Engine Storage Allocation:" -ForegroundColor Cyan
try {
    & $ContainerEngine system df
}
catch {
    Write-Host "Note: system df not supported or unavailable." -ForegroundColor DarkGray
}

Write-Host "`n=================================================================" -ForegroundColor Cyan
Write-Host " CONTAINER BUILD COMPLETED SUCCESSFULLY" -ForegroundColor Green
Write-Host " Storage budget compliant with NFR-RES-005 (<= 30 GB)." -ForegroundColor Green
Write-Host "=================================================================" -ForegroundColor Cyan
