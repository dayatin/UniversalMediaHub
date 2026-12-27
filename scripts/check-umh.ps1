<#
.SYNOPSIS
    Universal Media Hub (UMH) - Full System Health, Streaming, Access & Transfer Readiness Checker.
.DESCRIPTION
    Read-only diagnostic doctor that checks EVERY requirement for local & remote streaming,
    file access, transfers, and distributed device onboarding. Shows exact PASS / WARN / FAIL
    status and tells you exactly what is missing and how to fix it.
#>
[CmdletBinding()]
param(
    [int]$Port = 8080,
    [string]$HubUrl = "",
    [string]$Token = "",
    [string]$CloudflarePagesUrl = "",
    [switch]$Json
)

$ErrorActionPreference = "Continue"
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path

$results = [System.Collections.Generic.List[object]]::new()
$actions = [System.Collections.Generic.List[string]]::new()

function Add-Check {
    param(
        [string]$Category,
        [string]$Name,
        [ValidateSet("PASS","WARN","FAIL","INFO")]
        [string]$Status,
        [string]$Detail,
        [string]$Fix = ""
    )
    $results.Add([PSCustomObject]@{
        Category = $Category
        Name     = $Name
        Status   = $Status
        Detail   = $Detail
        Fix      = $Fix
    })
    if ($Fix -and ($Status -eq "FAIL" -or $Status -eq "WARN")) {
        $actions.Add("[$Status] $Name -> $Fix")
    }
    if (-not $Json) {
        $color = switch ($Status) {
            "PASS" { "Green" }
            "WARN" { "Yellow" }
            "FAIL" { "Red" }
            default { "Cyan" }
        }
        $tag = $Status.PadRight(4)
        Write-Host ("  [{0}] " -f $tag) -NoNewline -ForegroundColor $color
        Write-Host ("{0,-34} {1}" -f $Name, $Detail)
    }
}

function Write-Section([string]$Title) {
    if (-not $Json) {
        Write-Host ""
        Write-Host "=== $Title ===" -ForegroundColor Cyan
    }
}

function Test-Http([string]$Url, [int]$TimeoutSec = 4, [hashtable]$Headers = @{}) {
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    try {
        $resp = Invoke-WebRequest -Uri $Url -UseBasicParsing -TimeoutSec $TimeoutSec -Headers $Headers -ErrorAction Stop
        $sw.Stop()
        return [PSCustomObject]@{
            Ok         = $true
            StatusCode = [int]$resp.StatusCode
            Content    = $resp.Content
            Headers    = $resp.Headers
            Ms         = [int]$sw.ElapsedMilliseconds
            Error      = ""
        }
    } catch {
        $sw.Stop()
        $code = 0
        if ($_.Exception.Response -and $_.Exception.Response.StatusCode) {
            $code = [int]$_.Exception.Response.StatusCode
        }
        return [PSCustomObject]@{
            Ok         = $false
            StatusCode = $code
            Content    = ""
            Headers    = @{}
            Ms         = [int]$sw.ElapsedMilliseconds
            Error      = $_.Exception.Message
        }
    }
}

if (-not $Json) {
    Write-Host "==================================================================" -ForegroundColor Cyan
    Write-Host "  Universal Media Hub (UMH) - Full Readiness & Streaming Doctor" -ForegroundColor Cyan
    Write-Host "==================================================================" -ForegroundColor Cyan
}

$localBase = if ([string]::IsNullOrWhiteSpace($HubUrl)) { "http://127.0.0.1:$Port" } else { $HubUrl.TrimEnd("/") }
$apiToken = if (-not [string]::IsNullOrWhiteSpace($Token)) { $Token } else { $env:UMH_API_TOKEN }

# ---------------------------------------------------------------------------
# 1. Local Binaries & Media Tools
# ---------------------------------------------------------------------------
Write-Section "1. Binaries & Media Transcoding Tools"

$hostProc = Get-Process -Name "umh-host" -ErrorAction SilentlyContinue
if ($hostProc) {
    $memMb = [math]::Round(($hostProc[0].WorkingSet64 / 1MB), 1)
    Add-Check "Host" "umh-host process" "PASS" "Running (PID $($hostProc[0].Id), RAM ${memMb} MB)"
} else {
    Add-Check "Host" "umh-host process" "FAIL" "Not running" "Double-click START-UMH.cmd to start the Hub."
}

