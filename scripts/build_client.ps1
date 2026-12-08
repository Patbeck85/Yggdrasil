#===============================================================================
# scripts/build_client.ps1
#
# Baut den rodecomp Ragexe C++-Client (Yggdrasil.exe) im Release-Modus.
#
# Arbeitsweise:
#   1. Legt/aktualisiert die saubere Arbeitskopie .build-client/ aus dem
#      pristinen vendor/rodecomp-ref/ (vendor/ bleibt unberührt).
#   2. Wendet alle patches/rodecomp/*.patch auf .build-client/ an.
#   3. Baut mit MSVC v142 (x86) + Windows SDK 10.0.19041.0 über
#      scripts/exe/build_exe.py -> .build-client/build/exe/Ragexe.exe
#   4. Kopiert das Ergebnis nach dist/Yggdrasil/client/Yggdrasil.exe (+ DLLs).
#
# Das Toolchain-Layout (td-kompatibel) wird aus Junctions zum installierten
# Visual Studio 2022 + Windows SDK aufgebaut, sodass nichts in
# "C:\Program Files" geschrieben werden muss:
#   <toolchain>/VC                                  -> junction auf reales VC
#   <toolchain>/Program Files/Windows Kits/10       -> junction auf reales SDK
#   <toolchain>/VC/Tools/MSVC/14.29.30133/atlmfc    -> junction auf MSVC 14.52 atlmfc
#===============================================================================
[CmdletBinding()]
param(
  [string]$Toolchain = $null,        # td-Toolchain-Root (wird auto-detektiert, wenn leer)
  [switch]$Force                       # .build-client/ von vendor/ neu aufbauen
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$scriptDir = Resolve-Path $PSScriptRoot
$root      = Resolve-Path (Join-Path $scriptDir "..")
$vendor    = Join-Path $root "vendor/rodecomp-ref"
$workCopy  = Join-Path $root ".build-client"
$patches   = Join-Path $root "patches/rodecomp"
$distOut   = Join-Path $root "dist/Yggdrasil/client"

Write-Host "=== Yggdrasil Client Build (rodecomp Ragexe) ===" -ForegroundColor Cyan
Write-Host "Root        : $root"
Write-Host "Vendor      : $vendor"
Write-Host "WorkCopy    : $workCopy"
Write-Host "Dist-Ausgabe: $distOut"

#-------------------------------------------------------------------------------
# 0. Voraussetzungen prüfen
#-------------------------------------------------------------------------------
if (-not (Test-Path $vendor)) {
  Write-Error "vendor/rodecomp-ref/ nicht gefunden: $vendor"
}
if (-not (Get-Command python3 -ErrorAction SilentlyContinue)) {
  Write-Error "python3 nicht auf PATH (benötigt für build_exe.py und pefile)."
}
# Visual Studio 2022 via vswhere finden (pruefe sowohl Program Files als auch Program Files (x86))
$pfx86 = "${env:ProgramFiles(x86)}"
if (-not $pfx86) { $pfx86 = "C:\Program Files (x86)" }
$vsWhereCandidates = @(
  (Join-Path $env:ProgramFiles "Microsoft Visual Studio\Installer\vswhere.exe"),
  (Join-Path $pfx86 "Microsoft Visual Studio\Installer\vswhere.exe")
)
$vsWhere = $null
foreach ($cand in $vsWhereCandidates) {
  if (Test-Path $cand) { $vsWhere = $cand; break }
}
if (-not $vsWhere) {
  Write-Error "vswhere.exe nicht gefunden (pruefte: $($vsWhereCandidates -join ', '))"
}
$vsInstall = & $vsWhere -latest -version 18.0 -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vsInstall) {
  Write-Error "Visual Studio 2022 mit VC-Tools nicht gefunden."
}
Write-Host "  Visual Studio: $vsInstall" -ForegroundColor Gray

