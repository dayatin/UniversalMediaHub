<#
.SYNOPSIS
    Zero-command Windows bootstrap & launcher for Universal Media Hub (UMH).
.DESCRIPTION
    Double-click START-UMH.cmd to bring up EVERYTHING automatically:
      1. Sets UMH_DATA_DIR to <repo>\data\host so existing accounts & library always load
      2. Finds target\release\umh-host.exe (or builds/runs via Docker/Podman if missing)
      3. Runs packaging/services/windows/setup-windows.ps1 (bind, auto-start, firewall, Tailscale HTTPS)
      4. Starts umh-host detached & waits until /health/readiness returns HTTP 200
      5. Runs scripts/check-umh.ps1 to show live PASS/WARN/FAIL status & all ready URLs
#>
[CmdletBinding()]
param(
    [int]$Port = 8080,
    [string]$CloudflarePagesUrl = "",
    [switch]$NoBrowser,
    [switch]$NoCheck,
    [switch]$InstallService
)

$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Set-Location -Path $repoRoot

$dataDir = if ($env:UMH_DATA_DIR) { $env:UMH_DATA_DIR } else { Join-Path $repoRoot "data\host" }
New-Item -ItemType Directory -Force -Path $dataDir | Out-Null
$env:UMH_DATA_DIR = $dataDir
$env:UMH_BIND_ADDR = "0.0.0.0:$Port"
[Environment]::SetEnvironmentVariable("UMH_DATA_DIR", $dataDir, "User")

Write-Host "=== Universal Media Hub - One-Click Bring-Up ===" -ForegroundColor Cyan
Write-Host "  Data Dir : $dataDir" -ForegroundColor DarkCyan

function Wait-ForReadiness([int]$TargetPort, [int]$MaxSeconds = 20) {
    $url = "http://127.0.0.1:$TargetPort/health/readiness"
    for ($i = 0; $i -lt $MaxSeconds; $i++) {
        try {
            $resp = Invoke-WebRequest -Uri $url -UseBasicParsing -TimeoutSec 2 -ErrorAction Stop
            if ($resp.StatusCode -eq 200 -and $resp.Content -match '"ready":true') {
                return $true
            }
        } catch {}
        Start-Sleep -Seconds 1
    }
    return $false
}

function Ensure-TailscaleServe([int]$TargetPort) {
    $tsCmd = Get-Command "tailscale" -ErrorAction SilentlyContinue
    if (-not $tsCmd) { return }
    try {
        $tsJson = & tailscale status --json 2>$null | ConvertFrom-Json
        if ($tsJson.BackendState -eq "Running" -and $tsJson.CertDomains -and $tsJson.CertDomains.Count -gt 0) {
            & tailscale serve --bg $TargetPort 2>$null | Out-Null
            $dns = ($tsJson.Self.DNSName -replace '\.$', '')
            if ($dns) {
                $tsUrl = "https://$dns"
                $env:UMH_PUBLIC_URL = $tsUrl
                [Environment]::SetEnvironmentVariable("UMH_PUBLIC_URL", $tsUrl, "User")
                Write-Host "  Tailscale HTTPS ready: $tsUrl" -ForegroundColor Green
            }
        }
    } catch {}
}

# Check if umh-host is already running
$existing = Get-Process -Name "umh-host" -ErrorAction SilentlyContinue
if ($existing) {
    Write-Host "  umh-host is already running (PID $($existing[0].Id))." -ForegroundColor Green
    Ensure-TailscaleServe -TargetPort $Port
    [void](Wait-ForReadiness -TargetPort $Port -MaxSeconds 5)
    if (-not $NoCheck -and (Test-Path (Join-Path $repoRoot "scripts\check-umh.ps1"))) {
        & (Join-Path $repoRoot "scripts\check-umh.ps1") -Port $Port
    }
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

# Clean orphaned transcode scratch segments before starting a fresh umh-host instance
$scratchDir = if ($env:UMH_SCRATCH_ROOT) { $env:UMH_SCRATCH_ROOT } else { Join-Path $env:TEMP "umh_transcode_scratch" }
if (Test-Path $scratchDir) {
    try {
        Remove-Item -Path (Join-Path $scratchDir "*") -Recurse -Force -ErrorAction SilentlyContinue
        Write-Host "  Cleaned orphaned transcode scratch cache: $scratchDir" -ForegroundColor DarkCyan
    } catch {}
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

Write-Host "Waiting for Hub readiness on http://127.0.0.1:$Port/health/readiness ..." -ForegroundColor Cyan
if (Wait-ForReadiness -TargetPort $Port -MaxSeconds 20) {
    Write-Host "Hub is ONLINE and ready!" -ForegroundColor Green
} else {
    Write-Warning "Hub did not report ready=true within 20s. Running Doctor diagnostics below."
}

if (-not $NoCheck -and (Test-Path (Join-Path $repoRoot "scripts\check-umh.ps1"))) {
    & (Join-Path $repoRoot "scripts\check-umh.ps1") -Port $Port
}
