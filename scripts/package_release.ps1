#===============================================================================
# scripts/package_release.ps1
#
# Erstellt das saubere Release-Paket unter dist/Yggdrasil/ gemäß SOUL.md
# Regel-001 (Release Isolation):
#   - dist/Yggdrasil/ enthält NUR Endprodukte (EXEs, DLLs, ZIP, Handbuch, Lizenz)
#   - Verboten: .obj, .pdb, .map, .tmp, .log, .cache, .debug, .scratch,
#               Quellcode, Testdateien, .env
#   - PDBs/MAPs werden in dist/symbols/ ausgegliedert (außerhalb von dist/Yggdrasil/)
#   - SHA256SUMS.txt wird über alle Release-Dateien erzeugt
#   - Bei unerlaubten Dateien bricht das Skript mit Exit != 0 ab
#===============================================================================
[CmdletBinding()]
param()

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$scriptDir = Resolve-Path $PSScriptRoot
$root      = Resolve-Path (Join-Path $scriptDir "..")
$distRoot  = Join-Path $root "dist"
$distYgg   = Join-Path $distRoot "Yggdrasil"
$distServer= Join-Path $distYgg "server"
$distClient= Join-Path $distYgg "client"
$symbolsDir= Join-Path $distRoot "symbols"

#-------------------------------------------------------------------------------
# 0. Verbundene Datei-Patterns die NIE im Release-Ordner vorkommen dürfen
#-------------------------------------------------------------------------------
$forbiddenPatterns = @(
    "*.obj", "*.pdb", "*.map", "*.tmp", "*.log", "*.cache", "*.debug",
    "*.scratch", "*.tc2", "*.env"
)

Write-Host "=== Yggdrasil Release Packaging ===" -ForegroundColor Cyan
Write-Host "Root        : $root"
Write-Host "dist/Yggdrasil: $distYgg"
Write-Host "symbole     : $symbolsDir"
Write-Host ""

#-------------------------------------------------------------------------------
# 1. Symbole-Verzeichnis vorbereiten (außerhalb von dist/Yggdrasil/)
#-------------------------------------------------------------------------------
Write-Host "[1/5] Symbole-Verzeichnis vorbereiten ..."
if (Test-Path $symbolsDir) { Remove-Item -Recurse -Force $symbolsDir | Out-Null }
New-Item -ItemType Directory -Path $symbolsDir -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $symbolsDir "server") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $symbolsDir "client") -Force | Out-Null

#-------------------------------------------------------------------------------
# 2. Verbotene Artefakte aus dist/Yggdrasil/ entfernen und PDBs/MAPs auslagern
#-------------------------------------------------------------------------------
Write-Host "`n[2/5] Verbotene Artefakte prüfen und entfernen ..."
$forbiddenFound = $false

function Check-Forbidden($dir) {
    if (-not (Test-Path $dir)) { return }
    foreach ($pattern in $forbiddenPatterns) {
        $files = Get-ChildItem -Path $dir -Filter $pattern -File -Recurse 2>$null
        foreach ($f in $files) {
            Write-Host "  VERBOTEN: $($f.FullName)" -ForegroundColor Red
            $forbiddenFound = $true
        }
    }
}

# Server-Verzeichnis prüfen
Check-Forbidden $distServer
# Client-Verzeichnis prüfen
Check-Forbidden $distClient

if ($forbiddenFound) {
    Write-Host "`nFEHLER: Verbotene Artefakte im Release-Ordner gefunden!" -ForegroundColor Red
    Write-Host "SOUL.md Regel-001 verbietet Debug-/Build-Dateien im Release-Ordner." -ForegroundColor Red
    exit 1
}
Write-Host "  Keine verbotenen Artefakte gefunden." -ForegroundColor Green

