<#
.SYNOPSIS
    Uninstalls Universal Media Hub (UMH) Windows Background Service.
#>

param(
    [string]$ServiceName = "UniversalMediaHubHost"
)

$ErrorActionPreference = "Stop"

$CurrentPrincipal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $CurrentPrincipal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Error "Administrator privileges are required to remove Windows Services. Please run PowerShell as Administrator."
}

if (Get-Service -Name $ServiceName -ErrorAction SilentlyContinue) {
    Write-Host "==> Stopping service '$ServiceName'..."
    Stop-Service -Name $ServiceName -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 2

    Write-Host "==> Removing service '$ServiceName'..."
    sc.exe delete $ServiceName
    Write-Host "==> Service '$ServiceName' uninstalled successfully."
} else {
    Write-Host "Service '$ServiceName' is not installed."
}
