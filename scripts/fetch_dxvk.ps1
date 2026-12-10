#!/usr/bin/env powershell
<#
.SYNOPSIS
    Lädt das offizielle DXVK-Release (x32 d3d9.dll) von GitHub herunter und
    entpackt es nach dist/Yggdrasil/client/optional-vulkan/d3d9.dll.
    dist/ bleibt in .gitignore, damit kein fremdes Binary in Git landet.

.PARAMETER Legacy2x
    Wenn gesetzt, wird die Vulkan 1.3 Legacy 2.x Version verwendet (statt aktuellster 1.4+).

.EXAMPLE
    .\scripts\fetch_dxvk.ps1
    .\scripts\fetch_dxvk.ps1 -Legacy2x
#>
[CmdletBinding()]
param(
    [switch]$Legacy2x
)

$ErrorActionPreference = "Stop"
$ProjectRoot = (Get-Location).Path
$DistClientDir = Join-Path $ProjectRoot "dist/Yggdrasil/client"
$OptionalVulkanDir = Join-Path $DistClientDir "optional-vulkan"
$TargetDll = Join-Path $OptionalVulkanDir "d3d9.dll"

Write-Host "=== Yggdrasil DXVK Fetcher ===" -ForegroundColor Cyan
Write-Host "ProjectRoot: $ProjectRoot" -ForegroundColor Gray

# Zielverzeichnis erstellen
if (-not (Test-Path $OptionalVulkanDir)) {
    New-Item -ItemType Directory -Path $OptionalVulkanDir -Force | Out-Null
    Write-Host "[INFO] Verzeichnis erstellt: $OptionalVulkanDir" -ForegroundColor Gray
}

# GitHub API: Latest Release von doitsujin/dxvk
$ApiUrl = "https://api.github.com/repos/doitsujin/dxvk/releases/latest"
Write-Host "[INFO] Abfrage GitHub API: $ApiUrl" -ForegroundColor Gray

try {
    $Response = Invoke-RestMethod -Uri $ApiUrl -Method Get -TimeoutSec 30 -ErrorAction Stop
} catch {
    Write-Host "[FEHLER] GitHub API nicht erreichbar: $($_.Exception.Message)" -ForegroundColor Red
    exit 1
}

$TagName = $Response.tag_name
Write-Host "[INFO] DXVK Latest Release: $TagName" -ForegroundColor Green

# Passendes Asset finden: dxvk-<version>.tar.gz
$Asset = $Response.assets | Where-Object { $_.name -like "dxvk-*.tar.gz" } | Select-Object -First 1
if (-not $Asset) {
    Write-Host "[FEHLER] Kein dxvk-*.tar.gz Asset im Release gefunden." -ForegroundColor Red
    exit 1
}

$DownloadUrl = $Asset.browser_download_url
$AssetName = $Asset.name
Write-Host "[INFO] Asset: $AssetName" -ForegroundColor Gray
Write-Host "[INFO] URL: $DownloadUrl" -ForegroundColor Gray

# Herunterladen
$TempTarGz = Join-Path $env:TEMP "$AssetName"
Write-Host "[INFO] Lade herunter nach: $TempTarGz" -ForegroundColor Gray
try {
    Invoke-WebRequest -Uri $DownloadUrl -OutFile $TempTarGz -TimeoutSec 120 -ErrorAction Stop
    Write-Host "[INFO] Download abgeschlossen." -ForegroundColor Green
} catch {
    Write-Host "[FEHLER] Download fehlgeschlagen: $($_.Exception.Message)" -ForegroundColor Red
    exit 1
}

# Entpacken: Python tarfile (unterstützt .tar.gz zuverlässig auf Windows)
$TempExtractDir = Join-Path $env:TEMP "dxvk_extract_$(Get-Random)"
if (-not (Test-Path $TempExtractDir)) {
    New-Item -ItemType Directory -Path $TempExtractDir -Force | Out-Null
}

Write-Host "[INFO] Entpacke nach: $TempExtractDir" -ForegroundColor Gray
try {
    $env:DXVK_TAR = $TempTarGz
    $env:DXVK_DIR = $TempExtractDir
    & python3 -c "
import tarfile, sys, os
tar_path = os.environ.get('DXVK_TAR', '')
extract_dir = os.environ.get('DXVK_DIR', '')
with tarfile.open(tar_path, 'r:gz') as tf:
    tf.extractall(extract_dir)
"
} catch {
    Write-Host "[FEHLER] Entpacken fehlgeschlagen: $($_.Exception.Message)" -ForegroundColor Red
    exit 1
}

# x32/d3d9.dll suchen
$SourceDll = Get-ChildItem -Path $TempExtractDir -Recurse -Filter "d3d9.dll" | Where-Object {
    $_.Directory.Name -eq "x32"
} | Select-Object -First 1

if (-not $SourceDll) {
    Write-Host "[FEHLER] x32/d3d9.dll nicht im Archiv gefunden." -ForegroundColor Red
    exit 1
}

Write-Host "[INFO] Gefunden: $($SourceDll.FullName)" -ForegroundColor Gray

# Kopieren nach dist/Yggdrasil/client/optional-vulkan/d3d9.dll
Copy-Item -Path $SourceDll.FullName -Destination $TargetDll -Force
Write-Host "[INFO] Kopiert nach: $TargetDll" -ForegroundColor Green

# Aufräumen
Remove-Item -Path $TempTarGz -Force -ErrorAction SilentlyContinue
Remove-Item -Path $TempExtractDir -Recurse -Force -ErrorAction SilentlyContinue

Write-Host ""
Write-Host "=== DXVK bereit: $TargetDll ===" -ForegroundColor Green
Write-Host "Hinweis: Kopiere optional-vulkan/d3d9.dll neben Yggdrasil.exe für Vulkan-Unterstützung." -ForegroundColor Gray
exit 0
