#!/usr/bin/env pwsh
<#
.SYNOPSIS
    Hard quality gates for Yggdrasil/RathenaRust project.
    Exits with code 1 on ANY violation.
#>

$ErrorActionPreference = "Stop"
$ProjectRoot = (Get-Location).Path

# ============================================================
# Lade .env-Umgebungsvariablen (DATABASE_URL etc.)
# ============================================================
$EnvFile = Join-Path $ProjectRoot ".env"
if (Test-Path $EnvFile) {
    Get-Content -Path $EnvFile | ForEach-Object {
        if ($_ -match '^([^=]+)=(.*)$') {
            $key = $matches[1]
            $val = $matches[2]
            Set-Item -Path "Env:$key" -Value $val
        }
    }
    Write-Host "[ENV] .env geladen: DATABASE_URL=$env:DATABASE_URL" -ForegroundColor Gray
} else {
    Write-Host "[WARN] .env nicht gefunden, DATABASE_URL möglicherweise nicht gesetzt." -ForegroundColor Yellow
}

Write-Host "`n=== YGGDRASIL QUALITY GATES ===" -ForegroundColor Cyan
Write-Host "Project: $ProjectRoot" -ForegroundColor Gray

# ============================================================
# GATE 1: Forbidden patterns in production code (crates/*/src/)
# ============================================================
Write-Host "`n[GATE 1] Scanning for forbidden patterns in crates/*/src/..." -ForegroundColor Yellow

$ForbiddenPatterns = @(
    "unsafe",
    "todo!",
    "unimplemented!",
    "\.unwrap\(",
    "\.expect\(",
    "panic!",
    "#\[allow\(",
    "#\[ignore"
)

$AllViolations = @()
$SrcFiles = Get-ChildItem -Path "$ProjectRoot/crates" -Recurse -Filter "*.rs" -Directory | Where-Object { $_.Name -eq "src" }

foreach ($SrcDir in $SrcFiles) {
    $Files = Get-ChildItem -Path $SrcDir.FullName -Recurse -Filter "*.rs" -File
    foreach ($File in $Files) {
        $Content = Get-Content -Path $File.FullName -Raw
        
        # Skip test modules - only check production code BEFORE #[cfg(test)]
        # Simple heuristic: if file contains #[cfg(test)] only check code before it
        $TestMarkerIndex = $Content.IndexOf("#[cfg(test)]")
        $CheckContent = if ($TestMarkerIndex -ge 0) { $Content.Substring(0, $TestMarkerIndex) } else { $Content }
        
        foreach ($Pattern in $ForbiddenPatterns) {
            $Matches = [System.Text.RegularExpressions.Regex]::Matches($CheckContent, $Pattern, [System.Text.RegularExpressions.RegexOptions]::Multiline)
            if ($Matches.Count -gt 0) {
                foreach ($Match in $Matches) {
                    $LineNum = $CheckContent.Substring(0, $Match.Index).Split("`n").Count
                    $AllViolations += [PSCustomObject]@{
                        File = $File.FullName.Replace($ProjectRoot + "\", "")
                        Line = $LineNum
                        Pattern = $Pattern
                        Context = $CheckContent.Split("`n")[$LineNum - 1].Trim()
                    }
                }
            }
        }
    }
}

if ($AllViolations.Count -gt 0) {
    Write-Host "`n[GATE 1] FAILED - Forbidden patterns found:" -ForegroundColor Red
    $AllViolations | Format-Table File, Line, Pattern, Context -AutoSize | Out-Host
    exit 1
} else {
    Write-Host "[GATE 1] PASSED - No forbidden patterns in production code" -ForegroundColor Green
}

# ============================================================
# GATE 2: cargo fmt --all -- --check
# ============================================================
Write-Host "`n[GATE 2] Running cargo fmt --all -- --check..." -ForegroundColor Yellow
$gate2log = "$env:TEMP\gate2_output.txt"
cmd /c "cargo fmt --all -- --check > ""$gate2log"" 2>&1"
$gate2exit = $LASTEXITCODE
if ($gate2exit -ne 0) {
    Write-Host "[GATE 2] FAILED - Formatting issues:" -ForegroundColor Red
    Get-Content -Path $gate2log
    exit 1
} else {
    Write-Host "[GATE 2] PASSED - Code formatting is correct" -ForegroundColor Green
}

# ============================================================
# GATE 3: cargo clippy --workspace --all-targets --all-features -- -D warnings
# ============================================================
Write-Host "`n[GATE 3] Running cargo clippy --workspace --all-targets --all-features -- -D warnings..." -ForegroundColor Yellow
$gate3log = "$env:TEMP\gate3_output.txt"
cmd /c "cargo clippy --workspace --all-targets --all-features -- -D warnings > ""$gate3log"" 2>&1"
$gate3exit = $LASTEXITCODE
if ($gate3exit -ne 0) {
    Write-Host "[GATE 3] FAILED - Clippy errors:" -ForegroundColor Red
    Get-Content -Path $gate3log
    exit 1
} else {
    Write-Host "[GATE 3] PASSED - No clippy warnings/errors" -ForegroundColor Green
}

# ============================================================
# GATE 4: cargo test --workspace --all-features
# ============================================================
Write-Host "`n[GATE 4] Running cargo test --workspace --all-features..." -ForegroundColor Yellow
$gate4log = "$env:TEMP\gate4_output.txt"
cmd /c "cargo test --workspace --all-features > ""$gate4log"" 2>&1"
$gate4exit = $LASTEXITCODE
if ($gate4exit -ne 0) {
    Write-Host "[GATE 4] FAILED - Test failures:" -ForegroundColor Red
    Get-Content -Path $gate4log
    exit 1
} else {
    Write-Host "[GATE 4] PASSED - All tests pass" -ForegroundColor Green
}

# ============================================================
# ALL GATES PASSED
# ============================================================
Write-Host "`n=========================================" -ForegroundColor Green
Write-Host "ALL GATES PASSED" -ForegroundColor Green
Write-Host "=========================================" -ForegroundColor Green
exit 0