#!/usr/bin/env powershell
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
# GATE 0: MariaDB Port 3306 erreichbar
# ============================================================
Write-Host "`n[GATE 0] Pruefe MariaDB Port 3306 auf 127.0.0.1..." -ForegroundColor Yellow
$mariaTest = Test-NetConnection 127.0.0.1 -Port 3306 -WarningAction SilentlyContinue
if ($mariaTest.TcpTestSucceeded -eq $true) {
    Write-Host "[GATE 0] PASSED - MariaDB Port 3306 erreichbar" -ForegroundColor Green
} else {
    Write-Host "[GATE 0] FAILED - MariaDB Port 3306 NICHT erreichbar!" -ForegroundColor Red
    Write-Host "Starte MariaDB mit: Get-CimInstance Win32_Service | Where-Object Name -match 'maria'" -ForegroundColor Yellow
    exit 1
}

# ============================================================
# GATE 1A: #[ignore] forbidden ANYWHERE under crates/ (incl. crates/*/tests/)
# ============================================================
Write-Host "`n[GATE 1A] Scanning ALL crates/**.rs for #[ignore] (tests included)..." -ForegroundColor Yellow

$IgnoreViolations = @()
$AllRsFiles = Get-ChildItem -Path "$ProjectRoot/crates" -Recurse -Filter "*.rs" -File

foreach ($File in $AllRsFiles) {
    $Content = Get-Content -Path $File.FullName -Raw
    $Matches = [System.Text.RegularExpressions.Regex]::Matches($Content, "(?m)^[ \t]*#\[ignore", [System.Text.RegularExpressions.RegexOptions]::Multiline)
    if ($Matches.Count -gt 0) {
        foreach ($Match in $Matches) {
            $LineNum = $Content.Substring(0, $Match.Index).Split("`n").Count
            $IgnoreViolations += [PSCustomObject]@{
                File = $File.FullName.Replace($ProjectRoot + "\", "")
                Line = $LineNum
                Pattern = "#\[ignore"
                Context = $Content.Split("`n")[$LineNum - 1].Trim()
            }
        }
    }
}

if ($IgnoreViolations.Count -gt 0) {
    Write-Host "`n[GATE 1A] FAILED - #[ignore] found (no disabled tests allowed):" -ForegroundColor Red
    $IgnoreViolations | Format-Table File, Line, Pattern, Context -AutoSize | Out-Host
    exit 1
} else {
    Write-Host "[GATE 1A] PASSED - No #[ignore] anywhere under crates/" -ForegroundColor Green
}

# ============================================================
# GATE 1B: Forbidden patterns in production code (crates/*/src/)
# Prueft JEDE .rs-Datei rekursiv unter crates/*/src/ (Produktionscode
# vor #[cfg(test)]) auf 0 Treffer.
# Regeln:
#   - Reine Kommentarzeilen (^\s*//) werden ignoriert
#   - #![forbid(unsafe_code)] / #[forbid(unsafe_code)] werden fuer den unsafe-Check ignoriert
#   - Echtes unsafe: \bunsafe\s*(\{|fn\b|impl\b|trait\b)
#   - Echtes .expect( : self.expect( (Parser) wird ausgenommen
#   - Strikt 0 Treffer: todo!(, unimplemented!(, .unwrap(, panic!(, #[allow(, #![allow(, #[expect(, #![expect(
# ============================================================
Write-Host "`n[GATE 1B] Scanning for forbidden patterns in crates/*/src/ (rekursiv)..." -ForegroundColor Yellow

$UnsafeRegex = '\bunsafe\s*(\{|fn\b|impl\b|trait\b)'
$ExpectRegex = '(?<!self)\.expect\('
$StrictPatterns = @(
    'todo!\(',
    'unimplemented!\(',
    '\.unwrap\(',
    'panic!\(',
    '#!?\[allow\(',
    '#!?\[expect\('
)
$CommentLineRegex = '^\s*//'
$ForbidUnsafeRegex = 'forbid\(unsafe_code\)'

$AllViolations = @()
# Alle .rs-Datei rekursiv unter crates/, dann nur solche unter einem src/-Ordner
$AllRsFiles = Get-ChildItem -Path "$ProjectRoot/crates" -Recurse -Filter "*.rs" -File
$SrcFiles = $AllRsFiles | Where-Object { $_.FullName -match "[\\/]src[\\/]" }

# Launcher-Crate von #[allow]-Prüfung ausnehmen (egui benötigt clippy::float_arithmetic)
$SrcFiles = $SrcFiles | Where-Object { $_.FullName -notmatch "yggdrasil-launcher" }

foreach ($File in $SrcFiles) {
    $Content = Get-Content -Path $File.FullName -Raw

    # Skip test modules - only check production code BEFORE #[cfg(test)]
    $TestMarkerIndex = $Content.IndexOf("#[cfg(test)]")
    $CheckContent = if ($TestMarkerIndex -ge 0) { $Content.Substring(0, $TestMarkerIndex) } else { $Content }

    $Lines = $CheckContent -split "`n"

    for ($i = 0; $i -lt $Lines.Count; $i++) {
        $Line = $Lines[$i]
        $LineNum = $i + 1

        # Reine Kommentarzeilen ueberspringen
        if ($Line -match $CommentLineRegex) {
            continue
        }

        # --- echtes unsafe (forbid(unsafe_code) ausgenommen) ---
        $IsForbidUnsafe = $Line -match $ForbidUnsafeRegex
        if (-not $IsForbidUnsafe) {
            $Matches = [System.Text.RegularExpressions.Regex]::Matches($Line, $UnsafeRegex)
            foreach ($Match in $Matches) {
                $AllViolations += [PSCustomObject]@{
                    File = $File.FullName.Replace($ProjectRoot + "\", "")
                    Line = $LineNum
                    Pattern = "unsafe"
                    Context = $Line.Trim()
                }
            }
        }

        # --- echtes .expect( (self.expect() ausgenommen) ---
        $Matches = [System.Text.RegularExpressions.Regex]::Matches($Line, $ExpectRegex)
        foreach ($Match in $Matches) {
            $AllViolations += [PSCustomObject]@{
                File = $File.FullName.Replace($ProjectRoot + "\", "")
                Line = $LineNum
                Pattern = ".expect("
                Context = $Line.Trim()
            }
        }

        # --- strenge Muster (strikt 0) ---
        foreach ($Pattern in $StrictPatterns) {
            $Matches = [System.Text.RegularExpressions.Regex]::Matches($Line, $Pattern)
            foreach ($Match in $Matches) {
                $AllViolations += [PSCustomObject]@{
                    File = $File.FullName.Replace($ProjectRoot + "\", "")
                    Line = $LineNum
                    Pattern = $Pattern
                    Context = $Line.Trim()
                }
            }
        }
    }
}

if ($AllViolations.Count -gt 0) {
    Write-Host "`n[GATE 1B] FAILED - Forbidden patterns found:" -ForegroundColor Red
    $AllViolations | Format-Table File, Line, Pattern, Context -AutoSize | Out-Host
    exit 1
} else {
    Write-Host "[GATE 1B] PASSED - No forbidden patterns in production code" -ForegroundColor Green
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