# vcvarsall.bat für direkte MSVC-Umgebung (ohne td-Junctions)
$vcvars = Join-Path $vsInstall "VC\Auxiliary\Build\vcvarsall.bat"
if (-not (Test-Path $vcvars)) {
  Write-Error "vcvarsall.bat nicht gefunden: $vcvars"
}
Write-Host "  vcvarsall.bat: $vcvars" -ForegroundColor Gray

# MSVC Toolset-Pfade (erste passende Version nehmen, nicht hardcodiert)
$msvcDirs = Get-ChildItem -Path (Join-Path $vsInstall "VC\Tools\MSVC") -Name 2>$null | Sort-Object -Descending
$vc142 = $null
foreach ($ver in $msvcDirs) {
  $cand = Join-Path (Join-Path $vsInstall "VC\Tools\MSVC") $ver
  if (Test-Path (Join-Path $cand "bin\HostX64\x86\cl.exe")) {
    $vc142 = $cand
    break
  }
}
if (-not $vc142) {
  Write-Error "Kein passendes MSVC Toolset unter $vsInstall\VC\Tools\MSVC gefunden."
}
Write-Host "  MSVC Toolset: $vc142" -ForegroundColor Gray
$vc142Bin = Join-Path $vc142 "bin\HostX64\x86"
$vc142Inc = Join-Path $vc142 "include"
$vc142Lib = Join-Path $vc142 "lib\x86"

# ATL aus MSVC 14.52 (falls vorhanden, sonst aus 14.29)
$vc1452 = Join-Path $vsInstall "VC\Tools\MSVC\14.52.37025"
$atlInc = Join-Path $vc1452 "atlmfc\include"
$atlLib = Join-Path $vc1452 "atlmfc\lib\x86"
if (-not (Test-Path $atlInc)) {
  $atlInc = Join-Path $vc142 "atlmfc\include"
  $atlLib = Join-Path $vc142 "atlmfc\lib\x86"
}

# Windows SDK 10.0.19041.0
$kitRoot = Join-Path $env:ProgramFiles(x86) "Windows Kits\10"
$sdkInc = Join-Path $kitRoot "Include\10.0.19041.0"
$sdkLib = Join-Path $kitRoot "Lib\10.0.19041.0\um\x86"

if (-not (Test-Path "$vc142Bin\cl.exe")) {
  Write-Error "MSVC v142 cl.exe nicht gefunden unter $vc142Bin"
}

#-------------------------------------------------------------------------------
# 2. Arbeitskopie .build-client/ aus pristine vendor/ aufbauen
#-------------------------------------------------------------------------------
Write-Host "`n[1/4] Arbeitskopie .build-client/ vorbereiten ..." -ForegroundColor Yellow
if ($Force -or -not (Test-Path (Join-Path $workCopy "Source"))) {
  if (Test-Path $workCopy) { Remove-Item -Recurse -Force $workCopy | Out-Null }
  New-Item -ItemType Directory -Path $workCopy -Force | Out-Null
  # Nur relevante Teilbäume kopieren (keine Build-Artifacts aus vendor/build)
  foreach ($part in @("Source","data","scripts","ThirdParty","docs")) {
    $src = Join-Path $vendor $part
    $dst = Join-Path $workCopy $part
    if (Test-Path $src) {
      robocopy "$src" "$dst" /E /NFL /NDL /NJH /NJS /NC /NS /NP > $null
      Write-Host "  kopiert: $part" -ForegroundColor Gray
    }
  }
  foreach ($file in @("AGENTS.md","CODING_RULES.md","README.md","clientinfo.xml")) {
    $src = Join-Path $vendor $file
    if (Test-Path $src) { Copy-Item -Path $src -Destination (Join-Path $workCopy $file) -Force }
  }
  Write-Host "  Arbeitskopie neu erstellt" -ForegroundColor Green
} else {
  Write-Host "  Arbeitskopie vorhanden, wird wiederverwendet" -ForegroundColor Gray
}