$hostBinCandidates = @(
    (Join-Path $repoRoot "target\release\umh-host.exe"),
    (Join-Path $repoRoot "target\debug\umh-host.exe"),
    (Join-Path $repoRoot "umh-host.exe")
)
$foundRelease = Test-Path $hostBinCandidates[0]
$foundDebug = Test-Path $hostBinCandidates[1]
if ($foundRelease) {
    Add-Check "Host" "umh-host release binary" "PASS" $hostBinCandidates[0]
} elseif ($foundDebug) {
    Add-Check "Host" "umh-host binary" "WARN" "Only debug binary found (slower streaming/hashing)" "Run 'cargo build --release --bin umh-host' for full production speed."
} else {
    Add-Check "Host" "umh-host binary" "FAIL" "No local umh-host.exe found" "Download from GitHub Releases or double-click START-UMH.cmd to build."
}

$nodeBin = Get-Command "umh-node.exe" -ErrorAction SilentlyContinue
if ($nodeBin -or (Test-Path (Join-Path $repoRoot "target\release\umh-node.exe")) -or (Test-Path (Join-Path $repoRoot "target\debug\umh-node.exe"))) {
    Add-Check "Tools" "umh-node binary" "PASS" "Available for standalone device nodes"
} else {
    Add-Check "Tools" "umh-node binary" "INFO" "Not built locally (optional - needed only for standalone zero-hub nodes)"
}

$ffmpegCmd = if ($env:UMH_FFMPEG_PATH) { Get-Command $env:UMH_FFMPEG_PATH -ErrorAction SilentlyContinue } else { Get-Command "ffmpeg" -ErrorAction SilentlyContinue }
if ($ffmpegCmd) {
    $ffVer = (& $ffmpegCmd.Source -version 2>$null | Select-Object -First 1)
    Add-Check "Media" "FFmpeg (transcode/remux)" "PASS" "$ffVer"
} else {
    Add-Check "Media" "FFmpeg (transcode/remux)" "WARN" "Not found on PATH (Direct Play works; MKV/HEVC/audio transcoding & thumbnails will fail)" "Install FFmpeg (e.g. 'winget install Gyan.FFmpeg') or set UMH_FFMPEG_PATH."
}

$ffprobeCmd = if ($env:UMH_FFPROBE_PATH) { Get-Command $env:UMH_FFPROBE_PATH -ErrorAction SilentlyContinue } else { Get-Command "ffprobe" -ErrorAction SilentlyContinue }
if ($ffprobeCmd) {
    Add-Check "Media" "FFprobe (media analysis)" "PASS" "Found at $($ffprobeCmd.Source)"
} else {
    Add-Check "Media" "FFprobe (media analysis)" "WARN" "Not found on PATH (codec/resolution detection & 4-stage playback matrix limited)" "Install FFmpeg (includes ffprobe) or set UMH_FFPROBE_PATH."
}

# ---------------------------------------------------------------------------
# 2. Local Hub Health, UI & First-Run Bootstrap
# ---------------------------------------------------------------------------
Write-Section "2. Hub API, Database & Web UI"

$live = Test-Http "$localBase/health/liveness"
if ($live.Ok -and $live.StatusCode -eq 200) {
    Add-Check "API" "Liveness probe" "PASS" "HTTP 200 ($($live.Ms) ms)"
} else {
    Add-Check "API" "Liveness probe" "FAIL" "Unreachable at $localBase/health/liveness ($($live.Error))" "Start UMH via START-UMH.cmd and verify port $Port."
}

$ready = Test-Http "$localBase/health/readiness"
$nodeId = ""
if ($ready.Ok -and $ready.StatusCode -eq 200) {
    try {
        $rj = $ready.Content | ConvertFrom-Json
        $nodeId = $rj.node_id
        $dbState = $rj.checks.database
        $diskState = $rj.checks.scratch_disk
        Add-Check "API" "Readiness & DB probe" "PASS" "Role=$($rj.role), DB=$dbState, ScratchDisk=$diskState"
    } catch {
        Add-Check "API" "Readiness & DB probe" "PASS" "HTTP 200"
    }
} else {
    Add-Check "API" "Readiness & DB probe" "FAIL" "HTTP $($ready.StatusCode) ($($ready.Error))" "Check umh-host logs and database integrity (--migrate-check)."
}