# PDBs/MAPs aus dem Build-Verzeichnis nach dist/symbols/ kopieren (falls vorhanden)
$buildExeDir = Join-Path $root "target/release"
if (Test-Path $buildExeDir) {
    Write-Host "`n[2b/5] PDBs/MAPs aus target/release/ nach dist/symbols/ auslagern ..."
    foreach ($pdb in (Get-ChildItem -Path $buildExeDir -Filter "*.pdb" -File 2>$null)) {
        $dst = Join-Path $symbolsDir "server" $pdb.Name
        Copy-Item -Path $pdb.FullName -Destination $dst -Force
        Write-Host "  PDB ausgelagert: $($pdb.Name)" -ForegroundColor Gray
    }
    foreach ($map in (Get-ChildItem -Path $buildExeDir -Filter "*.map" -File 2>$null)) {
        $dst = Join-Path $symbolsDir "server" $map.Name
        Copy-Item -Path $map.FullName -Destination $dst -Force
        Write-Host "  MAP ausgelagert: $($map.Name)" -ForegroundColor Gray
    }
    foreach ($pdb in (Get-ChildItem -Path $distClient -Filter "*.pdb" -File 2>$null)) {
        $dst = Join-Path $symbolsDir "client" $pdb.Name
        Copy-Item -Path $pdb.FullName -Destination $dst -Force
        Remove-Item -Path $pdb.FullName -Force
        Write-Host "  PDB aus client/ entfernt und ausgelagert: $($pdb.Name)" -ForegroundColor Gray
    }
    foreach ($map in (Get-ChildItem -Path $distClient -Filter "*.map" -File 2>$null)) {
        $dst = Join-Path $symbolsDir "client" $map.Name
        Copy-Item -Path $map.FullName -Destination $dst -Force
        Remove-Item -Path $map.FullName -Force
        Write-Host "  MAP aus client/ entfernt und ausgelagert: $($map.Name)" -ForegroundColor Gray
    }
}

#-------------------------------------------------------------------------------
# 3. SHA256SUMS.txt erzeugen
#-------------------------------------------------------------------------------
Write-Host "`n[3/5] SHA256SUMS.txt erzeugen ..."
$sumsFile = Join-Path $distYgg "SHA256SUMS.txt"
$sums = @()

# Alle Dateien unter dist/Yggdrasil/ rekursiv erfassen (außer SHA256SUMS.txt selbst)
$allFiles = Get-ChildItem -Path $distYgg -File -Recurse 2>$null | Where-Object { $_.Name -ne "SHA256SUMS.txt" } | Sort-Object FullName
foreach ($f in $allFiles) {
    $hash = Get-FileHash -Path $f.FullName -Algorithm SHA256
    $relPath = $f.FullName.Substring($distYgg.Length).TrimStart("\/")
    $sums += "$($hash.Hash)  $relPath"
}

$sums | Out-File -FilePath $sumsFile -Encoding utf8
Write-Host "  $($sums.Count) Dateien erfasst in SHA256SUMS.txt" -ForegroundColor Green

#-------------------------------------------------------------------------------
# 4. Release-Paket (ZIP) erstellen
#-------------------------------------------------------------------------------
Write-Host "`n[4/5] Release-Paket (ZIP) erstellen ..."
$zipFile = Join-Path $distRoot "Yggdrasil-Release.zip"
if (Test-Path $zipFile) { Remove-Item -Path $zipFile -Force }
Compress-Archive -Path (Join-Path $distYgg "*") -DestinationPath $zipFile -Force
Write-Host "  ZIP erstellt: $zipFile" -ForegroundColor Green

#-------------------------------------------------------------------------------
# 5. Finale Prüfung
#-------------------------------------------------------------------------------
Write-Host "`n[5/5] Finale Prüfung ..."
$fileCount = (Get-ChildItem -Path $distYgg -File -Recurse 2>$null | Where-Object { $_.Name -ne "SHA256SUMS.txt" }).Count
Write-Host "  Dateien in dist/Yggdrasil/ (ohne SHA256SUMS.txt): $fileCount"
Write-Host "  Dateien in dist/symbols/  : $(Get-ChildItem -Path $symbolsDir -File -Recurse 2>$null | Measure-Object).Count"

Write-Host ""
Write-Host "=========================================" -ForegroundColor Green
Write-Host "RELEASE PACKAGING FERTIG" -ForegroundColor Green
Write-Host "  dist/Yggdrasil/     : sauberer Release-Ordner (nur Endprodukte)"
Write-Host "  dist/symbols/       : PDBs/MAPs (Debug-Symbole, außerhalb von dist/Yggdrasil/)"
Write-Host "  dist/Yggdrasil-server.zip : komplettes Release-Paket"
Write-Host "=========================================" -ForegroundColor Green
exit 0