#-------------------------------------------------------------------------------
# 3. Patches anwenden (vendor/ bleibt sauber; alle Änderungen leben in .build-client/)
#-------------------------------------------------------------------------------
Write-Host "`n[2/4] Patches aus patches/rodecomp/ anwenden ..." -ForegroundColor Yellow
$patchFiles = Get-ChildItem -Path $patches -Filter "*.patch" -File 2>$null | Sort-Object Name
if (-not $patchFiles) {
  Write-Warn "Keine Patch-Dateien gefunden unter $patches"
} else {
  foreach ($pf in $patchFiles) {
    Write-Host "  wende an: $($pf.Name)" -ForegroundColor Gray
    $out = cmd /c "patch -p1 --no-backup-if-mismatch -i `"$($pf.FullName)`" -d `"$workCopy`"" 2>&1
    if ($LASTEXITCODE -ne 0) {
      Write-Error "Patch-Fehler für $($pf.Name):`n$out"
    }
    Write-Host "    OK" -ForegroundColor Gray
  }
}

#-------------------------------------------------------------------------------
# 4. Release-Build via scripts/exe/build_exe.py
#-------------------------------------------------------------------------------
Write-Host "`n[3/4] MSVC-Umgebung laden und Release-Compile + Link ..." -ForegroundColor Yellow
$buildExe = Join-Path $workCopy "scripts/exe/build_exe.py"
$buildLog = Join-Path $env:TEMP "build_client.log"

# Temporäre Batch-Datei erstellen (vermeidet PowerShell-Parsing-Probleme)
$batFile = Join-Path $env:TEMP "build_client_cmd.bat"
# Pfade für cmd.exe auf Backslashes normalisieren
$vcvarsBat = $vcvars.Replace("/", "\")
$buildExeBat = $buildExe.Replace("/", "\")
$buildLogBat = $buildLog.Replace("/", "\")
$vc142Bat = $vc142.Replace("/", "\")
@(
    "`"$vcvarsBat`" x86",
    "set INCLUDE=$vc142Inc;$atlInc;$sdkInc;%%INCLUDE%%",
    "set LIB=$vc142Lib;$atlLib;$sdkLib;%%LIB%%",
    "python3 `"$buildExeBat`" --toolchain `"$vc142Bat`" > `"$buildLogBat`" 2>&1"
) | Set-Content -Path $batFile -Encoding UTF8
cmd /c "$batFile"
$pyExit = $LASTEXITCODE
Get-Content $buildLog | Write-Host
if ($pyExit -ne 0) {
  Write-Error "build_exe.py fehlgeschlagen (Exit $pyExit). Siehe $buildLog"
}
Write-Host "  Build erfolgreich (Exit 0)" -ForegroundColor Green

#-------------------------------------------------------------------------------
# 5. Artefakte nach dist/Yggdrasil/client/ kopieren
#-------------------------------------------------------------------------------
Write-Host "`n[5/5] Artefakte verpacken ..." -ForegroundColor Yellow
$srcExeDir = Join-Path $workCopy "build/exe"
New-Item -ItemType Directory -Path $distOut -Force | Out-Null
$exe = Join-Path $srcExeDir "Ragexe.exe"
if (-not (Test-Path $exe)) { Write-Error "Ragexe.exe nicht gebaut: $exe" }
Copy-Item -Path $exe -Destination (Join-Path $distOut "Yggdrasil.exe") -Force
Write-Host "  Yggdrasil.exe erstellt" -ForegroundColor Green
foreach ($dll in (Get-ChildItem -Path $srcExeDir -Filter "*.dll" -File 2>$null)) {
  Copy-Item -Path $dll.FullName -Destination (Join-Path $distOut $dll.Name) -Force
  Write-Host "  DLL kopiert: $($dll.Name)" -ForegroundColor Gray
}
foreach ($extra in (Get-ChildItem -Path $srcExeDir -Filter "*.pdb" -File 2>$null)) {
  Copy-Item -Path $extra.FullName -Destination (Join-Path $distOut $extra.Name) -Force
}

Write-Host "`n=========================================" -ForegroundColor Green
Write-Host "CLIENT BUILD FERTIG: $distOut\Yggdrasil.exe" -ForegroundColor Green
Write-Host "=========================================" -ForegroundColor Green
exit 0