$ping = Test-Http "$localBase/api/v1/system/ping"
if ($ping.Ok -and $ping.StatusCode -eq 200) {
    $fpInfo = ""
    try {
        $pj = $ping.Content | ConvertFrom-Json
        if ($pj.visual_fingerprint) { $fpInfo = ", Fingerprint=$($pj.visual_fingerprint)" }
        elseif ($pj.node_fingerprint) { $fpInfo = ", Fingerprint=$($pj.node_fingerprint)" }
        elseif ($pj.version) { $fpInfo = ", Version=$($pj.version)" }
    } catch {}
    Add-Check "API" "System ping" "PASS" "HTTP 200 ($($ping.Ms) ms$fpInfo)"
} else {
    Add-Check "API" "System ping" "FAIL" "HTTP $($ping.StatusCode) ($($ping.Error))" "Verify umh-host is listening on port $Port."
}

$ui = Test-Http "$localBase/"
if ($ui.Ok -and $ui.StatusCode -eq 200 -and $ui.Content -match "<html") {
    Add-Check "UI" "Embedded Web SPA" "PASS" "Serving HTML at $localBase/"
} else {
    Add-Check "UI" "Embedded Web SPA" "WARN" "Did not receive HTML SPA from $localBase/" "Rebuild apps/web ('npm run build') and rebuild umh-host."
}

$setupTokens = @(
    (Join-Path $repoRoot "data\setup_token.txt"),
    (Join-Path $repoRoot "data\host\setup_token.txt")
)
if ($env:UMH_DATA_DIR) {
    $setupTokens += (Join-Path $env:UMH_DATA_DIR "setup_token.txt")
}
$pendingToken = $setupTokens | Where-Object { Test-Path $_ } | Select-Object -First 1
if ($pendingToken) {
    Add-Check "Setup" "Admin account bootstrap" "WARN" "setup_token.txt still exists ($pendingToken) - first-run setup NOT completed yet" "Open $localBase/, paste the token from $pendingToken, and create your SuperAdmin account."
} else {
    Add-Check "Setup" "Admin account bootstrap" "PASS" "No pending setup_token.txt (initial setup completed or custom data dir)"
}

# ---------------------------------------------------------------------------
# 3. Network, LAN, Firewall & Remote Access (Tailscale HTTPS)
# ---------------------------------------------------------------------------
Write-Section "3. Network, Wi-Fi/LAN & Remote Access (Tailscale / Cloudflare)"

$listeners = Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue
if ($listeners) {
    $addrs = ($listeners | Select-Object -ExpandProperty LocalAddress -Unique) -join ", "
    if ($addrs -match "0\.0\.0\.0|::") {
        Add-Check "Network" "Listen interface (port $Port)" "PASS" "Listening on $addrs (LAN & Tailscale ready)"
    } else {
        Add-Check "Network" "Listen interface (port $Port)" "WARN" "Listening ONLY on $addrs (other devices on Wi-Fi CANNOT connect)" "Run START-UMH.cmd or set UMH_BIND_ADDR=0.0.0.0:$Port and restart umh-host."
    }
} else {
    Add-Check "Network" "Listen interface (port $Port)" "FAIL" "Nothing listening on TCP port $Port" "Double-click START-UMH.cmd to start umh-host."
}

$lanIp = (Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue |
    Where-Object {
        $_.IPAddress -notlike "127.*" -and
        $_.IPAddress -notlike "169.254.*" -and
        $_.IPAddress -notlike "100.*" -and
        $_.PrefixOrigin -ne "WellKnown" -and
        $_.InterfaceAlias -notmatch "vEthernet|WSL|Docker|Hyper-V|Tailscale"
    } |
    Select-Object -First 1 -ExpandProperty IPAddress)
if ($lanIp) {
    $lanPing = Test-Http "http://${lanIp}:$Port/api/v1/system/ping"
    if ($lanPing.Ok) {
        Add-Check "Network" "Home Wi-Fi / LAN access" "PASS" "Reachable at http://${lanIp}:$Port ($($lanPing.Ms) ms)"
    } else {
        Add-Check "Network" "Home Wi-Fi / LAN access" "FAIL" "Cannot reach http://${lanIp}:$Port ($($lanPing.Error))" "Bind to 0.0.0.0:$Port and allow TCP $Port in Windows Firewall."
    }
} else {
    Add-Check "Network" "Home Wi-Fi / LAN access" "WARN" "No active LAN IPv4 address detected"
}

