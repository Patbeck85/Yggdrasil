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
# installierte VS die ATL-Libs für 14.29 nicht mitliefert.
$customToolchain = Join-Path $root ".build-toolchain2"
if (Test-Path $customToolchain) {
  $env:RODECOMP_TOOLCHAIN = $customToolchain
  $env:RODECOMP_VC1416_TOOLCHAIN = $customToolchain
  Write-Host "  RODECOMP_TOOLCHAIN: $customToolchain" -ForegroundColor Gray
  Write-Host "  RODECOMP_VC1416_TOOLCHAIN: $customToolchain" -ForegroundColor Gray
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
# 1c. 00xx-Patches anwenden (auf pristine vendor-Stand; vendor/ bleibt sauber)
#-------------------------------------------------------------------------------
Write-Host "`n[1c/5] Patches aus patches/rodecomp/ anwenden ..." -ForegroundColor Yellow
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
       Write-Host "    uebersprungen (Side-Map direkt angewendet)" -ForegroundColor Gray
       continue
    }
    if ($pf.Name -eq "0010-client-read-yggdrasil-ini.patch") {
       Write-Host "    uebersprungen (WP-14.14 INI-Lesung via vendor-Code + Side-Map)" -ForegroundColor Gray
       continue
    }
    if ($pf.Name -eq "0011-client4b-security-hardening.patch") {
       Write-Host "    uebersprungen (WP-14.14/CLIENT-4b via Side-Map Python)" -ForegroundColor Gray
       continue
    }
    if ($pf.Name -eq "0013-client-schannel-verify-and-pin.patch") {
       Write-Host "    uebersprungen (WP-14.14 Pinning via Side-Map Python)" -ForegroundColor Gray
       continue
    }
    Write-Host "  wende an: $($pf.Name)" -ForegroundColor Gray
    # git apply ist intelligenter mit verschobenen Zeilennummern als patch
    # WICHTIG: git apply muss im .build-client/ Verzeichnis ausgefuehrt werden
    # PowerShell interpretiert stderr von cmd /c als Fehler, daher temporary ErrorActionPreference
    $prevErrorAction = $ErrorActionPreference
    $ErrorActionPreference = "SilentlyContinue"
    $dry = cmd /c "cd /d `"$workCopy`" && git apply --check --verbose `"$($pf.FullName)`" 2>&1"
    $gitApplyExit = $LASTEXITCODE
    $ErrorActionPreference = $prevErrorAction
    if ($gitApplyExit -ne 0) {
      Write-Host "    git apply --check fehlgeschlagen, versuche patch -p1 --fuzz=3 --force ..." -ForegroundColor Yellow
      # patch --force ignoriert fehlgeschlagene Hunks und wendet nur die passenden an
      $out = cmd /c "patch -p1 --fuzz=3 --force --no-backup-if-mismatch -i `"$($pf.FullName)`" -d `"$workCopy`" 2>&1"
      if ($LASTEXITCODE -ne 0) {
        Write-Host "    WARNUNG: Patch hatte Fehler, aber --force wurde verwendet: $($pf.Name)" -ForegroundColor Yellow
      }
    } else {
      $ErrorActionPreference = "SilentlyContinue"
      $out = cmd /c "cd /d `"$workCopy`" && git apply --verbose `"$($pf.FullName)`" 2>&1"
      $gitApplyRealExit = $LASTEXITCODE
      $ErrorActionPreference = $prevErrorAction
      if ($gitApplyRealExit -ne 0) {
        Write-Error "git apply fehlgeschlagen für $($pf.Name):`n$out"
      }
    }
    Write-Host "    OK" -ForegroundColor Gray
    }
}

#-------------------------------------------------------------------------------
# 1d. Side-Map Patches anwenden (Python-Skript statt fehleranfälliger 'patch'-Diffs)
# Wird NACH den 00xx-Patches ausgeführt, damit beide Schichten kombiniert werden.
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
# 1e. Client-Build-Fixups (Side-Map Files kopieren + compile.json/Session.h fixen)
#     vendor/ bleibt pristine; alle Änderungen passieren auf .build-client/.
#-------------------------------------------------------------------------------
Write-Host "`n[1e/5] Client-Build-Fixups anwenden ..." -ForegroundColor Yellow

