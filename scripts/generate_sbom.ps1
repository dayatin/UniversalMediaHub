# Universal Media Hub (UMH) — SPDX SBOM Generator Wrapper (PowerShell)
[CmdletBinding()]
param(
    [string]$OutputPath = "SPDX-2.3-SBOM.json"
)

$PSScriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$PythonScript = Join-Path $PSScriptRoot "generate_sbom.py"

python $PythonScript $OutputPath