$fwRules = Get-NetFirewallRule -Enabled True -Direction Inbound -Action Allow -ErrorAction SilentlyContinue |
    Where-Object { $_.DisplayName -match "Universal Media Hub|umh-host" }
if ($fwRules) {
    Add-Check "Network" "Windows Firewall rule" "PASS" "Inbound allow rule found ($($fwRules[0].DisplayName))"
} else {
    Add-Check "Network" "Windows Firewall rule" "WARN" "No UMH inbound firewall rule found (other Wi-Fi devices may be blocked)" "Run packaging\services\windows\setup-windows.ps1 once as Administrator."
}

$tsCmd = Get-Command "tailscale" -ErrorAction SilentlyContinue
$tsUrl = ""
if ($tsCmd) {
    try {
        $tsJson = & tailscale status --json 2>$null | ConvertFrom-Json
        $state = $tsJson.BackendState
        $dns = ($tsJson.Self.DNSName -replace '\.$', '')
        $hasCerts = ($tsJson.CertDomains -and $tsJson.CertDomains.Count -gt 0)
        if ($state -ne "Running") {
            Add-Check "Remote" "Tailscale status" "WARN" "Installed but BackendState='$state' (remote 4G/5G access not ready)" "Open Tailscale app and sign in (wait until Connected)."
        } elseif (-not $hasCerts) {
            Add-Check "Remote" "Tailscale HTTPS Certs" "WARN" "Connected ($dns), but HTTPS Certificates NOT enabled" "Open https://login.tailscale.com/admin/dns -> enable MagicDNS & HTTPS Certificates, then re-run START-UMH.cmd."
        } else {
            $tsUrl = "https://$dns"
            $tsPing = Test-Http "$tsUrl/api/v1/system/ping" -TimeoutSec 6
            if ($tsPing.Ok) {
                Add-Check "Remote" "Tailscale HTTPS remote access" "PASS" "Reachable at $tsUrl ($($tsPing.Ms) ms) - works on Wi-Fi & 4G/5G!"
            } else {
                Add-Check "Remote" "Tailscale HTTPS serve" "WARN" "HTTPS certs enabled for $dns, but $tsUrl did not respond ($($tsPing.Error))" "Run 'tailscale serve --bg $Port' (or re-run START-UMH.cmd)."
            }
        }
    } catch {
        Add-Check "Remote" "Tailscale status" "WARN" "Could not parse tailscale status: $($_.Exception.Message)"
    }
} else {
    Add-Check "Remote" "Tailscale" "WARN" "Not installed (only Home Wi-Fi works unless you configure WireGuard/umh-relay)" "Install Tailscale (https://tailscale.com/download) for free zero-port remote HTTPS."
}

$cfUrl = if ($CloudflarePagesUrl) { $CloudflarePagesUrl.TrimEnd("/") } elseif ($env:UMH_ALLOWED_WEB_ORIGINS) { ($env:UMH_ALLOWED_WEB_ORIGINS -split ",")[0].Trim().TrimEnd("/") } else { "" }
if ($cfUrl -and $cfUrl.StartsWith("http")) {
    $cfCheck = Test-Http $cfUrl -TimeoutSec 6
    if ($cfCheck.Ok) {
        Add-Check "Cloudflare" "Pages Web SPA ($cfUrl)" "PASS" "HTTP $($cfCheck.StatusCode) ($($cfCheck.Ms) ms)"
    } else {
        Add-Check "Cloudflare" "Pages Web SPA ($cfUrl)" "WARN" "HTTP $($cfCheck.StatusCode) ($($cfCheck.Error))" "Deploy via GitHub Actions (CLOUDFLARE_API_TOKEN + CLOUDFLARE_ACCOUNT_ID)."
    }
} else {
    Add-Check "Cloudflare" "Pages Web SPA" "INFO" "Not configured (optional - embedded Web UI at $localBase works without Cloudflare)"
}

if ($env:UMH_DISCOVERY_WORKER_URL) {
    $wkCheck = Test-Http "$($env:UMH_DISCOVERY_WORKER_URL.TrimEnd('/'))/" -TimeoutSec 5
    if ($wkCheck.Ok -or $wkCheck.StatusCode -in 200,404) {
        Add-Check "Cloudflare" "Discovery Worker" "PASS" "Endpoint reachable ($($env:UMH_DISCOVERY_WORKER_URL))"
    } else {
        Add-Check "Cloudflare" "Discovery Worker" "WARN" "Unreachable ($($wkCheck.Error)) - LAN/Tailscale fallback still works"
    }
} else {
    Add-Check "Cloudflare" "Discovery Worker" "INFO" "Not set (optional - LAN & Tailscale work directly without it)"
}