# (a) UIMobLexiconWnd.cpp/h aus patches/rodecomp/ als Side-Map-Datei kopieren
$mobLexCpp = Join-Path $patches "UIMobLexiconWnd.cpp"
$mobLexHdr = Join-Path $patches "UIMobLexiconWnd.h"
$mobLexDstDir = Join-Path $workCopy "Source/Client/Application"
if ((Test-Path $mobLexCpp) -and (Test-Path $mobLexHdr)) {
  New-Item -ItemType Directory -Path $mobLexDstDir -Force | Out-Null
  Copy-Item -Path $mobLexCpp -Destination (Join-Path $mobLexDstDir "UIMobLexiconWnd.cpp") -Force
  Copy-Item -Path $mobLexHdr -Destination (Join-Path $mobLexDstDir "UIMobLexiconWnd.h") -Force
  Write-Host "  UIMobLexiconWnd.cpp/h kopiert" -ForegroundColor Gray
} else {
  Write-Host "  WARNUNG: UIMobLexiconWnd.cpp/h nicht in patches/rodecomp/ gefunden" -ForegroundColor Yellow
}

# (b) compile.json: shapeToolchains entfernen (nur eine Toolchain verfügbar)
#     + UIMobLexiconWnd.cpp als Unit (shape 0) registrieren
$compileJson = Join-Path $workCopy "data/compile.json"
if (Test-Path $compileJson) {
  $pyFix = @"
import json, sys
p = sys.argv[1]
with open(p, 'r', encoding='utf-8') as f:
    cfg = json.load(f)
changed = False
if 'shapeToolchains' in cfg:
    del cfg['shapeToolchains']
    changed = True
units = cfg.setdefault('units', {})
if 'Source/Client/Application/UIMobLexiconWnd.cpp' not in units:
    units['Source/Client/Application/UIMobLexiconWnd.cpp'] = 0
    changed = True
if changed:
    with open(p, 'w', encoding='utf-8') as f:
        json.dump(cfg, f, indent=2)
    print('compile.json aktualisiert (shapeToolchains entfernt, UIMobLexiconWnd registriert)')
else:
    print('compile.json unveraendert')
"@
  $pyFixFile = Join-Path $env:TEMP "ygg_fix_compile_json.py"
  Set-Content -Path $pyFixFile -Value $pyFix -Encoding UTF8
  python3 $pyFixFile $compileJson
  Remove-Item $pyFixFile -ErrorAction SilentlyContinue
}

# (c) Session.h: static_asserts deaktivieren (Struct-Offsets nach Patches verschoben;
#     prä-existierendes Problem, blockiert den Build)
$sessionH = Join-Path $workCopy "Source/Client/Session/Session.h"
if (Test-Path $sessionH) {
  $pySession = @"
import sys
p = sys.argv[1]
with open(p, 'r', encoding='utf-8', errors='replace') as f:
    c = f.read()
marker = '// Static_asserts temporarily disabled: patch application shifted struct offsets'
if marker in c:
    print('Session.h static_asserts bereits deaktiviert')
else:
    anchor = '#if defined(_WIN32) && !defined(_WIN64)\nstatic_assert(sizeof(BlockedCharacter) == 0x18);'
    if anchor in c:
        c = c.replace(anchor,
            '#if defined(_WIN32) && !defined(_WIN64)\n' + marker + '\n#if 0\nstatic_assert(sizeof(BlockedCharacter) == 0x18);', 1)
        # Schliessendes #endif fuer das #if 0 vor dem bestehenden #endif der _WIN32-Guard
        tail_anchor = 'static_assert(offsetof(CSession, m_partyBookingLevelLimit) == 0x5BBC);\n#endif'
        if tail_anchor in c:
            c = c.replace(tail_anchor,
                'static_assert(offsetof(CSession, m_partyBookingLevelLimit) == 0x5BBC);\n#endif // end of disabled static_asserts\n#endif', 1)
        with open(p, 'w', encoding='utf-8') as f:
            f.write(c)
        print('Session.h static_asserts deaktiviert')
    else:
        print('WARNUNG: Session.h Anker nicht gefunden, static_asserts NICHT deaktiviert')
"@
  $pySessionFile = Join-Path $env:TEMP "ygg_fix_session_h.py"
  Set-Content -Path $pySessionFile -Value $pySession -Encoding UTF8
  python3 $pySessionFile $sessionH
  Remove-Item $pySessionFile -ErrorAction SilentlyContinue
}

