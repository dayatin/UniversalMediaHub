<#
.SYNOPSIS
    Installs Universal Media Hub (UMH) as a Windows Background Service.
.DESCRIPTION
    Registers umh-host.exe as an auto-starting Windows Service with restart-on-failure recovery.
#>

param(
    [string]$BinaryPath = "$PSScriptRoot\umh-host.exe",
    [string]$ServiceName = "UniversalMediaHubHost",
    [string]$DisplayName = "Universal Media Hub Host Service",
    [string]$Description = "Universal Media Hub self-hosted personal media streaming and file access daemon."
)

$ErrorActionPreference = "Stop"

Write-Host "==> Checking Administrator privileges..."
$CurrentPrincipal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $CurrentPrincipal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Error "Administrator privileges are required to install Windows Services. Please run PowerShell as Administrator."
}

if (-not (Test-Path $BinaryPath)) {
    Write-Error "Binary not found at specified path: $BinaryPath"
}

Write-Host "==> Registering Windows Service '$ServiceName'..."
if (Get-Service -Name $ServiceName -ErrorAction SilentlyContinue) {
    Write-Host "Service '$ServiceName' already exists. Stopping and updating..."
    Stop-Service -Name $ServiceName -Force -ErrorAction SilentlyContinue
    sc.exe delete $ServiceName
    Start-Sleep -Seconds 2
}

New-Service -Name $ServiceName `
    -BinaryPathName "`"$BinaryPath`"" `
    -DisplayName $DisplayName `
    -Description $Description `
    -StartupType Automatic

Write-Host "==> Configuring failure recovery actions..."
sc.exe failure $ServiceName reset= 86400 actions= restart/5000/restart/10000/restart/30000

Write-Host "==> Starting service '$ServiceName'..."
Start-Service -Name $ServiceName

$ServiceStatus = Get-Service -Name $ServiceName
Write-Host "==> Service installed successfully! Current status: $($ServiceStatus.Status)"
