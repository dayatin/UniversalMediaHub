<#
.SYNOPSIS
    Universal Media Hub — 1-Line Remote StorageAgent Onboarding Script (Windows PowerShell)
.EXAMPLE
    .\install-umh-agent.ps1 -HubUrl "https://hub.tailnet.ts.net" -PairCode "ABCD-EFGH" -WatchDir "D:\Media"
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$HubUrl,

    [Parameter(Mandatory = $true)]
    [string]$PairCode,

    [string]$WatchDir = (Join-Path $env:USERPROFILE "Videos"),
    [string]$NodeName = $env:COMPUTERNAME,
    [int]$Port = 8091,
    [switch]$TailscaleMtls
)

$ErrorActionPreference = "Stop"

$cleanCode = ($PairCode.Trim().ToUpperInvariant() -replace '[^A-Z0-9-]', '')
if ($cleanCode -notmatch '^[A-Z0-9]{4}-[A-Z0-9]{4}$') {
    throw "Invalid pairing code '$PairCode' (expected XXXX-XXXX)."
}

$dataDir = if ($env:UMH_AGENT_DATA_DIR) {
    $env:UMH_AGENT_DATA_DIR
} else {
    Join-Path $env:LOCALAPPDATA "UniversalMediaHub\agent"
}

New-Item -ItemType Directory -Force -Path $dataDir | Out-Null
New-Item -ItemType Directory -Force -Path $WatchDir | Out-Null

$candidates = @(
    $env:UMH_HOST_BIN,
    (Get-Command "umh-host.exe" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -First 1),
    (Join-Path $PSScriptRoot "..\..\target\release\umh-host.exe"),
    (Join-Path $PSScriptRoot "..\..\target\debug\umh-host.exe"),
    (Join-Path $env:ProgramFiles "Universal Media Hub\umh-host.exe")
) | Where-Object { $_ -and (Test-Path $_) }

$hostExe = $candidates | Select-Object -First 1

if (-not $hostExe) {
    $dockerCmd = Get-Command "docker.exe" -ErrorAction SilentlyContinue
    if ($dockerCmd) {
        Write-Host "umh-host.exe not found locally; launching StorageAgent container via Docker..." -ForegroundColor Cyan
        $dockerArgs = @(
            "run", "-d",
            "--name", "umh-agent-$NodeName",
            "--restart", "unless-stopped",
            "-p", "${Port}:${Port}",
            "-v", "${WatchDir}:/media:ro",
            "-v", "${dataDir}:/var/lib/umh",
            "-e", "UMH_ROLE=StorageAgent",
            "-e", "UMH_HUB_URL=$HubUrl",
            "-e", "UMH_AGENT_PAIR_CODE=$cleanCode",
            "-e", "UMH_AGENT_WATCH_DIRS=/media",
            "-e", "UMH_NODE_NAME=$NodeName",
            "-e", "UMH_BIND_ADDR=0.0.0.0:$Port"
        )
        if ($TailscaleMtls) {
            $dockerArgs += @("-e", "UMH_AGENT_TAILSCALE_MTLS=true")
        }
        $dockerArgs += "ghcr.io/dayatin/umh-host:latest"
        & docker @dockerArgs
        exit $LASTEXITCODE
    }
    throw "Neither umh-host.exe nor docker.exe was found on this Windows machine."
}

$env:UMH_DATA_DIR = $dataDir
$agentArgs = @(
    "--bind", "0.0.0.0:$Port",
    "--role", "StorageAgent",
    "--hub", $HubUrl.TrimEnd('/'),
    "--pair-code", $cleanCode,
    "--watch", $WatchDir,
    "--name", $NodeName
)
if ($TailscaleMtls) {
    $agentArgs += "--tailscale-mtls"
}

Write-Host "Pairing StorageAgent '$NodeName' -> $HubUrl (Code: $cleanCode) ..." -ForegroundColor Green
& $hostExe @agentArgs
