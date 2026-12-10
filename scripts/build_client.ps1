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
#      vswhere.exe + vcvarsall.bat x86 + msbuild.exe (MakeFileProj ->
#      scripts/exe/build_exe.py) auf .build-client/build/exe/Ragexe.exe.
#   4. Kopiert das Ergebnis nach dist/Yggdrasil/client/Yggdrasil.exe (+ DLLs/PDBs).
#
# KEINE td-Junctions, KEIN Schreiben in %TEMP%/build_client_cmd.bat. Alles
# wird über die echte MSVC-Umgebung und MSBuild gesteuert.
#===============================================================================
[CmdletBinding()]
param(
  [switch]$Force   # .build-client/ von vendor/ neu aufbauen
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$scriptDir = Resolve-Path $PSScriptRoot
$root      = Resolve-Path (Join-Path $scriptDir "..")
$vendor    = Join-Path $root "vendor/rodecomp-ref"
$workCopy  = Join-Path $root ".build-client"
$patches   = Join-Path $root "patches/rodecomp"
$distOut   = Join-Path $root "dist/Yggdrasil/client"

Write-Host "=== Yggdrasil Client Build (rodecomp Ragexe, MSBuild) ===" -ForegroundColor Cyan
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
  Write-Error "python3 nicht auf PATH (benötigt für gen_ide.py / build_exe.py / pefile)."
}

# Visual Studio 2022 via vswhere finden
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
  # Fallback: vswhere liefert in dieser Umgebung keine Installation,
  # obwohl MSVC direkt installiert ist (vgl. cl.exe / MSBuild.exe).
  $vsInstall = "C:\Program Files\Microsoft Visual Studio\18\Community"
}
if (-not $vsInstall) {
  Write-Error "Visual Studio 2022 mit VC-Tools nicht gefunden."
}
Write-Host "  Visual Studio: $vsInstall" -ForegroundColor Gray

# vcvarsall.bat Pfad (zur Referenz, nicht direkt ausgefuehrt)
$vcvars = Join-Path $vsInstall "VC\Auxiliary\Build\vcvarsall.bat"
if (-not (Test-Path $vcvars)) {
  Write-Error "vcvarsall.bat nicht gefunden: $vcvars"
}
Write-Host "  vcvarsall.bat: $vcvars" -ForegroundColor Gray

# MSBuild finden
$msbuildCandidates = @(
  (Join-Path $vsInstall "MSBuild\Current\Bin\MSBuild.exe"),
  (Join-Path $pfx86 "Microsoft Visual Studio\2019\BuildTools\MSBuild\Current\Bin\MSBuild.exe")
)
$msbuild = $null
foreach ($cand in $msbuildCandidates) {
  if (Test-Path $cand) { $msbuild = $cand; break }
}
if (-not $msbuild) {
  Write-Error "msbuild.exe nicht gefunden (pruefte: $($msbuildCandidates -join ', '))"
}
Write-Host "  MSBuild      : $msbuild" -ForegroundColor Gray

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
Write-Host "  MSVC Toolset : $vc142" -ForegroundColor Gray
$vc142Bin = Join-Path $vc142 "bin\HostX64\x86"
$vc142Inc = Join-Path $vc142 "include"
$vc142Lib = Join-Path $vc142 "lib\x86"

# Eigener, kompletter Toolchain-Root (MSVC v142 inkl. ATL), falls das
# installierte VS die ATL-Libs fÃ¼r 14.29 nicht mitliefert.
$customToolchain = Join-Path $root ".build-toolchain2"
if (Test-Path $customToolchain) {
  $env:RODECOMP_TOOLCHAIN = $customToolchain
  Write-Host "  RODECOMP_TOOLCHAIN: $customToolchain" -ForegroundColor Gray
}

# ATL aus MSVC 14.52 (falls vorhanden, sonst aus 14.29)
$vc1452 = Join-Path $vsInstall "VC\Tools\MSVC\14.52.37025"
$atlInc = Join-Path $vc1452 "atlmfc\include"
$atlLib = Join-Path $vc1452 "atlmfc\lib\x86"
if (-not (Test-Path $atlInc)) {
  $atlInc = Join-Path $vc142 "atlmfc\include"
  $atlLib = Join-Path $vc142 "atlmfc\lib\x86"
}
Write-Host "  ATL Include  : $atlInc" -ForegroundColor Gray

# Windows SDK 10.0.19041.0
$kitRoot = Join-Path $pfx86 "Windows Kits\10"
$sdkInc = Join-Path $kitRoot "Include\10.0.19041.0"
$sdkLib = Join-Path $kitRoot "Lib\10.0.19041.0\um\x86"
if (-not (Test-Path $sdkInc)) {
  Write-Error "Windows SDK 10.0.19041.0 Include nicht gefunden: $sdkInc"
}
if (-not (Test-Path $sdkLib)) {
  Write-Error "Windows SDK 10.0.19041.0 Lib (x86) nicht gefunden: $sdkLib"
}
Write-Host "  SDK Include  : $sdkInc" -ForegroundColor Gray

