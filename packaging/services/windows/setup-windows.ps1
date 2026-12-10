<#
.SYNOPSIS
    One-Click Windows Automated Setup Launcher for Universal Media Hub (UMH).
.DESCRIPTION
    Configures UMH for automatic background access across Home Wi-Fi and Tailscale:
      1. Sets persistent machine env UMH_BIND_ADDR=0.0.0.0:8080
      2. Adds Windows Defender Firewall inbound rule for TCP port 8080
      3. Inspects Tailscale status and enables `tailscale serve --bg 8080` when HTTPS Certs are active
      4. Optionally installs & starts the Windows Background Service (`install_service.ps1`)
      5. Opens the local UMH Web Setup UI in the default browser
#>

param(
    [string]$BinaryPath = "",
    [int]$Port = 8080,
    [switch]$InstallService = $false,
    [switch]$NoBrowser = $false
)

$ErrorActionPreference = "Stop"

Write-Host "=== Universal Media Hub - Windows Automated Setup ===" -ForegroundColor Cyan

# Check elevation for firewall / machine env / Windows Service
$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
$isAdmin = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)

if (-not $isAdmin) {
    Write-Warning "Not running as Administrator. Firewall rule, machine env, and service install require elevation."
    Write-Host "Tip: Right-click PowerShell -> 'Run as Administrator', then re-run this script." -ForegroundColor Yellow
}

# Locate umh-host.exe if not explicitly supplied
if ([string]::IsNullOrWhiteSpace($BinaryPath)) {
    $candidates = @(
        "$PSScriptRoot\umh-host.exe",
        "$PSScriptRoot\..\..\..\target\release\umh-host.exe",
        "$PSScriptRoot\..\..\..\target\debug\umh-host.exe"
    )
    foreach ($c in $candidates) {
        if (Test-Path $c) {
            $BinaryPath = (Resolve-Path $c).Path
            break
        }
    }
}

$bindAddr = "0.0.0.0:$Port"
$env:UMH_BIND_ADDR = $bindAddr

if ($isAdmin) {
    Write-Host "[1/4] Setting machine-wide UMH_BIND_ADDR=$bindAddr ..."
    [Environment]::SetEnvironmentVariable("UMH_BIND_ADDR", $bindAddr, "Machine")

    Write-Host "[2/4] Ensuring Windows Firewall allows TCP port $Port ..."
    $ruleName = "Universal Media Hub (TCP $Port)"
    if (-not (Get-NetFirewallRule -DisplayName $ruleName -ErrorAction SilentlyContinue)) {
        New-NetFirewallRule `
            -DisplayName $ruleName `
            -Direction Inbound `
            -Protocol TCP `
            -LocalPort $Port `
            -Action Allow `
            -Profile Any | Out-Null
        Write-Host "  -> Added firewall rule '$ruleName'" -ForegroundColor Green
    } else {
        Write-Host "  -> Firewall rule '$ruleName' already exists." -ForegroundColor Green
    }
}

Write-Host "[3/4] Inspecting Tailscale & LAN connectivity ..."
$recommendedUrl = "http://127.0.0.1:$Port"
$lanIp = (Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue |
    Where-Object { $_.IPAddress -notlike "127.*" -and $_.IPAddress -notlike "169.254.*" -and $_.PrefixOrigin -ne "WellKnown" } |
    Select-Object -First 1 -ExpandProperty IPAddress)
if ($lanIp) {
    $recommendedUrl = "http://${lanIp}:$Port"
    Write-Host "  -> Home Wi-Fi / LAN URL: $recommendedUrl" -ForegroundColor Green
}

$tsCmd = Get-Command tailscale -ErrorAction SilentlyContinue
if ($tsCmd) {
    try {
        $tsJson = & tailscale status --json | ConvertFrom-Json
        $dnsName = ($tsJson.Self.DNSName -replace '\.$', '')
        $tsIp = ($tsJson.Self.TailscaleIPs | Where-Object { $_ -like "*.*" } | Select-Object -First 1)
        $hasHttpsCerts = ($tsJson.CertDomains -and $tsJson.CertDomains.Count -gt 0)

        Write-Host "  -> Tailscale Detected: Node='$dnsName', IP='$tsIp', HTTPS_Certs=$hasHttpsCerts" -ForegroundColor Cyan
        if ($isAdmin) {
            & tailscale up --accept-dns=true 2>$null | Out-Null
        }

        if ($hasHttpsCerts -and $dnsName) {
            Write-Host "  -> Configuring constant HTTPS proxy via 'tailscale serve --bg $Port' ..."
            & tailscale serve --bg $Port
            $recommendedUrl = "https://$dnsName"
            [Environment]::SetEnvironmentVariable("UMH_PUBLIC_URL", $recommendedUrl, "User")
            if ($isAdmin) {
                [Environment]::SetEnvironmentVariable("UMH_PUBLIC_URL", $recommendedUrl, "Machine")
            }
            Write-Host "  -> Constant Domain Ready: $recommendedUrl" -ForegroundColor Green
        } elseif ($dnsName) {
            Write-Warning "Tailscale HTTPS Certificates are not enabled yet on your tailnet."
            Write-Host "  1. Open: https://login.tailscale.com/admin/dns and enable HTTPS Certificates." -ForegroundColor Yellow
            Write-Host "  2. Re-run this script (or run: tailscale serve --bg $Port) for https://$dnsName" -ForegroundColor Yellow
            if ($tsIp) {
                Write-Host "  3. Immediate Tailscale HTTP URL: http://${tsIp}:$Port" -ForegroundColor Cyan
            }
        }
    } catch {
        Write-Warning "Tailscale installed, but status check failed: $_"
    }
} else {
    Write-Host "  -> Tailscale not found. Use LAN ($recommendedUrl) or Cloudflare Tunnel for remote domain access." -ForegroundColor Yellow
}

Write-Host "[4/4] Host Daemon Setup ..."
if ($InstallService) {
    if (-not $isAdmin) {
        Write-Error "Cannot install Windows Service without Administrator privileges."
    }
    if ([string]::IsNullOrWhiteSpace($BinaryPath) -or -not (Test-Path $BinaryPath)) {
        Write-Error "Could not locate umh-host.exe. Pass -BinaryPath <path-to-umh-host.exe>."
    }
    & "$PSScriptRoot\install_service.ps1" -BinaryPath $BinaryPath
} elseif (-not [string]::IsNullOrWhiteSpace($BinaryPath) -and (Test-Path $BinaryPath)) {
    $existing = Get-Process -Name "umh-host" -ErrorAction SilentlyContinue
    if (-not $existing) {
        Write-Host "  -> Starting '$BinaryPath' on $bindAddr ..." -ForegroundColor Cyan
        Start-Process -FilePath $BinaryPath -ArgumentList @("-b", $bindAddr, "--role", "Hybrid") -WindowStyle Minimized
        Start-Sleep -Seconds 2
    } else {
        Write-Host "  -> umh-host process is already running (PID $($existing[0].Id))." -ForegroundColor Green
    }
} else {
    Write-Warning "umh-host.exe binary not found next to script; build with 'cargo build --release -p umh-host' or pass -BinaryPath."
}

Write-Host ""
Write-Host "Setup complete! Local Setup UI: http://127.0.0.1:$Port" -ForegroundColor Green
Write-Host "Use this constant URL in Mobile/TV/Desktop apps: $recommendedUrl" -ForegroundColor Cyan

if (-not $NoBrowser) {
    Start-Process "http://127.0.0.1:$Port"
}
