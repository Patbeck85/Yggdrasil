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
$toolchain = if ($Toolchain) { Resolve-Path $Toolchain } else { Join-Path $root ".build-client/toolchain" }

Write-Host "=== Yggdrasil Client Build (rodecomp Ragexe) ===" -ForegroundColor Cyan
Write-Host "Root        : $root"
Write-Host "Vendor      : $vendor"
Write-Host "WorkCopy    : $workCopy"
Write-Host "Toolchain   : $toolchain"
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
$clExeCandidate = Join-Path $env:ProgramFiles "Microsoft Visual Studio\18\Community\VC\Tools\MSVC\14.29.30133\bin\HostX64\x86\cl.exe"
if (-not (Test-Path $clExeCandidate)) {
  Write-Error "MSVC v142 cl.exe nicht gefunden unter $clExeCandidate"
}

#-------------------------------------------------------------------------------
# 1. Toolchain-Root aus Junctions aufbauen (MSVC v142 + SDK 10.0.19041 + ATL 14.52)
#-------------------------------------------------------------------------------
$realVc      = "${env:ProgramFiles}\Microsoft Visual Studio\18\Community\VC"
$realKits    = "${env:ProgramFiles(x86)}\Windows Kits\10"
$realVc142   = "$realVc\Tools\MSVC\14.29.30133"
$realVc142Bin= "$realVc142\bin\HostX64\x86"
$realVc142Inc= "$realVc142\include"
$realVc142Lib= "$realVc142\lib\x86"
$realAtl1452 = "${env:ProgramFiles}\Microsoft Visual Studio\18\Community\VC\Tools\MSVC\14.52.37025\atlmfc"

function New-JunctionIfMissing($link, $target) {
  if (-not (Test-Path $link)) {
    $parent = Split-Path $link -Parent
    if (-not (Test-Path $parent)) { New-Item -ItemType Directory -Path $parent -Force | Out-Null }
    & cmd /c "mklink /J `"$link`" `"$target`"" 2>&1 | Out-Null
    Write-Host "  Junction erstellt: $link -> $target" -ForegroundColor Gray
  } else {
    Write-Host "  Junction vorhanden : $link" -ForegroundColor Gray
  }
}

Write-Host "`n[1/5] Toolchain-Root einrichten ..." -ForegroundColor Yellow
New-Item -ItemType Directory -Path $toolchain -Force | Out-Null
# root/VC als eigenes (beschreibbares) Verzeichnis mit selektiven Junctions auf das
# installierte MSVC 14.29 + SDK + ATL 14.52. Nichts wird unter "C:\Program Files"
# geschrieben.
$tcVc    = Join-Path $toolchain "VC"
$tcVc142 = Join-Path $tcVc "Tools\MSVC\14.29.30133"
New-Item -ItemType Directory -Path $tcVc142 -Force | Out-Null
New-JunctionIfMissing (Join-Path $tcVc142 "bin")         "$realVc142\bin"
New-JunctionIfMissing (Join-Path $tcVc142 "include")     "$realVc142Inc"
New-JunctionIfMissing (Join-Path $tcVc142 "lib")     "$realVc142\lib"
# ATL fehlt im MSVC 14.29-Baum -> aus 14.52 beziehen (eigenes Verzeichnis im Toolchain-Root)
$tcAtl = Join-Path $tcVc142 "atlmfc"
New-Item -ItemType Directory -Path $tcAtl -Force | Out-Null
New-JunctionIfMissing (Join-Path $tcAtl "include") "$realAtl1452\include"
New-JunctionIfMissing (Join-Path $tcAtl "lib")     "$realAtl1452\lib"
$linkKits = "$toolchain\Program Files\Windows Kits\10"
New-JunctionIfMissing $linkKits $realKits

# Prüfen, dass die wesentlichen Pfade auflösbar sind
$checks = @(
  "$toolchain\VC\Tools\MSVC\14.29.30133\bin\HostX64\x86\cl.exe",
  "$toolchain\VC\Tools\MSVC\14.29.30133\include",
  "$toolchain\VC\Tools\MSVC\14.29.30133\lib\x86\msvcrt.lib",
  "$toolchain\VC\Tools\MSVC\14.29.30133\atlmfc\include",
  "$toolchain\Program Files\Windows Kits\10\Include\10.0.19041.0\um\windows.h",
  "$toolchain\Program Files\Windows Kits\10\Lib\10.0.19041.0\um\x86\kernel32.lib"
)
foreach ($c in $checks) {
  if (-not (Test-Path $c)) { Write-Error "Toolchain-Pfad fehlt: $c" }
}
Write-Host "  Toolchain OK" -ForegroundColor Green

#-------------------------------------------------------------------------------
# 2. Arbeitskopie .build-client/ aus pristine vendor/ aufbauen
#-------------------------------------------------------------------------------
Write-Host "`n[2/5] Arbeitskopie .build-client/ vorbereiten ..." -ForegroundColor Yellow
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
Write-Host "`n[3/5] Patches aus patches/rodecomp/ anwenden ..." -ForegroundColor Yellow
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
Write-Host "`n[4/5] Release-Compile + Link via build_exe.py ..." -ForegroundColor Yellow
$buildExe = Join-Path $workCopy "scripts/exe/build_exe.py"
$buildLog = Join-Path $env:TEMP "build_client.log"
$pyArgs   = @("--toolchain", $toolchain)
& python3 $buildExe @pyArgs > $buildLog 2>&1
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