# ---------------------------------------------------------------------------
# 4. Auto-Start, Disk Space & Data Files
# ---------------------------------------------------------------------------
Write-Section "4. Auto-Start, Storage Space & Backups"

$runVal = (Get-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "UniversalMediaHub" -ErrorAction SilentlyContinue).UniversalMediaHub
$svc = Get-Service -Name "UniversalMediaHub*" -ErrorAction SilentlyContinue
if ($svc -and $svc.Status -eq "Running") {
    Add-Check "Persistence" "Windows Service" "PASS" "Service '$($svc.Name)' is Running"
} elseif ($runVal) {
    Add-Check "Persistence" "Logon Auto-Start" "PASS" "Registered in HKCU Run ('UniversalMediaHub')"
} else {
    Add-Check "Persistence" "Auto-Start" "WARN" "Not registered (UMH will not start after reboot)" "Double-click START-UMH.cmd once to enable auto-start."
}

$dataDir = if ($env:UMH_DATA_DIR) { $env:UMH_DATA_DIR } else { Join-Path $repoRoot "data\host" }
$dbPath = Join-Path $dataDir "umh.db"
if (Test-Path $dbPath) {
    $dbMb = [math]::Round(((Get-Item $dbPath).Length / 1MB), 2)
    Add-Check "Database" "SQLite database (umh.db)" "PASS" "$dbPath (${dbMb} MB)"
} else {
    Add-Check "Database" "SQLite database" "WARN" "Not found at $dbPath (may be stored in another UMH_DATA_DIR)"
}

try {
    $driveLetter = (Split-Path -Qualifier $repoRoot).TrimEnd(":")
    $drive = Get-PSDrive -Name $driveLetter -ErrorAction Stop
    $freeGb = [math]::Round(($drive.Free / 1GB), 2)
    if ($freeGb -lt 2) {
        Add-Check "Disk" "Free space ($driveLetter`:)" "FAIL" "${freeGb} GB free (too low for transcoding/uploads)" "Free disk space or set UMH_SCRATCH_ROOT to another drive."
    } elseif ($freeGb -lt 10) {
        Add-Check "Disk" "Free space ($driveLetter`:)" "WARN" "${freeGb} GB free (adequate for metadata, tight for heavy 4K transcode cache)"
    } else {
        Add-Check "Disk" "Free space ($driveLetter`:)" "PASS" "${freeGb} GB free"
    }
} catch {
    Add-Check "Disk" "Free space" "INFO" "Could not inspect drive capacity"
}

if ($env:UMH_BACKUP_ENABLED -match "^(1|true|yes)$") {
    Add-Check "Backup" "Scheduled encrypted backups" "PASS" "Enabled (UMHENCB1)"
} else {
    Add-Check "Backup" "Scheduled encrypted backups" "INFO" "Disabled (optional - set UMH_BACKUP_ENABLED=1 & UMH_BACKUP_PASSPHRASE)"
}

# ---------------------------------------------------------------------------
# 5. Authenticated Storage, Streaming (HTTP Range) & Access Probe (Optional)
# ---------------------------------------------------------------------------
Write-Section "5. Storage Roots, Streaming (HTTP 206) & Transfer API Checks"

