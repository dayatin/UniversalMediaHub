<#
.SYNOPSIS
    Generates release manifest and cryptographic checksums using PowerShell.
.DESCRIPTION
    Scans the distribution folder, computes SHA-256 and SHA-512 hashes, and outputs
    SHA256SUMS.txt and RELEASE_MANIFEST.json.
#>

param(
    [string]$DistDir = "$PSScriptRoot\..\dist",
    [string]$Version = "0.1.0"
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $DistDir)) {
    New-Item -ItemType Directory -Path $DistDir -Force | Out-Null
}

$DistPath = Resolve-Path $DistDir
Write-Host "==> Scanning artifacts in: $DistPath"

$Ignored = @("SHA256SUMS.txt", "SHA512SUMS.txt", "BLAKE3SUMS.txt", "RELEASE_MANIFEST.json")
$Files = Get-ChildItem -Path $DistPath -File | Where-Object { $_.Name -notin $Ignored }

$Artifacts = @()
$Sha256Lines = @()

foreach ($File in $Files) {
    if ($File.Length -eq 0) {
        Write-Warning "Skipping zero-byte file: $($File.Name)"
        continue
    }

    $Sha256 = (Get-FileHash -Path $File.FullName -Algorithm SHA256).Hash.ToLower()
    $Sha512 = (Get-FileHash -Path $File.FullName -Algorithm SHA512).Hash.ToLower()

    $Sha256Lines += "$Sha256  $($File.Name)"

    $Platform = "universal-cross-platform"
    $NameLower = $File.Name.ToLower()
    if ($NameLower -match "windows|\.exe|\.msi") { $Platform = "windows-x86_64" }
    elseif ($NameLower -match "linux|\.deb|\.appimage|\.tar\.gz") { $Platform = "linux-x86_64" }
    elseif ($NameLower -match "macos|\.dmg") { $Platform = "macos-universal" }
    elseif ($NameLower -match "android-tv|tv") { $Platform = "android-tv" }
    elseif ($NameLower -match "android|\.apk|\.aab") { $Platform = "android-universal" }
    elseif ($NameLower -match "ios|\.ipa") { $Platform = "ios-arm64" }
    elseif ($NameLower -match "web|spa") { $Platform = "web-spa" }

    $Artifacts += @{
        filename = $File.Name
        target_platform = $Platform
        file_size_bytes = $File.Length
        sha256 = $Sha256
        sha512 = $Sha512
    }
}

# Write SHA256SUMS.txt
$Sha256File = Join-Path $DistPath "SHA256SUMS.txt"
$Sha256Lines | Out-File -FilePath $Sha256File -Encoding utf8
Write-Host "==> Wrote $Sha256File"

# Write RELEASE_MANIFEST.json
$Manifest = [ordered]@{
    schema_version = "1.0.0"
    release_version = $Version
    product_name = "Universal Media Hub (UMH)"
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
    spdx_license = "Apache-2.0 OR MIT"
    artifacts_count = $Artifacts.Count
    artifacts = $Artifacts
}

$ManifestFile = Join-Path $DistPath "RELEASE_MANIFEST.json"
$Manifest | ConvertTo-Json -Depth 5 | Out-File -FilePath $ManifestFile -Encoding utf8
Write-Host "==> Wrote $ManifestFile ($($Artifacts.Count) artifacts indexed)"
