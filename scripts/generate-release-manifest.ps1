# Universal Media Hub (UMH) — Release Manifest & SHA-256 Checksum Generator
# Generates RELEASE_MANIFEST.json and SHA256SUMS.txt for all independently downloadable artifacts

param(
    [string]$DistDir = "dist",
    [string]$Version = "1.0.0"
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $DistDir)) {
    New-Item -ItemType Directory -Path $DistDir -Force | Out-Null
}

Write-Host "==> Scanning distribution directory: $DistDir..." -ForegroundColor Cyan

$Files = Get-ChildItem -Path $DistDir -File | Where-Object {
    $_.Name -ne "SHA256SUMS.txt" -and $_.Name -ne "RELEASE_MANIFEST.json"
}

$ManifestEntries = @()
$ChecksumLines = @()

foreach ($File in $Files) {
    Write-Host "  Hashing $($File.Name)..." -ForegroundColor DarkGray
    $Hash = (Get-FileHash -Path $File.FullName -Algorithm SHA256).Hash.ToLower()
    $ChecksumLines += "$Hash  $($File.Name)"

    # Classify platform and target architecture
    $Platform = "universal"
    $Arch = "x86_64"
    $Category = "other"

    if ($File.Name -like "*windows*") { $Platform = "windows"; $Category = "desktop" }
    elseif ($File.Name -like "*linux*") { $Platform = "linux"; $Category = "desktop" }
    elseif ($File.Name -like "*macos*" -or $File.Name -like "*.dmg") { $Platform = "macos"; $Category = "desktop" }
    elseif ($File.Name -like "*tv*" -or $File.Name -like "*leanback*") { $Platform = "android-tv"; $Category = "tv" }
    elseif ($File.Name -like "*android*" -or $File.Name -like "*.apk" -or $File.Name -like "*.aab") { $Platform = "android"; $Category = "mobile" }
    elseif ($File.Name -like "*ios*" -or $File.Name -like "*.ipa") { $Platform = "ios"; $Category = "mobile" }
    elseif ($File.Name -like "*host*" -or $File.Name -like "*relay*") { $Category = "backend" }

    if ($File.Name -like "*arm64*" -or $File.Name -like "*aarch64*") { $Arch = "arm64" }
    elseif ($File.Name -like "*armv7*" -or $File.Name -like "*armeabi*") { $Arch = "armv7" }

    $ManifestEntries += @{
        filename = $File.Name
        sha256 = $Hash
        size_bytes = $File.Length
        platform = $Platform
        architecture = $Arch
        category = $Category
        download_url = "https://github.com/universalMediaHub/universalMediaHub/releases/download/v$Version/$($File.Name)"
    }
}

# Write SHA256SUMS.txt
$ChecksumPath = Join-Path $DistDir "SHA256SUMS.txt"
$ChecksumLines -join "`n" | Out-File -FilePath $ChecksumPath -Encoding utf8 -NoNewline
Write-Host "==> Wrote checksums to $ChecksumPath" -ForegroundColor Green

# Write RELEASE_MANIFEST.json
$ManifestObject = @{
    version = $Version
    generated_at_utc = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    license = "MIT / Apache-2.0 Dual License"
    source_repository = "https://github.com/universalMediaHub/universalMediaHub"
    artifacts_count = $ManifestEntries.Count
    artifacts = $ManifestEntries
}

$ManifestPath = Join-Path $DistDir "RELEASE_MANIFEST.json"
$ManifestJson = ConvertTo-Json -InputObject $ManifestObject -Depth 5
$ManifestJson | Out-File -FilePath $ManifestPath -Encoding utf8
Write-Host "==> Wrote release manifest to $ManifestPath" -ForegroundColor Green
