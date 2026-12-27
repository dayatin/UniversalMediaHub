<#
.SYNOPSIS
    Zero-flag interactive Windows wizard to onboard this PC/laptop/drive as UMH remote storage.
.DESCRIPTION
    Uses a native Windows Folder Browser dialog so you never need to type paths or CLI flags.
    Supports:
      1) StorageAgent - pairs to an existing Primary Hub using an XXXX-XXXX code
      2) Standalone umh-node - runs independently with zero central server
#>
[CmdletBinding()]
param()

$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path

function Pick-Folder([string]$Title) {
    try {
        Add-Type -AssemblyName System.Windows.Forms
        $dlg = New-Object System.Windows.Forms.FolderBrowserDialog
        $dlg.Description = $Title
        $dlg.ShowNewFolderButton = $true
        $result = $dlg.ShowDialog()
        if ($result -eq [System.Windows.Forms.DialogResult]::OK -and -not [string]::IsNullOrWhiteSpace($dlg.SelectedPath)) {
            return $dlg.SelectedPath
        }
    } catch {
        # Headless fallback below
    }
    $fallback = Read-Host "$Title (enter full path)"
    return $fallback.Trim('"').Trim()
}

function Find-Binary([string]$Name) {
    $candidates = @(
        (Join-Path $repoRoot "$Name.exe"),
        (Join-Path $repoRoot "target\release\$Name.exe"),
        (Join-Path $repoRoot "target\debug\$Name.exe"),
        (Join-Path $env:ProgramFiles "Universal Media Hub\$Name.exe"),
        (Get-Command "$Name.exe" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -First 1)
    )
    foreach ($c in $candidates) {
        if ($c -and (Test-Path $c)) {
            return (Resolve-Path $c).Path
        }
    }
    return $null
}

Write-Host "=== Universal Media Hub - 1-Click Remote Storage Wizard ===" -ForegroundColor Cyan
Write-Host ""
Write-Host "  [1] Join an existing Primary Hub (StorageAgent using XXXX-XXXX code)"
Write-Host "  [2] Run standalone device node on this PC (umh-node, zero central server)"
Write-Host ""
$choice = Read-Host "Select mode [1 or 2] (default 1)"
if ([string]::IsNullOrWhiteSpace($choice)) { $choice = "1" }

$defaultName = $env:COMPUTERNAME
$nodeName = Read-Host "Friendly name for this device (default: $defaultName)"
if ([string]::IsNullOrWhiteSpace($nodeName)) { $nodeName = $defaultName }

Write-Host "Select the folder/drive you want to share..." -ForegroundColor Yellow
$watchDir = Pick-Folder "Select folder or drive to share with Universal Media Hub"
if ([string]::IsNullOrWhiteSpace($watchDir) -or -not (Test-Path $watchDir)) {
    throw "No valid folder selected."
}
Write-Host "  -> Selected folder: $watchDir" -ForegroundColor Green

if ($choice -eq "2") {
    $nodeBin = Find-Binary "umh-node"
    if (-not $nodeBin) {
        $cargo = Get-Command "cargo" -ErrorAction SilentlyContinue
        if ($cargo) {
            Write-Host "Building umh-node release binary (first-time setup)..." -ForegroundColor Yellow
            Push-Location $repoRoot
            try {
                & cargo build --release --bin umh-node
                if ($LASTEXITCODE -ne 0) { throw "Failed building umh-node." }
            } finally {
                Pop-Location
            }
            $nodeBin = Find-Binary "umh-node"
        }
    }
    if (-not $nodeBin) {
        throw "Could not find umh-node.exe or cargo. Download umh-node-windows-x86_64.exe from GitHub Releases."
    }
    $dataDir = Join-Path $env:LOCALAPPDATA "UniversalMediaHub\node"
    New-Item -ItemType Directory -Force -Path $dataDir | Out-Null
    Write-Host "Starting standalone umh-node '$nodeName' sharing '$watchDir' on port 8090..." -ForegroundColor Green
    & $nodeBin --data-dir $dataDir --name $nodeName --root $watchDir --bind "0.0.0.0:8090"
    exit $LASTEXITCODE
}

# Mode 1: StorageAgent pairing to Primary Hub
$hubUrl = Read-Host "Primary Hub URL (e.g. https://my-pc.tailnet.ts.net or http://192.168.1.10:8080)"
if ([string]::IsNullOrWhiteSpace($hubUrl)) {
    throw "Primary Hub URL is required."
}
$pairCode = Read-Host "5-minute pairing code from Storage Studio -> Add Remote Device (XXXX-XXXX)"
if ([string]::IsNullOrWhiteSpace($pairCode)) {
    throw "Pairing code is required."
}

$useTs = $false
if (Get-Command "tailscale" -ErrorAction SilentlyContinue) {
    $tsAns = Read-Host "Both devices on Tailscale? Enable Tailscale mTLS [y/N]"
    $useTs = ($tsAns -match '^[yY]')
}

$hostBin = Find-Binary "umh-host"
if ($hostBin) {
    $env:UMH_HOST_BIN = $hostBin
}

$agentScript = Join-Path $repoRoot "packaging\agent\install-umh-agent.ps1"
if (-not (Test-Path $agentScript)) {
    throw "Missing packaging\agent\install-umh-agent.ps1."
}

$params = @{
    HubUrl   = $hubUrl.Trim()
    PairCode = $pairCode.Trim()
    WatchDir = $watchDir
    NodeName = $nodeName.Trim()
}
if ($useTs) {
    $params["TailscaleMtls"] = $true
}

& $agentScript @params