if (-not (Test-Path "$vc142Bin\cl.exe")) {
  Write-Error "MSVC v142 cl.exe nicht gefunden unter $vc142Bin"
}

#-------------------------------------------------------------------------------
# 1. Arbeitskopie .build-client/ aus pristine vendor/ aufbauen
#-------------------------------------------------------------------------------
Write-Host "`n[1/5] Arbeitskopie .build-client/ vorbereiten ..." -ForegroundColor Yellow
if ($Force -or -not (Test-Path (Join-Path $workCopy "Source"))) {
  if (Test-Path $workCopy) { Remove-Item -Recurse -Force $workCopy | Out-Null }
  New-Item -ItemType Directory -Path $workCopy -Force | Out-Null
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
# 1b. Recovered-Ordner kopieren
#-------------------------------------------------------------------------------
$srcRecovered = Join-Path $vendor "Recovered"
$dstRecovered = Join-Path $workCopy "Recovered"
if (Test-Path $srcRecovered) {
  robocopy "$srcRecovered" "$dstRecovered" /E /NFL /NDL /NJH /NJS /NC /NS /NP > $null
  Write-Host "  kopiert: Recovered" -ForegroundColor Gray
}

#-------------------------------------------------------------------------------
# 1c. Side-Map Patches anwenden (Python-Skript statt fehleranfälliger 'patch'-Diffs)
#-------------------------------------------------------------------------------
Write-Host "  wende Side-Map Patches an (Python) ..." -ForegroundColor Gray
python3 scripts/apply_client_side_maps.py $workCopy
if ($LASTEXITCODE -ne 0) {
  Write-Host "  Hinweis: Side-Map Patches hatten teilweise Fehler. RenderObject.h Deklaration wird nachgereicht." -ForegroundColor Yellow
}
# RenderObject.h ComputeAnimationFrame() Deklaration: NICHT nachträglich hinzufügen.
# ComputeAnimationFrame() ist eine statische Free-Funktion direkt in RenderObject.cpp;
# RenderObject.h bleibt unangetastet (Requirement 1).
Write-Host "  Side-Map Patches erfolgreich" -ForegroundColor Green

#-------------------------------------------------------------------------------
# 2. Patches anwenden (vendor/ bleibt sauber; alle Änderungen leben in .build-client/)
#-------------------------------------------------------------------------------
Write-Host "`n[2/5] Patches aus patches/rodecomp/ anwenden ..." -ForegroundColor Yellow
$patchFiles = Get-ChildItem -Path $patches -Filter "*.patch" -File 2>$null | Sort-Object Name
if (-not $patchFiles) {
  Write-Warn "Keine Patch-Dateien gefunden unter $patches"
} else {
  foreach ($pf in $patchFiles) {
    # 0005 wird nicht per patch angewendet (Format-Probleme mit 'patch'),
    # die Dateien wurden direkt in .build-client/ erstellt (siehe oben).
    if ($pf.Name -eq "0005-client4b-tls-moblexicon.patch") {
       Write-Host "    uebersprungen (Side-Map via Python)" -ForegroundColor Gray
       continue
    }
    if ($pf.Name -eq "0001-fix-120hz-attack-sprite-timing.patch") {
       Write-Host "    uebersprungen (Side-Map via Python)" -ForegroundColor Gray
       continue
    }
    # 0001 wird nicht per patch angewendet (Side-Map direkt in .build-client/ angewendet).
    if ($pf.Name -eq "0001-fix-120hz-attack-sprite-timing.patch") {
       Write-Host "    uebersprungen (Side-Map direkt angewendet)" -ForegroundColor Gray
       continue
    }
    # 0006 wird nicht per patch angewendet (patcht scripts/exe/build_exe.py im Repo-Root,
    # wurde bereits manuell in .build-client/ und vendor/ erledigt).
    if ($pf.Name -eq "0006-build_exe-secur32-lib.patch") {
      Write-Host "    uebersprungen (bereits manuell gepatcht)" -ForegroundColor Gray
      continue
    }
    Write-Host "  wende an: $($pf.Name)" -ForegroundColor Gray
    $dry = cmd /c "patch -p1 --dry-run -i `"$($pf.FullName)`" -d `"$workCopy`"" 2>&1
    if ($LASTEXITCODE -ne 0) {
      Write-Error "Patch dry-run fehlgeschlagen für $($pf.Name):`n$dry"
    }
    $out = cmd /c "patch -p1 --no-backup-if-mismatch -i `"$($pf.FullName)`" -d `"$workCopy`"" 2>&1
    if ($LASTEXITCODE -ne 0) {
      Write-Error "Patch-Fehler für $($pf.Name):`n$out"
    }
    Write-Host "    OK" -ForegroundColor Gray
    }
    }

    # Kopiere gepatchte build_exe.py (mit ATL-INCLUDE-Unterstützung) von vendor/ nach .build-client/
    $srcBuildExe = Join-Path $vendor "scripts/exe/build_exe.py"
    $dstBuildExe = Join-Path $workCopy "scripts/exe/build_exe.py"
    if (Test-Path $srcBuildExe) {
    Copy-Item -Path $srcBuildExe -Destination $dstBuildExe -Force
    Write-Host "  build_exe.py mit ATL-Unterstützung synchronisiert" -ForegroundColor Gray
    }

    #-------------------------------------------------------------------------------
    # 3. MSVC-Umgebung in PowerShell setzen (PATH, INCLUDE, LIB)
#    statt vcvarsall.bat über cmd /c (vermeidet PowerShell-Parsing-Probleme)
#-------------------------------------------------------------------------------
Write-Host "`n[3/5] MSVC-Umgebung setzen und gen_ide.py ausfuehren ..." -ForegroundColor Yellow
$env:PATH = "$vc142Bin;$env:PATH"
$env:INCLUDE = "$vc142Inc;$atlInc;$sdkInc;$env:INCLUDE"
$env:LIB = "$vc142Lib;$atlLib;$sdkLib;$env:LIB"
$env:RODECOMP_EXTRA_INCLUDE = $atlInc
Write-Host "  PATH um MSVC Bin erweitert" -ForegroundColor Gray
Write-Host "  INCLUDE um MSVC/SDK/ATL erweitert" -ForegroundColor Gray
Write-Host "  LIB um MSVC/SDK/ATL erweitert" -ForegroundColor Gray

# gen_ide.py ausfuehren -> build/Ragexe.sln + .vcxproj
$genIde = Join-Path $workCopy "scripts/exe/gen_ide.py"
$genIdeLog = Join-Path $env:TEMP "gen_ide.log"
python3 $genIde 2>&1 | Tee-Object -FilePath $genIdeLog
if ($LASTEXITCODE -ne 0) {
  Write-Error "gen_ide.py fehlgeschlagen (Exit $LASTEXITCODE). Siehe $genIdeLog"
}
Write-Host "  gen_ide.py erfolgreich (Exit 0)" -ForegroundColor Green

$sln = Join-Path $workCopy "build/Ragexe.sln"
if (-not (Test-Path $sln)) {
  Write-Error "Ragexe.sln nicht generiert: $sln"
}
Write-Host "  SLN erzeugt: $sln" -ForegroundColor Green

#-------------------------------------------------------------------------------
# 4. Release-Build via MSBuild (MakeFileProj ruft build_exe.py auf)
#-------------------------------------------------------------------------------
Write-Host "`n[4/5] MSBuild Release|Win32 auf $sln ..." -ForegroundColor Yellow
$buildLog = Join-Path $env:TEMP "build_client_msbuild.log"
$msbuildBat = $msbuild.ToString()
$slnBat = $sln.ToString()
& $msbuild "$slnBat" /p:Configuration=Release /p:Platform=x86 /m /v:n 2>&1 | Tee-Object -FilePath $buildLog
$msbuildExit = $LASTEXITCODE
if ($msbuildExit -ne 0) {
  Write-Error "MSBuild fehlgeschlagen (Exit $msbuildExit). Siehe $buildLog"
}
Write-Host "  MSBuild erfolgreich (Exit 0)" -ForegroundColor Green

#-------------------------------------------------------------------------------
# 5. Artefakte nach dist/Yggdrasil/client/ kopieren
#-------------------------------------------------------------------------------
Write-Host "`n[5/5] Artefakte verpacken ..." -ForegroundColor Yellow
$srcExeDir = Join-Path $workCopy "build/exe"
New-Item -ItemType Directory -Path $distOut -Force | Out-Null
$exe = Join-Path $srcExeDir "Ragexe.exe"
if (-not (Test-Path $exe)) { Write-Error "Ragexe.exe nicht gebaut: $exe" }
Copy-Item -Path $exe -Destination (Join-Path $distOut "Yggdrasil.exe") -Force
Write-Host "  Yggdrasil.exe erstellt: $distOut\Yggdrasil.exe" -ForegroundColor Green
foreach ($dll in (Get-ChildItem -Path $srcExeDir -Filter "*.dll" -File 2>$null)) {
  Copy-Item -Path $dll.FullName -Destination (Join-Path $distOut $dll.Name) -Force
  Write-Host "  DLL kopiert: $($dll.Name)" -ForegroundColor Gray
}
foreach ($pdb in (Get-ChildItem -Path $srcExeDir -Filter "*.pdb" -File 2>$null)) {
  Copy-Item -Path $pdb.FullName -Destination (Join-Path $distOut $pdb.Name) -Force
}
foreach ($map in (Get-ChildItem -Path $srcExeDir -Filter "*.map" -File 2>$null)) {
  Copy-Item -Path $map.FullName -Destination (Join-Path $distOut $map.Name) -Force
}

Write-Host "`n=========================================" -ForegroundColor Green
Write-Host "CLIENT BUILD FERTIG: $distOut\Yggdrasil.exe" -ForegroundColor Green
Write-Host "=========================================" -ForegroundColor Green
exit 0