if ($apiToken) {
    $authHeaders = @{ Authorization = "Bearer $apiToken" }
    $rootsResp = Test-Http "$localBase/api/v1/storage/roots" -Headers $authHeaders
    if ($rootsResp.Ok -and $rootsResp.StatusCode -eq 200) {
        try {
            $rootsJson = $rootsResp.Content | ConvertFrom-Json
            $rootsList = if ($rootsJson.roots) { $rootsJson.roots } elseif ($rootsJson -is [array]) { $rootsJson } else { @() }
            if ($rootsList.Count -gt 0) {
                $rwCount = ($rootsList | Where-Object { $_.access_mode -eq "ReadWrite" }).Count
                Add-Check "Storage" "Enrolled storage roots" "PASS" "$($rootsList.Count) root(s) enrolled ($rwCount ReadWrite for uploads/transfers)"
            } else {
                Add-Check "Storage" "Enrolled storage roots" "WARN" "0 storage roots enrolled - nothing to stream or browse yet" "Open $localBase/#storage -> + Enroll Storage Root."
            }
        } catch {
            Add-Check "Storage" "Enrolled storage roots" "PASS" "API responded HTTP 200"
        }
    } else {
        Add-Check "Storage" "Enrolled storage roots" "WARN" "HTTP $($rootsResp.StatusCode) (token may be expired or invalid)" "Re-run with a fresh JWT via -Token <JWT>."
    }

    $mediaResp = Test-Http "$localBase/api/v1/media/items?limit=1" -Headers $authHeaders
    if ($mediaResp.Ok) {
        try {
            $mj = $mediaResp.Content | ConvertFrom-Json
            $items = if ($mj.items) { $mj.items } elseif ($mj -is [array]) { $mj } else { @() }
            if ($items.Count -gt 0) {
                $itemId = $items[0].id
                $streamResp = Test-Http "$localBase/api/v1/media/items/$itemId/stream" -Headers @{ Authorization = "Bearer $apiToken"; Range = "bytes=0-15" }
                if ($streamResp.StatusCode -in 200,206) {
                    Add-Check "Streaming" "Live HTTP byte-range check" "PASS" "HTTP $($streamResp.StatusCode) for sample item $itemId ($($streamResp.Ms) ms)"
                } else {
                    Add-Check "Streaming" "Live HTTP byte-range check" "WARN" "Stream endpoint returned HTTP $($streamResp.StatusCode)"
                }
            } else {
                Add-Check "Streaming" "Live HTTP byte-range check" "INFO" "No indexed media items yet (add a folder in #storage and scan)"
            }
        } catch {
            Add-Check "Streaming" "Live HTTP byte-range check" "INFO" "Media endpoint reachable"
        }
    }
} else {
    Add-Check "Auth" "Deep root/stream check" "INFO" "Skipped (pass -Token <JWT> or set UMH_API_TOKEN to probe roots & live HTTP 206 stream)"
}

# ---------------------------------------------------------------------------
# Summary & Exact Next Actions
# ---------------------------------------------------------------------------
$passCount = @($results | Where-Object { $_.Status -eq "PASS" }).Count
$warnCount = @($results | Where-Object { $_.Status -eq "WARN" }).Count
$failCount = @($results | Where-Object { $_.Status -eq "FAIL" }).Count
$infoCount = @($results | Where-Object { $_.Status -eq "INFO" }).Count

$verdict = if ($failCount -gt 0) {
    "NOT READY - Fix FAIL item(s) below before streaming/accessing"
} elseif ($warnCount -gt 0) {
    "READY WITH WARNINGS - Local access works; review WARN item(s) for full remote/transcode support"
} else {
    "ALL CHECKS PERFECT - Ready for streaming, remote access, and transfers!"
}

if ($Json) {
    [PSCustomObject]@{
        verdict = $verdict
        counts  = @{ pass = $passCount; warn = $warnCount; fail = $failCount; info = $infoCount }
        checks  = $results
        actions = $actions
    } | ConvertTo-Json -Depth 6
    exit $(if ($failCount -gt 0) { 1 } else { 0 })
}

Write-Host ""
Write-Host "==================================================================" -ForegroundColor Cyan
Write-Host "  SUMMARY: $passCount PASS  |  $warnCount WARN  |  $failCount FAIL  |  $infoCount INFO" -ForegroundColor Cyan
$vColor = if ($failCount -gt 0) { "Red" } elseif ($warnCount -gt 0) { "Yellow" } else { "Green" }
Write-Host "  VERDICT: $verdict" -ForegroundColor $vColor
Write-Host "==================================================================" -ForegroundColor Cyan

if ($actions.Count -gt 0) {
    Write-Host ""
    Write-Host "What's Missing / Recommended Actions:" -ForegroundColor Yellow
    foreach ($a in $actions) {
        Write-Host "  - $a"
    }
}

Write-Host ""
Write-Host "Quick URLs:" -ForegroundColor Cyan
Write-Host "  Local UI  : $localBase"
if ($lanIp) { Write-Host "  Wi-Fi/LAN : http://${lanIp}:$Port" }
if ($tsUrl) { Write-Host "  Tailscale : $tsUrl" }
if ($failCount -gt 0) { exit 1 } else { exit 0 }