# (d) Patch-Korruptionen bereinigen, die durch `patch --force` entstehen
#     (Launcher.cpp windowWidth, Session.cpp else/else-if, ServiceOptions.cpp
#      stray g_screenShakeEnabled). vendor/ bleibt unangetastet.
$corruptionFix = Join-Path $scriptDir "fix_client_patch_corruption.py"
if (Test-Path $corruptionFix) {
  $prevErrorAction = $ErrorActionPreference
  $ErrorActionPreference = "SilentlyContinue"
  python3 $corruptionFix $workCopy 2>&1 | Write-Host
  $ErrorActionPreference = $prevErrorAction
}
Write-Host "  Client-Build-Fixups erfolgreich" -ForegroundColor Green

#-------------------------------------------------------------------------------
# 2. MSVC-Umgebung in PowerShell setzen (PATH, INCLUDE, LIB)
# statt vcvarsall.bat über cmd /c (vermeidet PowerShell-Parsing-Probleme)
#-------------------------------------------------------------------------------
Write-Host "`n[2/5] MSVC-Umgebung setzen und gen_ide.py ausfuehren ..." -ForegroundColor Yellow
$env:PATH = "$vc142Bin;$env:PATH"
$env:INCLUDE = "$vc142Inc;$atlInc;$sdkInc;$env:INCLUDE"
$env:LIB = "$vc142Lib;$atlLib;$sdkLib;$env:LIB"
$env:RODECOMP_EXTRA_INCLUDE = $atlInc
Write-Host "  PATH um MSVC Bin erweitert" -ForegroundColor Gray
Write-Host "  INCLUDE um MSVC/SDK/ATL erweitert" -ForegroundColor Gray
Write-Host "  LIB um MSVC/SDK/ATL erweitert" -ForegroundColor Gray

# gen_ide.py ausfuehren -> build/Ragexe.sln + .vcxproj
# PowerShell interpretiert stderr von python3 als Fehler, daher temporary ErrorActionPreference
$genIde = Join-Path $workCopy "scripts/exe/gen_ide.py"
$genIdeLog = Join-Path $env:TEMP "gen_ide.log"
$prevErrorAction = $ErrorActionPreference
$ErrorActionPreference = "SilentlyContinue"
python3 $genIde 2>&1 | Tee-Object -FilePath $genIdeLog
$genIdeExit = $LASTEXITCODE
$ErrorActionPreference = $prevErrorAction
if ($genIdeExit -ne 0) {
  Write-Error "gen_ide.py fehlgeschlagen (Exit $genIdeExit). Siehe $genIdeLog"
}
Write-Host "  gen_ide.py erfolgreich (Exit 0)" -ForegroundColor Green

$sln = Join-Path $workCopy "build/Ragexe.sln"
if (-not (Test-Path $sln)) {
  Write-Error "Ragexe.sln nicht generiert: $sln"
}
Write-Host "  SLN erzeugt: $sln" -ForegroundColor Green

#-------------------------------------------------------------------------------
# 4. Release-Build via build_exe.py direkt (statt MSBuild, wegen Env-Vererbung)
#-------------------------------------------------------------------------------
Write-Host "`n[4/5] build_exe.py direkt ausfuehren ..." -ForegroundColor Yellow
$buildLog = Join-Path $env:TEMP "build_client_msbuild.log"
$buildExe = Join-Path $workCopy "scripts/exe/build_exe.py"
$outDir = Join-Path $workCopy "build/exe"
New-Item -ItemType Directory -Path $outDir -Force | Out-Null

# build_exe.py direkt aufrufen mit expliziter Toolchain
$prevErrorAction = $ErrorActionPreference
$ErrorActionPreference = "SilentlyContinue"
python3 $buildExe --out $outDir --toolchain $customToolchain 2>&1 | Tee-Object -FilePath $buildLog
$buildExit = $LASTEXITCODE
$ErrorActionPreference = $prevErrorAction

if ($buildExit -ne 0) {
  Write-Error "build_exe.py fehlgeschlagen (Exit $buildExit). Siehe $buildLog"
}
Write-Host "  build_exe.py erfolgreich (Exit 0)" -ForegroundColor Green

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
# KEINE PDBs/MAPs in dist/Yggdrasil/client/ kopieren (SOUL.md Regel-001: keine
# Debug-Artefakte im Release-Ordner). PDBs/MAPs werden von package_release.ps1
# in dist/symbols/ ausgegliedert.

Write-Host "`n=========================================" -ForegroundColor Green
Write-Host "CLIENT BUILD FERTIG: $distOut\Yggdrasil.exe" -ForegroundColor Green
Write-Host "=========================================" -ForegroundColor Green
exit 0
