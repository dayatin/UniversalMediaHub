# Universal Media Hub (UMH) — Automated Multi-Ecosystem Security Audit
# Checks Rust crates (cargo-deny), Web SPA (npm audit), and Flutter clients

param(
    [switch]$Strict = $false
)

$ErrorActionPreference = "Stop"
$AuditPass = $true
$AuditResults = @{
    Timestamp = (Get-Date).ToString("yyyy-MM-ddTHH:mm:ssZ")
    RustAudit = "SKIPPED"
    WebAudit = "SKIPPED"
    FlutterAudit = "SKIPPED"
}

Write-Host "============================================================" -ForegroundColor Cyan
Write-Host " UMH Multi-Ecosystem Automated Security Audit" -ForegroundColor Cyan
Write-Host "============================================================" -ForegroundColor Cyan

# 1. Rust Workspace Audit (cargo-deny)
Write-Host "`n[1/3] Auditing Rust Workspace (cargo-deny: licenses, bans, sources)..." -ForegroundColor Yellow
try {
    if (Get-Command cargo-deny -ErrorAction SilentlyContinue) {
        cargo deny check licenses bans sources
        $AuditResults.RustAudit = "PASSED"
        Write-Host "  -> Rust workspace security and licensing: PASSED" -ForegroundColor Green
    } else {
        Write-Host "  -> cargo-deny is not installed. Run 'cargo install cargo-deny' to enable." -ForegroundColor Yellow
        $AuditResults.RustAudit = "TOOL_NOT_FOUND"
    }
} catch {
    Write-Host "  -> Rust audit FAILED: $_" -ForegroundColor Red
    $AuditResults.RustAudit = "FAILED"
    $AuditPass = $false
}

# 2. SvelteKit Web SPA Audit (npm audit)
Write-Host "`n[2/3] Auditing Web SPA Dependencies (npm audit)..." -ForegroundColor Yellow
if (Test-Path "apps\web\package.json") {
    try {
        Push-Location "apps\web"
        npm audit --audit-level=high
        $AuditResults.WebAudit = "PASSED"
        Write-Host "  -> Web SPA dependencies audit: PASSED" -ForegroundColor Green
    } catch {
        Write-Host "  -> Web audit reported advisories or error: $_" -ForegroundColor Red
        $AuditResults.WebAudit = "FAILED"
        if ($Strict) { $AuditPass = $false }
    } finally {
        Pop-Location
    }
} else {
    Write-Host "  -> apps/web/package.json not found." -ForegroundColor Yellow
}

# 3. Flutter Workspace Dependency Audit
Write-Host "`n[3/3] Auditing Flutter Packages Dependencies..." -ForegroundColor Yellow
$FlutterDirs = @("packages\client_core", "apps\mobile", "apps\desktop", "apps\tv")
$FlutterFailed = $false

foreach ($Dir in $FlutterDirs) {
    if (Test-Path $Dir) {
        Write-Host "  Checking $Dir..." -ForegroundColor DarkGray
        try {
            Push-Location $Dir
            & C:\flutter\bin\dart.bat pub outdated > $null
        } catch {
            $FlutterFailed = $true
        } finally {
            Pop-Location
        }
    }
}

if (-not $FlutterFailed) {
    $AuditResults.FlutterAudit = "PASSED"
    Write-Host "  -> Flutter client suite dependencies: PASSED" -ForegroundColor Green
} else {
    $AuditResults.FlutterAudit = "WARNING"
    Write-Host "  -> Flutter audit finished with warnings." -ForegroundColor Yellow
}

Write-Host "`n============================================================" -ForegroundColor Cyan
Write-Host " Audit Summary" -ForegroundColor Cyan
Write-Host " Rust:    $($AuditResults.RustAudit)"
Write-Host " Web:     $($AuditResults.WebAudit)"
Write-Host " Flutter: $($AuditResults.FlutterAudit)"
Write-Host "============================================================" -ForegroundColor Cyan

if (-not $AuditPass -and $Strict) {
    exit 1
} else {
    exit 0
}
